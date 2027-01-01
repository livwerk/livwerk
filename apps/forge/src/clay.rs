use crate::args;
use crate::ray::Bvh;
use crate::stage::{Mat, Obj, Stage, stage};
use engine_api::{ApiError, Registry, json};
use engine_core_mesh::chan::Morph;
use engine_core_mesh::v::*;
use engine_core_mesh::Mesh;
use std::collections::BTreeMap;

struct Skin {
    pos: Vec<V3>,
    tris: Vec<[u32; 3]>,
    near: Vec<Vec<u32>>,
}

fn round() -> Skin {
    let g = 1.618_034;
    let pos = [[-1.0, g, 0.0], [1.0, g, 0.0], [-1.0, -g, 0.0], [1.0, -g, 0.0], [0.0, -1.0, g], [0.0, 1.0, g], [0.0, -1.0, -g], [0.0, 1.0, -g], [g, 0.0, -1.0], [g, 0.0, 1.0], [-g, 0.0, -1.0], [-g, 0.0, 1.0]].map(norm).to_vec();
    let tris = vec![[0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11], [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8], [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9], [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1]];
    Skin { pos, tris, near: Vec::new() }.linked()
}

impl Skin {
    fn linked(mut self) -> Skin {
        self.near = vec![Vec::new(); self.pos.len()];
        for t in &self.tris {
            for k in 0..3 {
                self.near[t[k] as usize].push(t[(k + 1) % 3]);
            }
        }
        self
    }

    fn finer(self, twin: &mut [&mut Vec<V3>]) -> Skin {
        let mut mid: BTreeMap<(u32, u32), u32> = BTreeMap::new();
        let mut n = self.pos.len() as u32;
        let mut pos = self.pos;
        let mut tris = Vec::with_capacity(self.tris.len() * 4);
        for t in &self.tris {
            let m = [0, 1, 2].map(|k| {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                *mid.entry((a.min(b), a.max(b))).or_insert_with(|| {
                    pos.push(norm(add(pos[a as usize], pos[b as usize])));
                    twin.iter_mut().for_each(|l| { let p = mul(add(l[a as usize], l[b as usize]), 0.5); l.push(p) });
                    n += 1;
                    n - 1
                })
            });
            tris.extend([[t[0], m[0], m[2]], [t[1], m[1], m[0]], [t[2], m[2], m[1]], m]);
        }
        Skin { pos, tris, near: Vec::new() }.linked()
    }

    fn normals(&self, pos: &[V3]) -> Vec<V3> {
        let mut out = vec![[0.0; 3]; pos.len()];
        for t in &self.tris {
            let [a, b, c] = t.map(|v| pos[v as usize]);
            let n = cross(sub(b, a), sub(c, a));
            t.iter().for_each(|v| out[*v as usize] = add(out[*v as usize], n));
        }
        out.into_iter().map(|n| norm_or(n, Y)).collect()
    }

    fn pull(&self, pos: &mut [V3], spots: &[V3], size: f32) {
        let own: Vec<[V3; 3]> = self.tris.iter().map(|t| t.map(|v| pos[v as usize])).collect();
        let tree = Bvh::build(&own);
        let far = crate::par::rows(spots.len() as u32, &|i| tree.nearest(spots[i as usize], size * 4.0).filter(|x| x.2 > size * size * 1e-4));
        let mut sum = vec![([0.0f32; 3], 0.0f32); pos.len()];
        for (p, hit) in spots.iter().zip(far) {
            let Some((t, q, d2)) = hit else { continue };
            for v in self.tris[t as usize] {
                let s = &mut sum[v as usize];
                *s = (madd(s.0, sub(*p, q), d2), s.1 + d2);
            }
        }
        pos.iter_mut().zip(sum).filter(|x| x.1.1 > 0.0).for_each(|(p, (d, w))| *p = madd(*p, d, 0.7 / w));
    }

