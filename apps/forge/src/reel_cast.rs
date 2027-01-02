use crate::mixer::Mixer;
use crate::motion::Motion;
use crate::pool::Water;
use crate::reel_draw::Draws;
use crate::reel_skin::Skins;
use crate::scene::{RScene, Soup};
use crate::stage::Stage;
use engine_api::{ApiError, Value};
use engine_core_mesh::v::*;
use engine_core_trace::{Blas, Camera, Inst, Scene, scene::IDENT};
use std::collections::BTreeMap;
use std::sync::Arc;

pub use engine_core_trace::reel::Tri;
use engine_core_trace::reel::Fluid;

fn v4(v: V3) -> [f32; 4] {
    [v[0], v[1], v[2], 0.0]
}

fn v3(v: [f32; 4]) -> V3 {
    [v[0], v[1], v[2]]
}

pub fn flat(at: u32, p: [V3; 3], n: [V3; 3]) -> Tri {
    Tri { at, p: p.map(v4), n: n.map(v4) }
}

struct Track {
    who: Vec<usize>,
    from: f32,
    fps: f32,
    keys: Vec<Xf>,
}

pub struct Cast<'a> {
    pub st: &'a Stage,
    pub ids: Vec<String>,
    pub sc: RScene,
    pub open: f32,
    tracks: Vec<Track>,
    plays: Mixer,
    bent: Vec<String>,
    skins: Skins,
    draws: Draws,
    driven: Vec<(usize, Arc<Motion>)>,
    free: BTreeMap<usize, f32>,
    pools: Vec<(usize, Arc<dyn Water>)>,
    sprays: Vec<(usize, Arc<dyn crate::pour::Flowing>)>,
    wets: Vec<(usize, Arc<crate::pour::Wet>)>,
    now: Vec<Xf>,
    played: f32,
    boxes: Vec<(V3, V3)>,
    pub worn: Vec<crate::fur_cast::Worn>,
    pub flows: Vec<(usize, Fluid)>,
}

fn mix(a: &Xf, b: &Xf, k: f32) -> Xf {
    let l = |p: V3, q: V3| lerp(p, q, k);
    Xf { x: l(a.x, b.x), y: l(a.y, b.y), z: l(a.z, b.z), t: l(a.t, b.t) }
}

impl Track {
    fn at(&self, t: f32) -> Xf {
        let q = ((t - self.from) * self.fps).clamp(0.0, (self.keys.len() - 1) as f32);
        let i = (q as usize).min(self.keys.len() - 1);
        let k = q - i as f32;
        if k < 1e-5 || i + 1 >= self.keys.len() {
            return self.keys[i];
        }
        let (a, b) = (&self.keys[i], &self.keys[i + 1]);
        let (p, q) = (len(a.x).max(1e-9), len(b.x).max(1e-9));
        if p > q * 50.0 || q > p * 50.0 { if k < 0.5 { *a } else { *b } } else { mix(a, b, k) }
    }
}

