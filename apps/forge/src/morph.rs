use crate::clip::Clip;
use crate::pose::{self, Posed};
use crate::rig::Local;
use crate::stage::Stage;
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, topo};
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub enum Brush {
    Grab { at: V3, radius: f32, offset: V3 },
    Inflate { at: V3, radius: f32, amount: f32 },
    Scale { at: V3, radius: f32, by: V3 },
}

fn falloff(d: f32, r: f32) -> f32 {
    if d >= r {
        return 0.0;
    }
    let x = d / r;
    let k = 1.0 - x * x;
    k * k
}

pub fn brush(m: &Mesh, strokes: &[Brush]) -> Vec<V3> {
    let mut d = vec![[0f32; 3]; m.nv()];
    for s in strokes {
        for v in 0..m.nv() {
            let p = m.pos[v];
            let add_ = match *s {
                Brush::Grab { at, radius, offset } => mul(offset, falloff(dist(p, at), radius)),
                Brush::Inflate { at, radius, amount } => mul(m.nrm[v], amount * falloff(dist(p, at), radius)),
                Brush::Scale { at, radius, by } => {
                    let k = falloff(dist(p, at), radius);
                    let r = sub(p, at);
                    [r[0] * (by[0] - 1.0) * k, r[1] * (by[1] - 1.0) * k, r[2] * (by[2] - 1.0) * k]
                }
            };
            d[v] = add(d[v], add_);
        }
    }
    d
}

pub fn mirror_map(pos: &[V3], axis: usize, tol: f32) -> (Vec<u32>, usize) {
    let (lo, hi) = pos.iter().fold(([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]), |(l, h), p| (vmin(l, *p), vmax(h, *p)));
    let cell = (len(sub(hi, lo)) / 64.0).max(tol * 2.0).max(1e-6);
    let key = |p: V3| [0, 1, 2].map(|k| ((p[k] - lo[k]) / cell).floor() as i64);
    let mut grid: BTreeMap<[i64; 3], Vec<u32>> = BTreeMap::new();
    for (i, p) in pos.iter().enumerate() {
        grid.entry(key(*p)).or_default().push(i as u32);
    }
    let mut miss = 0;
    let map = (0..pos.len()).map(|i| {
        let mut q = pos[i];
        q[axis] = -q[axis];
        let c = key(q);
        let mut best = (tol * tol, u32::MAX);
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    for &j in grid.get(&[c[0] + dx, c[1] + dy, c[2] + dz]).into_iter().flatten() {
                        let e = sub(pos[j as usize], q);
                        let d2 = dot(e, e);
                        if d2 <= best.0 && (d2 < best.0 || j < best.1) {
                            best = (d2, j);
                        }
                    }
                }
            }
        }
        if best.1 == u32::MAX {
            miss += 1;
            i as u32
        } else {
            best.1
        }
    }).collect();
    (map, miss)
}

pub fn smooth_normals(pos: &[V3], idx: &[u32]) -> Vec<V3> {
    let w = topo::weld(pos, 0.0);
    let mut acc = vec![[0f32; 3]; w.n];
    for t in idx.chunks_exact(3) {
        let [a, b, c] = [t[0], t[1], t[2]].map(|v| pos[v as usize]);
        let n = cross(sub(b, a), sub(c, a));
        for v in t {
            let k = w.class[*v as usize] as usize;
            acc[k] = add(acc[k], n);
        }
    }
    (0..pos.len()).map(|v| norm_or(acc[w.class[v] as usize], [0.0, 1.0, 0.0])).collect()
}

pub fn normal_delta(m: &Mesh, mi: usize) -> Vec<V3> {
    let base = smooth_normals(&m.pos, &m.idx);
    let moved: Vec<V3> = m.pos.iter().zip(&m.morphs[mi].dpos).map(|(p, d)| add(*p, *d)).collect();
    let after = smooth_normals(&moved, &m.idx);
    (0..m.nv()).map(|v| {
        let (a, b) = (base[v], after[v]);
        let axis = cross(a, b);
        let s = len(axis);
        let n = m.nrm[v];
        if s < 1e-7 {
            return [0.0; 3];
        }
        let c = dot(a, b).clamp(-1.0, 1.0);
        let k = mul(axis, 1.0 / s);
        let r = add(add(mul(n, c), mul(cross(k, n), s)), mul(k, dot(k, n) * (1.0 - c)));
        sub(r, n)
    }).collect()
}

pub fn clip_weights(clip: &Clip, t: f32) -> BTreeMap<String, Vec<(String, f32)>> {
    let mut out: BTreeMap<String, Vec<(String, f32)>> = BTreeMap::new();
    for tr in &clip.morph {
        let w = tr.at(t);
        out.entry(tr.obj.clone()).or_default().extend(tr.names.iter().cloned().zip(w));
    }
    out
}

pub fn posed_with(st: &Stage, ids: &[String], poses: &BTreeMap<String, Vec<Local>>, weights: &BTreeMap<String, Vec<(String, f32)>>) -> Posed {
    let morphed: Vec<String> = ids.iter().filter(|i| st.objs.get(*i).is_some_and(|o| !o.mesh.morphs.is_empty() && (weights.contains_key(*i) || o.mesh.morphs.iter().any(|m| m.weight != 0.0)))).cloned().collect();
    if morphed.is_empty() {
        return pose::posed(st, ids, poses);
    }
    let mut tmp = Stage { rigs: st.rigs.clone(), ..Stage::default() };
    for id in ids {
        let Some(o) = st.objs.get(id) else { continue };
        let mut o = o.clone();
        if morphed.contains(id) {
            let w: Vec<f32> = o.mesh.morphs.iter().map(|m| weights.get(id).and_then(|l| l.iter().find(|x| x.0 == m.name)).map(|x| x.1).unwrap_or(m.weight)).collect();
            o.mesh.apply_morphs(&w);
        }
        tmp.objs.insert(id.clone(), o);
    }
    let mut out = pose::posed(&tmp, ids, poses);
    for id in &morphed {
        let o = &tmp.objs[id];
        out.entry(id.clone()).or_insert_with(|| (o.mesh.pos.iter().map(|p| o.xf.point(*p)).collect(), o.mesh.nrm.iter().map(|n| o.xf.normal(*n)).collect()));
    }
    out
}
