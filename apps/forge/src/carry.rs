use crate::ray::Bvh;
use engine_core_mesh::chan::{Attr, Morph};
use engine_core_mesh::mesh::mix_skin;
use engine_core_mesh::v::*;
use engine_core_mesh::Mesh;

#[derive(Clone, Debug)]
pub struct What<'a> {
    pub skin: bool,
    pub uv2: bool,
    pub morphs: Option<&'a [String]>,
    pub attrs: bool,
    pub bones: &'a [u16],
}

impl Default for What<'_> {
    fn default() -> Self {
        What { skin: true, uv2: true, morphs: None, attrs: true, bones: &[] }
    }
}

pub struct Report {
    pub farthest: f32,
    pub morphs: usize,
    pub skin: bool,
}

pub fn bary(t: &[V3; 3], q: V3) -> [f32; 3] {
    let (e1, e2, d) = (sub(t[1], t[0]), sub(t[2], t[0]), sub(q, t[0]));
    let (d11, d12, d22, r1, r2) = (dot(e1, e1), dot(e1, e2), dot(e2, e2), dot(d, e1), dot(d, e2));
    let det = (d11 * d22 - d12 * d12).max(1e-30);
    let (u, v) = (((r1 * d22 - r2 * d12) / det).clamp(0.0, 1.0), ((r2 * d11 - r1 * d12) / det).clamp(0.0, 1.0));
    let s = (u + v).max(1.0);
    let (u, v) = (u / s, v / s);
    [(1.0 - u - v).max(0.0), u, v]
}

pub fn nearest_all(from: &Mesh, pts: &[V3]) -> Vec<Option<(usize, [f32; 3], f32)>> {
    let soup: Vec<[V3; 3]> = (0..from.nt()).map(|t| from.tri_pos(t)).collect();
    let bvh = Bvh::build(&soup);
    let (lo, hi) = from.bounds();
    let reach = len(sub(hi, lo)) * 4.0 + 1.0;
    pts.iter().map(|p| bvh.nearest(*p, reach).map(|(t, q, d2)| (t as usize, bary(&soup[t as usize], q), d2.sqrt()))).collect()
}

pub fn carry(from: &Mesh, to: &mut Mesh, what: &What) -> Report {
    let near = nearest_all(from, &to.pos);
    let farthest = near.iter().flatten().map(|n| n.2).fold(0f32, f32::max);
    let mix3 = |v: usize, f: &dyn Fn(usize) -> V3| -> V3 {
        match near[v] {
            Some((t, w, _)) => {
                let tri = from.tri(t);
                (0..3).fold([0.0; 3], |s, k| madd(s, f(tri[k]), w[k]))
            }
            None => [0.0; 3],
        }
    };
    let skin = what.skin && from.skinned();
    if skin {
        let (mut joints, mut weights) = (Vec::with_capacity(to.nv()), Vec::with_capacity(to.nv()));
        for v in 0..to.nv() {
            let (j, w) = match near[v] {
                Some((t, w, _)) => {
                    let tri = from.tri(t);
                    let masked = |k: usize| {
                        let (jj, mut ww) = (from.joints[tri[k]], from.weights[tri[k]]);
                        for s in 0..4 {
                            if !what.bones.is_empty() && !what.bones.contains(&jj[s]) {
                                ww[s] = 0.0;
                            }
                        }
                        (jj, ww, w[k])
                    };
                    let kept: f32 = (0..3).map(|k| masked(k).1.iter().sum::<f32>() * w[k]).sum();
                    if kept > 1e-6 { mix_skin((0..3).map(masked)) } else { mix_skin((0..3).map(|k| (from.joints[tri[k]], from.weights[tri[k]], w[k]))) }
                }
                None => ([0; 4], [1.0, 0.0, 0.0, 0.0]),
            };
            joints.push(j);
            weights.push(w);
        }
        to.joints = joints;
        to.weights = weights;
    }
    if what.uv2 && !from.uv2.is_empty() {
        to.uv2 = (0..to.nv()).map(|v| {
            let u = mix3(v, &|i| [from.uv2[i][0], from.uv2[i][1], 0.0]);
            [u[0], u[1]]
        }).collect();
    }
    let mut nm = 0;
    for m in &from.morphs {
        if what.morphs.is_some_and(|l| !l.contains(&m.name)) {
            continue;
        }
        let dpos: Vec<V3> = (0..to.nv()).map(|v| mix3(v, &|i| m.dpos[i])).collect();
        let dnrm: Vec<V3> = if m.dnrm.is_empty() { Vec::new() } else { (0..to.nv()).map(|v| mix3(v, &|i| m.dnrm[i])).collect() };
        let new = Morph { name: m.name.clone(), dpos, dnrm, weight: m.weight };
        match to.morph(&m.name) {
            Some(i) => to.morphs[i] = new,
            None => to.morphs.push(new),
        }
        nm += 1;
    }
    if what.attrs {
        for a in &from.attrs {
            let vals: Vec<[f32; 4]> = (0..to.nv()).map(|v| {
                let x = mix3(v, &|i| [a.vals[i][0], a.vals[i][1], a.vals[i][2]]);
                let x = if a.dir { norm_or(x, [0.0; 3]) } else { x };
                let w = mix3(v, &|i| [a.vals[i][3], 0.0, 0.0])[0];
                [x[0], x[1], x[2], w]
            }).collect();
            let new = Attr { vals, ..a.clone() };
            match to.attr(&a.name) {
                Some(i) => to.attrs[i] = new,
                None => to.attrs.push(new),
            }
        }
    }
    Report { farthest, morphs: nm, skin }
}

pub fn worth(m: &Mesh) -> bool {
    m.skinned() || m.has_extra()
}