    fn wrap(&self, pos: &mut Vec<V3>, on: &Bvh, spots: &[V3], size: f32, rounds: u32, last: bool) {
        for r in 0..rounds {
            if r + 3 < rounds {
                self.pull(pos, spots, size);
            }
            let nrm = self.normals(pos);
            let calm = if last && r + 3 >= rounds { 0.15 } else { 0.5 };
            let next = crate::par::rows(pos.len() as u32, &|i| {
                let (p, n) = (pos[i as usize], nrm[i as usize]);
                let ring = &self.near[i as usize];
                let mean = mul(ring.iter().fold([0.0; 3], |s, k| add(s, pos[*k as usize])), 1.0 / ring.len().max(1) as f32);
                let soft = lerp(p, mean, calm);
                let deep = on.hit(madd(soft, n, size * 0.02), mul(n, -1.0), 0.0, size).filter(|h| h.t < size * 0.6).map(|h| madd(madd(soft, n, size * 0.02), n, -h.t));
                let close = on.nearest(soft, size * 4.0).map(|x| x.1).unwrap_or(soft);
                let to = match deep { Some(d) if dist(d, soft) < dist(close, soft) * 3.0 + size * 0.01 => d, _ => close };
                lerp(soft, to, if last { 0.9 } else { 0.6 })
            });
            *pos = next;
        }
    }
}

const SMALL: f32 = 0.02;
const MOST: usize = 16;

struct Side {
    tris: Vec<[V3; 3]>,
    of: Vec<u32>,
    mats: Vec<String>,
    tint: Vec<(V3, f32)>,
}

fn side(st: &Stage, ids: &[String]) -> Result<Side, ApiError> {
    let mut out = Side { tris: Vec::new(), of: Vec::new(), mats: Vec::new(), tint: Vec::new() };
    for id in ids {
        let m = st.obj(id)?.whole();
        for t in 0..m.nt() {
            let name = m.mats.get(m.tri_mat[t] as usize).cloned().unwrap_or_default();
            let k = out.mats.iter().position(|x| *x == name).unwrap_or_else(|| {
                out.mats.push(name);
                out.tint.push(([0.0; 3], 0.0));
                out.mats.len() - 1
            });
            let p = m.tri_pos(t);
            let area = len(cross(sub(p[1], p[0]), sub(p[2], p[0]))).max(1e-12);
            let c = m.idx[t * 3..t * 3 + 3].iter().fold([0.0; 3], |s, v| { let c = m.col.get(*v as usize).copied().unwrap_or([255; 4]); add(s, [0, 1, 2].map(|k| c[k] as f32 / 765.0)) });
            out.tint[k] = (madd(out.tint[k].0, c, area), out.tint[k].1 + area);
            out.tris.push(p);
            out.of.push(k as u32);
        }
    }
    if out.tris.is_empty() { Err(ApiError::bad_args("There is nothing to shape the clay from")) } else { Ok(out) }
}

struct Look {
    mat: Mat,
    color: V3,
    rough: f32,
    metal: f32,
    glow: V3,
}

fn look(st: &Stage, s: &Side, k: usize) -> Look {
    let mat = st.mats.get(&s.mats[k]).cloned().unwrap_or_default();
    let m = mat.trace("", &mut |_| None);
    let tex = mat.base_tex.as_ref().and_then(|t| st.texs.get(t)).map_or([1.0; 3], |t| crate::glb_bake::mean(t));
    let worn = mul(s.tint[k].0, 1.0 / s.tint[k].1.max(1e-12));
    Look { color: [0, 1, 2].map(|i| mat.base[i] * tex[i] * worn[i]), rough: m.rough, metal: m.metal, glow: m.emit_rgb, mat }
}

