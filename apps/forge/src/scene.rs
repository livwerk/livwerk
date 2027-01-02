use crate::ray::{Bvh, Hit};
use crate::rays::{One, Proto, Rays};
use crate::stage::{Stage, Tex};
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use engine_core_trace::{Blas, Geo, Inst, Scene, Surf};
use std::collections::BTreeMap;
use std::sync::Arc;

#[derive(Clone)]
pub struct Soup {
    pub pos: Vec<[V3; 3]>,
    pub nrm: Vec<[V3; 3]>,
    pub uv: Vec<[V2; 3]>,
    pub col: Vec<[[u8; 4]; 3]>,
    pub mat: Vec<u32>,
    pub obj: Vec<u32>,
}

impl Geo for Soup {
    fn tris(&self) -> usize {
        self.pos.len()
    }
    fn tri(&self, k: usize) -> [usize; 3] {
        [k * 3, k * 3 + 1, k * 3 + 2]
    }
    fn pos(&self, i: usize) -> V3 {
        self.pos[i / 3][i % 3]
    }
    fn nrm(&self, i: usize) -> V3 {
        self.nrm[i / 3][i % 3]
    }
    fn uv(&self, i: usize) -> V2 {
        self.uv[i / 3][i % 3]
    }
    fn col(&self, i: usize) -> [f32; 4] {
        self.col[i / 3][i % 3].map(|c| c as f32 / 255.0)
    }
    fn mat(&self, k: usize) -> u32 {
        self.mat[k]
    }
    fn obj(&self, k: usize) -> u32 {
        self.obj[k]
    }
    fn tri_pos(&self, k: usize) -> [V3; 3] {
        self.pos[k]
    }
}

pub struct RScene {
    pub soup: Arc<Soup>,
    pub bvh: Rays,
    quad: Vec<u8>,
    pub sc: Scene,
    pub mat_names: Vec<String>,
    pub names: Vec<String>,
    pub spans: Vec<(u32, u32)>,
    pub coats: Vec<Arc<engine_core_trace::Coat>>,
    pub pelts: Vec<(Arc<crate::fur::Fur>, u32, u32)>,
    each: Vec<u32>,
    pub lo: V3,
    pub hi: V3,
}

type Posed = BTreeMap<String, (Vec<V3>, Vec<V3>)>;

pub const CROWD: usize = 150_000;
const ROOM: usize = 6_000_000;

static KINDS: crate::solid::Memo<Arc<Proto>> = crate::solid::Memo::new();

pub fn trim() {
    KINDS.trim(2);
}

#[derive(Default)]
struct Skins {
    texs: Vec<Arc<dyn engine_core_trace::Texels>>,
    tex_ids: BTreeMap<String, u32>,
    mats: Vec<engine_core_trace::Mat>,
    names: Vec<String>,
    ids: BTreeMap<String, u32>,
}

impl Skins {
    fn of(&mut self, st: &Stage, m: &Mesh, all: bool) -> Vec<u32> {
        let mut used = vec![all; m.mats.len()];
        m.tri_mat.iter().for_each(|k| if let Some(x) = used.get_mut(*k as usize) { *x = true });
        m.mats.iter().zip(used).map(|(name, used)| {
            if !used {
                return 0;
            }
            if let Some(k) = self.ids.get(name) {
                return *k;
            }
            let (texs, tex_ids) = (&mut self.texs, &mut self.tex_ids);
            let mut tex = |t: &Option<String>| -> Option<u32> {
                let (key, tx) = st.texs.get_key_value(t.as_ref()?)?;
                Some(*tex_ids.entry(key.clone()).or_insert_with(|| {
                    texs.push(tx.clone());
                    (texs.len() - 1) as u32
                }))
            };
            self.mats.push(st.mat(name).trace(name, &mut tex));
            self.names.push(name.clone());
            self.ids.insert(name.clone(), self.mats.len() as u32 - 1);
            self.mats.len() as u32 - 1
        }).collect()
    }
}

impl Soup {
    pub fn empty() -> Soup {
        Soup { pos: Vec::new(), nrm: Vec::new(), uv: Vec::new(), col: Vec::new(), mat: Vec::new(), obj: Vec::new() }
    }

