use super::Low;
use crate::ray::Bvh;
use crate::stage::Stage;
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use std::sync::atomic::{AtomicBool, Ordering};

pub fn plains(st: &Stage, full: &Mesh, low: &Low, under: &[u16], off: f32) -> Vec<bool> {
    let m = &low.mesh;
    let bare: Vec<bool> = full.mats.iter().map(|n| { let x = st.mat(n); x.base_tex.is_none() && x.normal_tex.is_none() && x.data_tex.is_none() && x.ao_tex.is_none() }).collect();
    if !bare.iter().any(|b| *b) {
        return vec![false; m.nt()];
    }
    let tree = Bvh::build(&(0..m.nt()).map(|t| m.tri_pos(t)).collect::<Vec<_>>());
    let unit: Vec<V3> = (0..m.nt()).map(|t| norm(m.face_normal(t))).collect();
    let on: Vec<AtomicBool> = under.iter().map(|k| AtomicBool::new(bare[*k as usize])).collect();
    let same = rad(7.0).cos();
    crate::par::rows(full.nt() as u32, &|h| {
        let h = h as usize;
        let (p, face) = (full.tri_pos(h), norm(full.face_normal(h)));
        let mid = mul(add(add(p[0], p[1]), p[2]), 1.0 / 3.0);
        let Some((t, at, _)) = tree.nearest(mid, off * 3.0) else { return };
        let t = t as usize;
        if dot(face, unit[t]) < 0.2 || !on[t].load(Ordering::Relaxed) {
            return;
        }
        let (v, w) = (m.tri(t), crate::simplify_uv::weigh(at, m.tri_pos(t)));
        let n = norm_or((0..3).fold([0.0; 3], |s, k| madd(s, m.nrm[v[k]], w[k])), unit[t]);
        let own = norm_or(full.tri(h).iter().fold([0.0; 3], |s, i| add(s, full.nrm[*i])), face);
        if dot(n, own) < same || dot(sub(mid, at), unit[t]).abs() > off * 0.35 || full.tri_mat[h] != under[t] {
            on[t].store(false, Ordering::Relaxed);
        }
    });
    on.into_iter().map(|b| b.into_inner()).collect()
}