fn between(a: &Look, b: &Look) -> Mat {
    let mut m = Mat { kind: a.mat.kind.clone(), base: [a.color[0], a.color[1], a.color[2], 1.0], two_sided: true, ..Mat::default() };
    for k in a.mat.params.keys().chain(b.mat.params.keys()).filter(|k| k.starts_with("surf.")) {
        let (x, y) = (a.mat.get(k), b.mat.get(k));
        if x.len() == y.len() {
            let _ = m.set(k, &x.iter().zip(&y).map(|(p, q)| (p + q) * 0.5).collect::<Vec<_>>());
        }
    }
    let _ = m.set("surf.rough", &[a.rough]);
    let _ = m.set("surf.metal", &[a.metal]);
    let _ = m.set("surf.emit_rgb", &a.glow);
    m
}

fn inmost(pos: &[V3], nrm: &[V3], on: &Bvh, size: f32) -> V3 {
    let step = (pos.len() / 400).max(1);
    let spot = (0..pos.len()).step_by(step).filter_map(|i| {
        let n = mul(nrm[i], -1.0);
        let p = madd(pos[i], n, on.hit(madd(pos[i], n, size * 1e-3), n, 0.0, size)?.t * 0.5);
        Some((on.nearest(p, size)?.2, p))
    }).max_by(|a, b| a.0.total_cmp(&b.0));
    spot.map_or(pos[0], |x| x.1)
}

fn sorts(skin: &Skin, pos: &[Vec<V3>; 2], trees: &[Bvh; 2], two: &[Side; 2], size: [f32; 2]) -> Vec<([u32; 2], Vec<usize>)> {
    let near = |k: usize, t: &[u32; 3]| {
        let c = mul(t.iter().fold([0.0; 3], |s, v| add(s, pos[k][*v as usize])), 1.0 / 3.0);
        trees[k].nearest(c, size[k] * 4.0).map_or(0, |x| two[k].of[x.0 as usize])
    };
    let pairs = crate::par::rows(skin.tris.len() as u32, &|t| [0, 1].map(|k| near(k, &skin.tris[t as usize])));
    let mut all: BTreeMap<[u32; 2], Vec<usize>> = BTreeMap::new();
    pairs.into_iter().enumerate().for_each(|(i, p)| all.entry(p).or_default().push(i));
    let mut l: Vec<([u32; 2], Vec<usize>)> = all.into_iter().collect();
    l.sort_by_key(|x| core::cmp::Reverse(x.1.len()));
    for (p, t) in l.split_off(l.len().min(MOST)) {
        let k = l.iter().position(|x| x.0[0] == p[0]).or_else(|| l.iter().position(|x| x.0[1] == p[1])).unwrap_or(0);
        l[k].1.extend(t);
    }
    l
}

fn spread(on: &[[V3; 3]], tree: &Bvh, size: f32) -> Vec<V3> {
    let area = |t: &[V3; 3]| len(cross(sub(t[1], t[0]), sub(t[2], t[0])));
    let each = on.iter().map(area).sum::<f32>().max(1e-12) / 4000.0;
    let (mut owed, mut k, mut out) = (0.0, 0u32, Vec::new());
    for t in on {
        owed += area(t) / each;
        while owed >= 1.0 {
            owed -= 1.0;
            k += 1;
            let (u, v) = ((k as f32 * 0.754_877_7).fract(), (k as f32 * 0.569_840_3).fract());
            let (u, v) = if u + v > 1.0 { (1.0 - u, 1.0 - v) } else { (u, v) };
            out.push(madd(madd(t[0], sub(t[1], t[0]), u), sub(t[2], t[0]), v));
        }
    }
    let round = round();
    let open = crate::par::rows(out.len() as u32, &|i| round.pos.iter().any(|d| on_air(tree, out[i as usize], *d, size)));
    out.into_iter().zip(open).filter(|x| x.1).map(|x| x.0).collect()
}

fn on_air(tree: &Bvh, p: V3, d: V3, size: f32) -> bool {
    tree.hit(madd(p, d, size * 1e-3), d, 0.0, size * 2.0).is_none()
}