impl<'a> Cast<'a> {
    pub fn new(st: &'a Stage, a: &Value) -> Result<Cast<'a>, ApiError> {
        Cast::of(st, a, st.objs.keys().cloned().collect(), true)
    }

    pub fn of(st: &'a Stage, a: &Value, ids: Vec<String>, drawn: bool) -> Result<Cast<'a>, ApiError> {
        let spot: BTreeMap<&str, usize> = ids.iter().enumerate().map(|(i, s)| (s.as_str(), i)).collect();
        let mut tracks = Vec::new();
        for x in a["tracks"].as_array().into_iter().flatten() {
            let who: Vec<usize> = crate::args::strs(x, "ids").iter().filter_map(|n| spot.get(n.as_str()).copied()).collect();
            let keys: Vec<Xf> = x["m"].as_array().into_iter().flatten().map(|m| {
                let v = |i: usize| m[i].as_f64().unwrap_or(0.0) as f32;
                Xf { x: [v(0), v(1), v(2)], y: [v(3), v(4), v(5)], z: [v(6), v(7), v(8)], t: [v(9), v(10), v(11)] }
            }).collect();
            if !who.is_empty() && !keys.is_empty() {
                tracks.push(Track { who, from: crate::args::f(x, "from", 0.0), fps: crate::args::f(x, "fps", 24.0).max(1.0), keys });
            }
        }
        let free = a["free"].as_array().into_iter().flatten().flat_map(|x| crate::args::strs(x, "ids").into_iter().filter_map(|n| spot.get(n.as_str()).copied()).map(|i| (i, crate::args::f(x, "at", 0.0))).collect::<Vec<_>>()).collect();
        let plays = Mixer::new(st, &a["plays"])?;
        let bent = ids.iter().filter(|i| !st.furs.contains_key(*i)).filter(|i| { let o = &st.objs[*i]; plays.faces.contains(i) || o.rig.as_ref().or(o.follow.as_ref().map(|f| &f.0)).is_some_and(|r| plays.rigs.contains(r)) }).cloned().collect();
        let mut sc = RScene::bare(st, if drawn { &ids } else { &[] }, &Default::default());
        let n = ids.len();
        let boxes = ids.iter().map(|i| st.objs[i].bounds()).collect();
        let driven = ids.iter().enumerate().filter_map(|(i, k)| Some((i, st.motions.get(k)?.clone()))).collect();
        let own = |l: &dyn Fn(&String) -> bool| ids.iter().enumerate().filter(|(_, k)| l(k)).map(|(i, _)| i).collect::<Vec<usize>>();
        let pools: Vec<(usize, Arc<dyn Water>)> = own(&|k| st.pools.contains_key(k)).into_iter().map(|i| (i, st.pools[&ids[i]].clone())).collect();
        let sprays: Vec<(usize, Arc<dyn crate::pour::Flowing>)> = own(&|k| st.sprays.contains_key(k)).into_iter().map(|i| (i, st.sprays[&ids[i]].clone())).collect();
        let wets: Vec<(usize, Arc<crate::pour::Wet>)> = own(&|k| st.wets.contains_key(k)).into_iter().map(|i| (i, st.wets[&ids[i]].clone())).collect();
        let skin = |sc: &RScene, i: usize| if !drawn { None } else { sc.soup.mat.get(sc.spans[i].0 as usize).map(|m| *m as usize) };
        for (i, p) in &pools {
            if let Some(k) = skin(&sc, *i) {
                let (look, absorb) = p.look();
                (sc.sc.mats[k].pool, sc.sc.mats[k].absorb, sc.sc.mats[k].sheer) = (Some(look), absorb, true);
            }
        }
        if drawn {
            let wet: Vec<usize> = pools.iter().map(|p| p.0).chain(own(&|k| st.sprays.contains_key(k))).collect();
            pools.iter().for_each(|(_, p)| p.settle(&sc, &wet));
        }
        for (i, _) in &sprays {
            if let Some(k) = skin(&sc, *i) {
                sc.sc.mats[k].sheer = true;
            }
        }
        let skins = Skins::new(&mut sc, &ids, if drawn { &a["paints"] } else { &Value::Null });
        let draws = Draws::new(st, &ids, &a["draws"])?;
        Ok(Cast { st, ids, sc, open: 0.0, tracks, plays, bent, skins, draws, driven, free, pools, sprays, wets, now: vec![Xf::ID; n], played: f32::NAN, boxes, worn: Vec::new(), flows: Vec::new() })
    }

    pub fn at(&self, t: f32) -> Vec<Xf> {
        let mut l = vec![Xf::ID; self.ids.len()];
        for tr in &self.tracks {
            let x = tr.at(t);
            tr.who.iter().for_each(|i| l[*i] = x);
        }
        for (i, m) in &self.driven {
            if self.free.get(i).is_none_or(|from| t >= *from) {
                l[*i] = m.at(t).unwrap_or(Xf::ID);
            }
        }
        l
    }

    pub fn shapes(&self, t: f32) -> Result<BTreeMap<String, (Vec<V3>, Vec<V3>)>, ApiError> {
        let mut out = if self.plays.idle() { BTreeMap::new() } else { crate::morph::posed_with(self.st, &self.bent, &self.plays.poses(self.st, t)?, &self.plays.face(self.st, t)?) };
        for (i, m) in &self.driven {
            if let Some(p) = m.shape(t) {
                let n = crate::morph::smooth_normals(&p, &self.st.objs[&self.ids[*i]].mesh.idx);
                out.insert(self.ids[*i].clone(), (p, n));
            }
        }
        self.draws.shape(self.st, t, &mut out);
        Ok(out)
    }

    pub fn mist(&self, t: f32, eye: V3) -> Vec<engine_core_trace::FogVol> {
        self.pools.iter().flat_map(|(_, p)| p.mist(t, eye)).collect()
    }

    pub fn sunk(&mut self, set: &mut engine_core_trace::Setup) -> Option<V3> {
        let mut deep = None;
        for (i, p) in &self.pools {
            let (look, absorb) = p.look();
            let hue: V3 = [0, 1, 2].map(|k| look.scatter[k] / absorb[k].max(1e-4));
            let m = &mut self.sc.sc.mats[self.sc.soup.mat[self.sc.spans[*i].0 as usize] as usize];
            m.base = [1.0; 4];
            let Some(down) = p.level().map(|l| l - set.cam.pos[1]).filter(|d| *d > 0.0) else { continue };
            m.casts = false;
            let dim = absorb.map(|a| (-a * down * 0.6).exp());
            let light = set.sky.env.iter().fold([0.3; 3], |s, c| vmax(s, *c));
            (set.fog.density, set.fog.color) = ((absorb[0] + absorb[1] + absorb[2]) / 3.0, [0, 1, 2].map(|k| hue[k] * light[k] * dim[k] * 2.0));
            set.lamps.iter_mut().for_each(|l| if let engine_core_trace::Lamp::Dir { rgb, .. } = l { *rgb = [0, 1, 2].map(|k| rgb[k] * dim[k]) });
            deep = Some(set.fog.color);
        }
        deep
    }

    pub fn damp(&self, i: usize, t: f32) -> Option<Vec<f32>> {
        self.wets.iter().find(|w| w.0 == i).map(|w| w.1.at(t))
    }

    pub fn pliant(&self, i: usize) -> bool {
        let own = self.bent.contains(&self.ids[i]) || self.driven.iter().any(|d| d.0 == i && !matches!(d.1.keys, crate::motion::Keys::Rigid(_))) || self.draws.names().any(|n| *n == self.ids[i]) || self.wets.iter().any(|w| w.0 == i);
        own && self.sc.spans[i].1 as usize == self.st.objs[&self.ids[i]].mesh.nt()
    }

    pub fn poured(&self, t: f32) -> BTreeMap<String, (Vec<V3>, Vec<V3>)> {
        self.sprays.iter().map(|(i, s)| {
            let l = s.place(t, 0.0, 0, self.st.objs[&self.ids[*i]].mesh.pos[0]);
            (self.ids[*i].clone(), (l.iter().flat_map(|x| x.p.map(v3)).collect(), l.iter().flat_map(|x| x.n.map(v3)).collect()))
        }).collect()
    }

    pub fn pose(&self, rig: &str, t: f32) -> Result<Vec<crate::rig::Local>, ApiError> {
        self.plays.pose(self.st, rig, t)
    }

    pub fn faces(&self, t: f32) -> Result<crate::mixer::Weights, ApiError> {
        self.plays.face(self.st, t)
    }

    pub fn stirs(&self, i: usize) -> bool {
        self.tracks.iter().any(|t| t.who.contains(&i)) || self.driven.iter().any(|d| d.0 == i) || self.bent.contains(&self.ids[i])
    }

    pub fn loose(&self) -> std::collections::BTreeSet<u32> {
        self.sprays.iter().map(|s| s.0 as u32).collect()
    }

    pub fn flowing(&self) -> Vec<String> {
        let soft = self.driven.iter().filter(|(_, m)| !matches!(m.keys, crate::motion::Keys::Rigid(_))).map(|(i, _)| self.ids[*i].clone());
        soft.chain(self.draws.names().cloned()).collect()
    }

    pub fn sink(&self, i: usize) -> V3 {
        self.sc.soup.pos[self.sc.spans[i].0 as usize][0]
    }

    pub fn spill(&self, i: usize, t: f32) -> Vec<Tri> {
        self.sprays.iter().filter(|s| s.0 == i).flat_map(|s| s.1.place(t, self.open, self.sc.spans[i].0, self.sink(i))).collect()
    }

    pub fn step(&mut self, t: f32, bake: bool, eye: Option<(&Camera, f32)>) -> Result<(Vec<Xf>, bool, Vec<Tri>), ApiError> {
        let next = self.at(t);
        let changed = next != self.now;
        let fresh = self.played != t;
        let shapes = if fresh && bake { self.shapes(t)? } else { BTreeMap::new() };
        self.played = t;
        let (mut out, mut flows) = (Vec::new(), Vec::new());
        for (i, p) in self.pools.iter().filter(|_| fresh) {
            let (pos, nrm) = p.skin(t, eye);
            let (m, first) = (&self.st.objs[&self.ids[*i]].mesh, self.sc.spans[*i].0);
            out.extend((0..m.nt()).map(|k| { let v = m.tri(k); Tri { at: first + k as u32, p: v.map(|j| pos[j]), n: v.map(|j| nrm[j]) } }));
        }
        for (i, s) in self.sprays.iter().filter(|_| fresh) {
            match s.fluid(t).filter(|_| !bake) {
                Some(f) => flows.push((*i, f)),
                None => out.extend(s.place(t, self.open, self.sc.spans[*i].0, self.sink(*i))),
            }
        }
        for (i, x) in next.iter().enumerate() {
            let own = shapes.get(&self.ids[i]);
            if !bake && self.pliant(i) {
                continue;
            }
            let damp = self.damp(i, t).filter(|_| fresh);
            if own.is_none() && damp.is_none() && (!bake || *x == self.now[i]) {
                continue;
            }
            let (start, n) = self.sc.spans[i];
            let m = &self.st.objs[&self.ids[i]].mesh;
            for k in 0..n {
                let g = (start + k) as usize;
                let (p, q) = match own {
                    Some((p, q)) if p.len() == m.nv() => { let v = m.tri(k as usize); (v.map(|j| p[j]), v.map(|j| q[j])) }
                    _ => (self.sc.soup.pos[g], self.sc.soup.nrm[g]),
                };
                let mut one = if bake { flat(g as u32, p.map(|p| x.point(p)), q.map(|q| x.normal(q))) } else { flat(g as u32, p, q) };
                if let Some(l) = &damp {
                    let v = m.tri(k as usize % m.nt().max(1));
                    (0..3).for_each(|j| one.n[j][3] = l.get(v[j]).copied().unwrap_or(0.0));
                }
                out.push(one);
            }
        }
        self.flows = flows;
        self.now = next.clone();
        Ok((next, changed, out))
    }

    pub fn travel(&self, (t0, c0): (f32, &Camera), (t1, c1): (f32, &Camera), w: u32, h: u32) -> u32 {
        let (a, b) = (self.at(t0), self.at(t1));
        let aspect = w as f32 / h as f32;
        let mut most = 0f32;
        for (i, m) in &self.driven {
            if let (Some(p), Some(q)) = (m.drift(t0), m.drift(t1))
                && let (Some(x), Some(y)) = (c0.project(p, aspect), c1.project(q, aspect))
                && x.0.abs() < 1.5 && x.1.abs() < 1.5 && !self.pools.iter().any(|p| p.0 == *i)
            {
                let d = ((x.0 - y.0) * w as f32, (x.1 - y.1) * h as f32);
                most = most.max((d.0 * d.0 + d.1 * d.1).sqrt() * 0.5);
            }
        }
        if !self.pools.is_empty() {
            return (most.min(64.0) * 3.0) as u32;
        }
        for (i, (lo, hi)) in self.boxes.iter().enumerate() {
            if a[i].det().abs() < 1e-6 || b[i].det().abs() < 1e-6 {
                continue;
            }
            for k in 0..8 {
                let p = [0, 1, 2].map(|c| if k >> c & 1 == 0 { lo[c] } else { hi[c] });
                if let (Some(x), Some(y)) = (c0.project(a[i].point(p), aspect), c1.project(b[i].point(p), aspect)) {
                    if x.0.abs() < 1.3 && x.1.abs() < 1.3 {
                        let d = ((x.0 - y.0) * w as f32, (x.1 - y.1) * h as f32);
                        most = most.max((d.0 * d.0 + d.1 * d.1).sqrt() * 0.5);
                    }
                }
            }
        }
        if !self.bent.is_empty() && let (Ok(x), Ok(y)) = (self.shapes(t0), self.shapes(t1)) {
            for (i, id) in self.ids.iter().enumerate().filter(|(i, _)| a[*i].det().abs() > 1e-6 && b[*i].det().abs() > 1e-6) {
                let (Some((p, _)), Some((q, _))) = (x.get(id), y.get(id)) else { continue };
                for (p, q) in p.iter().zip(q).step_by((p.len() / 300).max(1)) {
                    if let (Some(x), Some(y)) = (c0.project(a[i].point(*p), aspect), c1.project(b[i].point(*q), aspect)) && x.0.abs() < 1.3 && x.1.abs() < 1.3 {
                        let d = ((x.0 - y.0) * w as f32, (x.1 - y.1) * h as f32);
                        most = most.max((d.0 * d.0 + d.1 * d.1).sqrt() * 0.5);
                    }
                }
            }
        }
        most.min(400.0) as u32
    }

    pub fn paint(&mut self, t: f32) -> bool {
        self.skins.paint(&mut self.sc.sc.mats, t);
        !self.skins.idle()
    }

    pub fn moving(&self) -> bool {
        !self.skins.idle() || self.draws.names().next().is_some() || !self.plays.idle() || !self.driven.is_empty() || !self.pools.is_empty() || !self.sprays.is_empty() || !self.wets.is_empty() || self.tracks.iter().any(|t| t.keys.iter().any(|k| *k != t.keys[0]))
    }

    pub fn sampled(&self, i: usize, picks: &[u32], t: f32) -> Vec<(V3, V3)> {
        let first = self.sc.spans[i].0 as usize;
        let shape = self.driven.iter().find(|d| d.0 == i).and_then(|d| d.1.shape(t));
        let at = self.at(t)[i];
        let m = &self.st.objs[&self.ids[i]].mesh;
        picks.iter().map(|k| {
            let p = match &shape {
                Some(l) if l.len() == m.nv() => m.tri(*k as usize).map(|j| l[j]),
                _ => self.sc.soup.pos[first + *k as usize].map(|p| at.point(p)),
            };
            (mul(add(add(p[0], p[1]), p[2]), 1.0 / 3.0), norm_or(cross(sub(p[1], p[0]), sub(p[2], p[0])), Y))
        }).collect()
    }

    pub fn box_of(&self, i: usize) -> (V3, V3) {
        self.boxes[i]
    }

    pub fn live(&self) -> Vec<bool> {
        let mut live = vec![false; self.ids.len()];
        self.tracks.iter().flat_map(|t| &t.who).for_each(|i| live[*i] = true);
        self.driven.iter().map(|d| d.0).chain(self.pools.iter().map(|d| d.0)).chain(self.sprays.iter().map(|d| d.0)).chain(self.wets.iter().map(|d| d.0)).for_each(|i| live[i] = true);
        self.ids.iter().enumerate().for_each(|(i, n)| live[i] |= self.bent.contains(n));
        self.draws.names().filter_map(|n| self.ids.iter().position(|i| i == n)).for_each(|i| live[i] = true);
        live
    }

    pub fn physical(&self, i: usize) -> bool {
        self.driven.iter().any(|d| d.0 == i)
    }

    pub fn points(&self, who: &[String], most: usize) -> Vec<(usize, V3, V3)> {
        let l: Vec<usize> = self.ids.iter().enumerate().filter(|(_, n)| who.contains(n)).map(|(i, _)| i).collect();
        let total: u32 = l.iter().map(|i| self.sc.spans[*i].1).sum();
        let gap = (total as usize / most.max(1)).max(1);
        let s = &self.sc.soup;
        l.iter().flat_map(|i| { let (a, n) = self.sc.spans[*i]; (a..a + n).map(move |g| (*i, g as usize)) }).step_by(gap).map(|(i, g)| (i, mul(add(add(s.pos[g][0], s.pos[g][1]), s.pos[g][2]), 1.0 / 3.0), norm_or(cross(sub(s.pos[g][1], s.pos[g][0]), sub(s.pos[g][2], s.pos[g][0])), Y))).collect()
    }
}

type Tree = Arc<engine_core_trace::bvh::Bvh>;

type Dye = BTreeMap<u32, [[u8; 4]; 3]>;

type Own = ([V3; 3], [V3; 3], [f32; 3]);

pub struct Slow {
    still: Option<(Arc<Soup>, Tree, Vec<Tree>)>,
    tris: BTreeMap<u32, Own>,
    live: Vec<bool>,
    wet: Vec<Option<V3>>,
    dye: Dye,
}

fn part(s: &Soup, keep: impl Fn(usize) -> bool, own: &BTreeMap<u32, Own>, dye: &Dye) -> Soup {
    let l: Vec<usize> = (0..s.pos.len()).filter(|g| keep(*g)).collect();
    Soup {
        pos: l.iter().map(|g| own.get(&(*g as u32)).map_or(s.pos[*g], |x| x.0)).collect(),
        nrm: l.iter().map(|g| own.get(&(*g as u32)).map_or(s.nrm[*g], |x| x.1)).collect(),
        uv: l.iter().map(|g| s.uv[*g]).collect(),
        col: l.iter().map(|g| if let Some(c) = dye.get(&(*g as u32)) { *c } else { own.get(&(*g as u32)).filter(|x| x.2 != [0.0; 3]).map_or(s.col[*g], |x| [0, 1, 2].map(|k| { let c = s.col[*g][k]; let d = |v: u8| (v as f32 * (1.0 - 0.5 * x.2[k])) as u8; [d(c[0]), d(c[1]), d(c[2]), c[3]] })) }).collect(),
        mat: l.iter().map(|g| s.mat[*g]).collect(),
        obj: l.iter().map(|g| s.obj[*g]).collect(),
    }
}

impl Slow {
    pub fn new(c: &Cast) -> Slow {
        Slow { still: None, tris: BTreeMap::new(), live: c.live(), wet: (0..c.ids.len()).map(|i| c.pools.iter().find(|p| p.0 == i).map(|p| { let (l, a) = p.1.look(); [0, 1, 2].map(|k| (l.scatter[k] / a[k].max(1e-4) * 0.7).min(1.0)) })).collect(), dye: Dye::new() }
    }

    pub fn scene(&mut self, c: &Cast, new: &[Tri]) -> Scene {
        let s = &c.sc.soup;
        for t in new {
            let hue = self.wet[s.obj[t.at as usize] as usize];
            if let Some(c) = hue {
                self.dye.insert(t.at, t.n.map(|n| { let q = lerp(c, [0.8; 3], (n[3] / 65536.0).floor() / 255.0).map(|x| (x * 255.0) as u8); [q[0], q[1], q[2], 255] }));
            }
            self.tris.insert(t.at, (t.p.map(v3), t.n.map(v3), if hue.is_some() { [0.0; 3] } else { t.n.map(|n| n[3]) }));
        }
        let crowd = &c.sc.bvh;
        let (still, tree, kinds) = self.still.get_or_insert_with(|| {
            let g = Arc::new(part(s, |g| !self.live[s.obj[g] as usize], &BTreeMap::new(), &Dye::new()));
            let b = Blas::new(g.clone());
            (g, b.bvh, crowd.protos.iter().map(|p| Blas::new(p.soup.clone()).bvh).collect())
        });
        let mut blas = Vec::new();
        if !still.pos.is_empty() {
            blas.push(Blas { geo: still.clone(), bvh: tree.clone() });
        }
        if self.live.iter().any(|x| *x) {
            blas.push(Blas::new(Arc::new(part(s, |g| self.live[s.obj[g] as usize], &self.tris, &self.dye))));
        }
        let mut inst: Vec<Inst> = (0..blas.len()).map(|i| Inst::at(i as u32, IDENT, 0, [1.0; 3], 0)).collect();
        let first = blas.len() as u32;
        blas.extend(crowd.protos.iter().zip(&*kinds).map(|(p, b)| Blas { geo: p.soup.clone(), bvh: b.clone() }));
        inst.extend(crowd.list.iter().map(|x| Inst::at(first + x.proto, crate::rays::rows(x.xf), 0, [1.0; 3], x.obj)));
        let mut sc = Scene::new(blas, inst, c.sc.sc.mats.clone(), c.sc.sc.texs.clone(), c.ids.clone());
        (sc.lo, sc.hi, sc.bump) = (c.sc.lo, c.sc.hi, c.sc.sc.bump);
        sc
    }
}