    pub fn take(&mut self, quad: &mut Vec<u8>, m: &Mesh, (wp, wn): (&[V3], &[V3]), mirror: bool, local: &[u32], obj: u32) {
        let mut second = false;
        for t in 0..m.nt() {
            let [a, b, c] = m.tri(t);
            let first = !second && t + 1 < m.nt() && {
                let [a2, c2, d] = m.tri(t + 1);
                a2 == a && c2 == c && d != b
            };
            quad.push(match (first, second) {
                (true, _) => if mirror { 2 } else { 1 },
                (_, true) => if mirror { 1 } else { 2 },
                _ => 0,
            });
            second = first;
            let (b, c) = if mirror { (c, b) } else { (b, c) };
            self.pos.push([wp[a], wp[b], wp[c]]);
            self.nrm.push([wn[a], wn[b], wn[c]]);
            self.uv.push([m.uv[a], m.uv[b], m.uv[c]]);
            self.col.push([m.col[a], m.col[b], m.col[c]]);
            self.mat.push(local[m.tri_mat[t] as usize]);
            self.obj.push(obj);
        }
    }
}

impl RScene {
    pub fn build(st: &Stage, ids: &[String], posed: &Posed) -> RScene {
        let own = crate::glb_bake::shown(st, ids, &|i| posed.contains_key(i));
        RScene::with(own.as_ref().unwrap_or(st), ids, posed, (true, None), None)
    }

    pub fn staged(st: &Stage, ids: &[String], posed: &Posed, set: Option<(Mesh, engine_core_trace::Mat)>) -> RScene {
        let own = crate::glb_bake::shown(st, ids, &|i| posed.contains_key(i));
        RScene::with(own.as_ref().unwrap_or(st), ids, posed, (true, Some(&st.furs)), set)
    }

    pub fn bare(st: &Stage, ids: &[String], posed: &Posed) -> RScene {
        RScene::with(st, ids, posed, (false, Some(&st.furs)), None)
    }

    pub fn quick(st: &Stage, ids: &[String]) -> RScene {
        let flip = Xf::scale([-1.0, 1.0, 1.0]);
        let kinds = crate::par::rows(ids.len() as u32, &|i| {
            let id = &ids[i as usize];
            let Some(o) = st.objs.peek(id).filter(|o| o.mesh.nt() > 0) else { return [None, None] };
            let (key, places) = (st.objs.digest_of(id).unwrap_or(0), o.places());
            [false, true].map(|odd| places.iter().any(|x| (x.det() < 0.0) == odd).then(|| KINDS.of(key ^ odd as u128, || {
                let mut own = o.mesh.clone();
                if odd {
                    own.transform(flip);
                }
                let local: Vec<u32> = (0..own.mats.len() as u32).collect();
                let (mut s, mut quad) = (Soup::empty(), Vec::new());
                s.take(&mut quad, &own, (&own.pos, &own.nrm), false, &local, 0);
                Arc::new(Proto { bvh: Bvh::build(&s.pos), soup: Arc::new(s), quad, mesh: Mesh::new(), mats: Vec::new() })
            })))
        });
        let (mut skins, mut sets) = (Skins::default(), BTreeMap::<&[String], u32>::new());
        let (mut protos, mut list) = (Vec::new(), Vec::new());
        let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for (oi, (id, kind)) in ids.iter().zip(kinds).enumerate() {
            let Some(o) = st.objs.peek(id) else { continue };
            let mat = *sets.entry(&o.mesh.mats).or_insert_with(|| {
                let at = skins.mats.len() as u32;
                skins.ids.clear();
                skins.of(st, &o.mesh, true);
                at
            });
            let plain = skins.mats[mat as usize..mat as usize + o.mesh.mats.len()].iter().all(|m| m.alpha == engine_core_trace::Alpha::Opaque && m.transmit <= 0.3);
            let at = kind.map(|k| k.map_or(0, |p| { protos.push(p); protos.len() - 1 }));
            for (k, x) in o.places().into_iter().enumerate().filter(|_| o.mesh.nt() > 0) {
                let odd = x.det() < 0.0;
                let xf = if odd { x.mul(flip) } else { x };
                let (l, h) = protos[at[odd as usize]].bvh.bounds();
                for c in 0..8 {
                    let p = xf.point([0, 1, 2].map(|a| if c >> a & 1 == 0 { l[a] } else { h[a] }));
                    (lo, hi) = (vmin(lo, p), vmax(hi, p));
                }
                list.push(One { mat, plain, ..Rays::one(at[odd as usize] as u32, xf, oi as u32, k as u32 + 1) });
            }
        }
        RScene::join(ids, (Soup::empty(), Vec::new(), vec![(0, 0); ids.len()], vec![0; ids.len()]), (protos, list), skins, (lo, hi), true)
    }

