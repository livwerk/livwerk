use crate::clip;
use crate::q;
use crate::rig::{Local, Rig};
use crate::stage::Stage;
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use std::collections::BTreeMap;

pub type Posed = BTreeMap<String, (Vec<V3>, Vec<V3>)>;

pub fn posed(st: &Stage, ids: &[String], poses: &BTreeMap<String, Vec<Local>>) -> Posed {
    let mut out = Posed::new();
    for id in ids {
        let Some(o) = st.objs.get(id) else { continue };
        let name = o.rig.as_ref().or(o.follow.as_ref().map(|f| &f.0));
        let Some(rig) = name.and_then(|n| st.rigs.get(n)) else { continue };
        let local = name.and_then(|n| poses.get(n)).cloned().unwrap_or_else(|| rig.rest_local());
        let m = &o.mesh;
        if o.rig.is_some() && m.skinned() {
            let mats = rig.skin_mats(&local);
            let (p, n): (Vec<V3>, Vec<V3>) = (m.pos.iter().map(|p| o.xf.point(*p)).collect(), m.nrm.iter().map(|n| o.xf.normal(*n)).collect());
            out.insert(id.clone(), clip::skin(&p, &n, &m.joints, &m.weights, &mats));
        } else if let Some(b) = o.follow.as_ref().and_then(|f| rig.find(&f.1)) {
            let xf = rig.skin_mats(&local)[b].mul(o.xf);
            out.insert(id.clone(), (m.pos.iter().map(|p| xf.point(*p)).collect(), m.nrm.iter().map(|n| xf.normal(*n)).collect()));
        }
    }
    out
}

pub struct Stress {
    pub worst: String,
    pub stretch: f32,
    pub crushed: usize,
    pub volume_change: f32,
    pub poses: usize,
}

pub fn stress(m: &Mesh, rig: &Rig, angle: f32) -> Stress {
    let rest = rig.rest_local();
    let mut used = vec![false; rig.bones.len()];
    for (j, w) in m.joints.iter().zip(&m.weights) {
        for k in 0..4 {
            if w[k] > 0.05 {
                used[j[k] as usize] = true;
            }
        }
    }
    let edges: Vec<(usize, usize)> = (0..m.nt()).flat_map(|t| {
        let [a, b, c] = m.tri(t);
        [(a, b), (b, c), (c, a)]
    }).collect();
    let rest_len: Vec<f32> = edges.iter().map(|(a, b)| dist(m.pos[*a], m.pos[*b])).collect();
    let rest_area: Vec<f32> = (0..m.nt()).map(|t| len(m.face_normal(t))).collect();
    let rest_vol = m.volume();
    let mut out = Stress { worst: String::new(), stretch: 1.0, crushed: 0, volume_change: 0.0, poses: 0 };
    for b in (0..rig.bones.len()).filter(|b| used[*b] && rig.bones[*b].parent >= 0) {
        for (axis, name) in [(X, "x"), (Y, "y"), (Z, "z")] {
            for sign in [1.0f32, -1.0] {
                let mut local = rest.clone();
                local[b].1 = q::mul(rest[b].1, q::axis_angle(axis, angle * sign));
                let (p, _) = clip::skin(&m.pos, &m.nrm, &m.joints, &m.weights, &rig.skin_mats(&local));
                let mut ratio: Vec<f32> = edges.iter().zip(&rest_len).filter(|(_, l)| **l > 1e-9).map(|((a, c), l)| dist(p[*a], p[*c]) / l).collect();
                ratio.sort_by(|x, y| x.total_cmp(y));
                let s = ratio.get(ratio.len() * 99 / 100).copied().unwrap_or(1.0);
                let posed = Mesh { pos: p, ..m.clone() };
                let crushed = (0..m.nt()).filter(|t| rest_area[*t] > 1e-12 && len(posed.face_normal(*t)) < 0.1 * rest_area[*t]).count();
                let dv = if rest_vol.abs() > 1e-12 { ((posed.volume() - rest_vol) / rest_vol).abs() as f32 } else { 0.0 };
                out.poses += 1;
                out.volume_change = out.volume_change.max(dv);
                out.crushed = out.crushed.max(crushed);
                if s > out.stretch {
                    out.stretch = s;
                    out.worst = format!("turn {} about {name} by {}°", rig.bones[b].name, angle * sign);
                }
            }
        }
    }
    out
}