fn miss(pos: &[V3], spots: &[V3], skin: &Skin) -> f32 {
    let own: Vec<[V3; 3]> = skin.tris.iter().map(|t| t.map(|v| pos[v as usize])).collect();
    let back = Bvh::build(&own);
    let mut l: Vec<f32> = spots.iter().filter_map(|p| back.nearest(*p, f32::MAX).map(|x| x.2.sqrt())).collect();
    l.sort_by(f32::total_cmp);
    l.get(l.len() * 98 / 100).copied().unwrap_or(0.0)
}

pub fn register(reg: &mut Registry) {
    reg.command("clip.clay", "Closed skins that fit one shape and, as a face shape, another", |ctx, a| {
        let st = stage(ctx);
        let two = [side(st, &args::strs(a, "from"))?, side(st, &args::strs(a, "to"))?];
        let trees = two.each_ref().map(|t| Bvh::build(&t.tris));
        let boxes = two.each_ref().map(|t| t.tris.iter().flatten().fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| (vmin(l, *p), vmax(h, *p))));
        let size = boxes.map(|(l, h)| dist(l, h));
        let spots = [0, 1].map(|k| spread(&two[k].tris, &trees[k], size[k]));
        let mut skin = round().finer(&mut []).finer(&mut []);
        let mut pos = boxes.map(|(l, h)| {
            let (c, r) = (mul(add(l, h), 0.5), mul(sub(h, l), 0.56));
            skin.pos.iter().map(|d| [0, 1, 2].map(|k| c[k] + d[k] * r[k])).collect::<Vec<V3>>()
        });
        let levels = args::u(a, "levels", 3).clamp(1, 4);
        for l in 0..=levels {
            if l > 0 {
                let [x, y] = &mut pos;
                skin = skin.finer(&mut [x, y]);
            }
            for k in 0..2 {
                skin.wrap(&mut pos[k], &trees[k], &spots[k], size[k], if l == levels { 10 } else { 24 }, l == levels);
            }
        }
        let off = [0, 1].map(|k| miss(&pos[k], &spots[k], &skin));
        let nrm = pos.each_ref().map(|p| skin.normals(p));
        let core = inmost(&pos[0], &nrm[0], &trees[0], size[0]);
        let shrunk = |p: V3| madd(core, sub(p, core), SMALL);
        let id = args::s(a, "id", "clay").to_string();
        let mut parts = Vec::new();
        for (k, (pair, tris)) in sorts(&skin, &pos, &trees, &two, size).into_iter().enumerate() {
            let (x, y) = (look(st, &two[0], pair[0] as usize), look(st, &two[1], pair[1] as usize));
            let name = format!("{id}.{}", k + 1);
            st.mats.insert(name.clone(), between(&x, &y));
            let mut m = Mesh { mats: vec![name.clone()], ..Mesh::default() };
            let (mut at, mut dpos, mut dnrm) = (BTreeMap::new(), Vec::new(), Vec::new());
            for t in tris {
                let v = skin.tris[t].map(|v| *at.entry(v).or_insert_with(|| {
                    let (i, d) = (v as usize, skin.pos[v as usize]);
                    dpos.push(mul(sub(pos[1][i], pos[0][i]), SMALL));
                    dnrm.push(sub(nrm[1][i], nrm[0][i]));
                    m.push(shrunk(pos[0][i]), nrm[0][i], [0.5 + engine_core_base::fm::atan2f(d[0], d[2]) / (2.0 * engine_core_base::fm::PIF), 0.5 - d[1] * 0.5], [255; 4])
                }));
                m.push_tri(v[0], v[1], v[2], 0);
            }
            m.morphs.push(Morph { name: "clay".into(), dpos, dnrm, weight: 0.0 });
            st.objs.insert(name.clone(), Obj::new(m));
            parts.push(json!({"id": name, "color": [x.color, y.color], "rough": [x.rough, y.rough], "metal": [x.metal, y.metal], "glow": [x.glow, y.glow]}));
        }
        Ok(json!({"core": core, "grow": 1.0 / SMALL, "off": off, "size": size, "parts": parts}))
    }).open().inner();
}