    fn with(st: &Stage, ids: &[String], posed: &Posed, (tree, furs): (bool, Option<&BTreeMap<String, Arc<crate::fur::Fur>>>), set: Option<(Mesh, engine_core_trace::Mat)>) -> RScene {
        let mut pelts = Vec::new();
        let (mut spans, mut each) = (Vec::with_capacity(ids.len()), Vec::with_capacity(ids.len()));
        let (mut soup, mut quad, mut skins) = (Soup::empty(), Vec::new(), Skins::default());
        let (mut protos, mut list): (Vec<Arc<Proto>>, Vec<One>) = Default::default();
        let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for (oi, id) in ids.iter().enumerate() {
            let first = soup.pos.len() as u32;
            spans.push((first, 0));
            let Some(o) = st.objs.get(id) else {
                each.push(0);
                continue;
            };
            let m = &o.mesh;
            each.push(m.nt() as u32);
            let local = skins.of(st, m, false);
            if let Some(f) = furs.and_then(|l| l.get(id)) {
                pelts.push((f.clone(), local[0], oi as u32));
                continue;
            }
            if o.inst.len() > 1 && m.nt() * o.inst.len() > CROWD && !posed.contains_key(id) {
                let flip = Xf::scale([-1.0, 1.0, 1.0]);
                let mut kind = [u32::MAX; 2];
                for (k, x) in o.places().into_iter().enumerate() {
                    let odd = x.det() < 0.0;
                    if kind[odd as usize] == u32::MAX {
                        let mut own = m.clone();
                        if odd {
                            own.transform(flip);
                        }
                        let (mut s, mut q) = (Soup::empty(), Vec::new());
                        s.take(&mut q, &own, (&own.pos, &own.nrm), false, &local, 0);
                        kind[odd as usize] = protos.len() as u32;
                        protos.push(Arc::new(Proto { bvh: Bvh::build(if tree { &s.pos } else { &[] }), soup: Arc::new(s), quad: q, mesh: own, mats: local.clone() }));
                    }
                    list.push(Rays::one(kind[odd as usize], if odd { x.mul(flip) } else { x }, oi as u32, k as u32 + 1));
                }
                let (l, h) = o.bounds();
                (lo, hi) = (vmin(lo, l), vmax(hi, h));
                continue;
            }
            let places = if posed.contains_key(id) { vec![Xf::ID] } else { o.places() };
            for place in places {
                let (wp, wn): (Vec<V3>, Vec<V3>) = match posed.get(id) {
                    Some((p, n)) if p.len() == m.nv() => (p.clone(), n.clone()),
                    _ => (m.pos.iter().map(|p| place.point(*p)).collect(), m.nrm.iter().map(|n| place.normal(*n)).collect()),
                };
                soup.take(&mut quad, m, (&wp, &wn), place.det() < 0.0, &local, oi as u32);
                for p in &wp {
                    lo = vmin(lo, *p);
                    hi = vmax(hi, *p);
                }
            }
            spans[oi].1 = soup.pos.len() as u32 - first;
        }
        if let Some((m, mat)) = set {
            spans.push((soup.pos.len() as u32, m.nt() as u32));
            each.push(m.nt() as u32);
            skins.mats.push(mat);
            skins.names.push(String::new());
            soup.take(&mut quad, &m, (&m.pos, &m.nrm), false, &[skins.mats.len() as u32 - 1], ids.len() as u32);
        }
        RScene { pelts, ..RScene::join(ids, (soup, quad, spans, each), (protos, list), skins, (lo, hi), tree) }
    }

    fn join(ids: &[String], (soup, quad, spans, each): (Soup, Vec<u8>, Vec<(u32, u32)>, Vec<u32>), (protos, list): (Vec<Arc<Proto>>, Vec<One>), skins: Skins, (mut lo, mut hi): (V3, V3), tree: bool) -> RScene {
        if soup.pos.is_empty() && list.is_empty() {
            (lo, hi) = ([-0.5; 3], [0.5; 3]);
        }
        let flat = Bvh::build(if tree { &soup.pos } else { &[] });
        let soup = Arc::new(soup);
        let (mut blas, mut inst) = (Vec::new(), Vec::new());
        if tree {
            blas.push(Blas { geo: soup.clone(), bvh: flat.bvh.clone() });
            blas.extend(protos.iter().map(|p| Blas { geo: p.soup.clone(), bvh: p.bvh.bvh.clone() }));
            inst.push(Inst::at(0, engine_core_trace::scene::IDENT, 0, [1.0; 3], 0));
            inst.extend(list.iter().map(|x| Inst::at(x.proto + 1, crate::rays::rows(x.xf), x.mat, [1.0; 3], x.obj)));
        }
        let mut sc = Scene::new(blas, inst, skins.mats, skins.texs, ids.to_vec());
        sc.set_thin(engine_core_trace::scene::THIN);
        (sc.lo, sc.hi) = (lo, hi);
        let bvh = Rays::new(flat, soup.pos.len() as u32, protos, list, tree);
        RScene { soup, bvh, quad, sc, mat_names: skins.names, names: ids.to_vec(), spans, coats: Vec::new(), pelts: Vec::new(), each, lo, hi }
    }

    pub fn comb(&mut self, st: &Stage, posed: &Posed, cams: &[engine_core_trace::Camera], h: u32, fine: f32) -> engine_api::Value {
        let worn = crate::fur_cast::wear(std::mem::take(&mut self.pelts), cams, h, fine);
        self.coats = crate::fur_cast::coats(st, &worn, posed, &|_| Xf::ID, 0.0).into_iter().map(Arc::new).collect();
        crate::fur_cast::tell(&worn, &self.names)
    }

    pub fn flat(&self, eye: V3) -> Option<Soup> {
        (!self.bvh.list.is_empty()).then(|| self.bvh.flat(&self.soup, eye, ROOM))
    }

    pub fn tris(&self) -> usize {
        self.soup.pos.len() + self.bvh.list.iter().map(|x| self.bvh.protos[x.proto as usize].soup.pos.len()).sum::<usize>()
    }

    pub fn mat_at(&self, tri: u32) -> u32 {
        self.bvh.find(tri).map_or_else(|| self.soup.mat[tri as usize], |(i, k)| self.bvh.list[i].mat + self.bvh.protos[self.bvh.list[i].proto as usize].soup.mat[k as usize])
    }

    pub fn obj_at(&self, tri: u32) -> u32 {
        self.bvh.find(tri).map_or_else(|| self.soup.obj[tri as usize], |(i, _)| self.bvh.list[i].obj)
    }

    pub fn quad_at(&self, tri: u32) -> u8 {
        self.bvh.find(tri).map_or_else(|| self.quad[tri as usize], |(i, k)| self.bvh.protos[self.bvh.list[i].proto as usize].quad[k as usize])
    }

    pub fn tri_at(&self, tri: u32) -> [V3; 3] {
        self.bvh.find(tri).map_or_else(|| self.soup.pos[tri as usize], |(i, k)| {
            let x = &self.bvh.list[i];
            self.bvh.protos[x.proto as usize].soup.pos[k as usize].map(|p| x.xf.point(p))
        })
    }

    pub fn which(&self, tri: u32) -> (&str, u32, u32) {
        if let Some((i, local)) = self.bvh.find(tri) {
            let x = &self.bvh.list[i];
            return (&self.names[x.obj as usize], x.nth, local);
        }
        let o = self.soup.obj[tri as usize] as usize;
        let offset = tri - self.spans[o].0;
        let each = self.each[o].max(1);
        (&self.names[o], offset / each + 1, offset % each)
    }

    fn hit(&self, tri: u32, t: f32, u: f32, v: f32) -> engine_core_trace::Hit {
        let (inst, tri) = self.bvh.find(tri).map_or((0, tri), |(i, k)| (i as u32 + 1, k));
        engine_core_trace::Hit { t, inst, tri, u, v }
    }

    pub fn surf(&self, h: &Hit) -> Surf {
        self.sc.surf(&self.hit(h.tri, h.t, h.u, h.v))
    }

    pub fn mat_of(&self, s: &Surf) -> &engine_core_trace::Mat {
        &self.sc.mats[s.mat]
    }

    pub fn shading_normal(&self, s: &Surf) -> V3 {
        self.sc.shading_normal(s)
    }

    pub fn base(&self, s: &Surf) -> [f32; 4] {
        self.sc.base(s)
    }

    pub fn emit(&self, s: &Surf) -> V3 {
        self.sc.emit(s, self.sc.base(s))
    }

    pub fn rough_metal(&self, s: &Surf) -> (f32, f32) {
        let (r, m, _) = self.sc.rough_metal_coat(s);
        (r, m)
    }

    pub fn solid_at(&self, tri: u32, u: f32, v: f32) -> bool {
        let m = &self.sc.mats[self.mat_at(tri) as usize];
        let engine_core_trace::Alpha::Mask(cut) = m.alpha else { return true };
        let h = self.hit(tri, 0.0, u, v);
        self.sc.alpha_at(&self.sc.inst[h.inst as usize], h.tri as usize, u, v, m) >= cut
    }
}

pub fn sample(t: &Tex, uv: V2) -> [f32; 4] {
    engine_core_trace::tex::sample(t, uv)
}

pub fn frame(p: &[V3; 3], uv: &[V2; 3], n: V3) -> Option<(V3, V3)> {
    engine_core_trace::surf::frame(p, uv, n)
}
