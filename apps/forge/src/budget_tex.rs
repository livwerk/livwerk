use crate::glb_pic::Pic;
use crate::stage::{Mat, Stage, Tex};
use engine_core_mesh::v::*;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const LEAST: u32 = 64;

fn slots(m: &Mat) -> [(&Option<String>, f64); 5] {
    [(&m.base_tex, 1.0), (&m.normal_tex, 1.0), (&m.data_tex, 1.5), (&m.emit_tex, 1.0), (&m.ao_tex, 2.0)]
}

pub fn used(st: &Stage, ids: &[String]) -> BTreeMap<String, Vec<(String, f64)>> {
    let mut out: BTreeMap<String, Vec<(String, f64)>> = BTreeMap::new();
    let mats: BTreeSet<(String, String)> = ids.iter().flat_map(|i| { let m = &st.objs[i].mesh; m.tri_mat.iter().copied().collect::<BTreeSet<_>>().into_iter().map(|k| (m.mats[k as usize].clone(), i.clone())).collect::<Vec<_>>() }).collect();
    for (m, id) in mats {
        for (t, k) in slots(&st.mat(&m)) {
            if let Some(t) = t.as_ref().filter(|t| st.texs.contains_key(t.as_str())) {
                out.entry(t.clone()).or_default().push((id.clone(), k));
            }
        }
    }
    out
}

pub fn pixels(t: &Tex) -> f64 {
    t.w as f64 * t.h as f64
}

pub fn memory(t: &Tex, pic: Pic) -> f64 {
    let each = if matches!(pic, Pic::Ktx2) && t.w % 4 == 0 && t.h % 4 == 0 { 1.0 } else { 4.0 };
    pixels(t) * each * 4.0 / 3.0
}

fn dense(st: &Stage, id: &str) -> f64 {
    let o = &st.objs[id];
    let m = &o.mesh;
    let (mut uv, mut world) = (0f64, 0f64);
    for t in 0..m.nt() {
        let q = m.tri(t).map(|v| m.uv[v]);
        uv += (((q[1][0] - q[0][0]) * (q[2][1] - q[0][1]) - (q[2][0] - q[0][0]) * (q[1][1] - q[0][1])) as f64).abs();
        world += len(m.face_normal(t)) as f64;
    }
    uv / (world * o.places().iter().map(|x| (len(x.x) as f64).powi(2)).fold(1e-12, f64::max)).max(1e-12)
}

pub fn shrink(st: &mut Stage, ids: &[String], most: f64) -> usize {
    let used = used(st, ids);
    let mut memo: BTreeMap<String, f64> = BTreeMap::new();
    let mut l: Vec<(String, f64, [u32; 2])> = used.into_iter().map(|(t, by)| {
        let k = by.iter().map(|(id, k)| *memo.entry(id.clone()).or_insert_with(|| dense(st, id)) / (k * k)).fold(0f64, f64::max);
        let x = &st.texs[&t];
        (t, k, [x.w, x.h])
    }).collect();
    let was: Vec<[u32; 2]> = l.iter().map(|x| x.2).collect();
    let px = |s: &[u32; 2]| s[0] as f64 * s[1] as f64;
    let mut sum: f64 = l.iter().map(|x| px(&x.2)).sum();
    while sum > most {
        let Some(x) = l.iter_mut().filter(|x| x.2[0].min(x.2[1]) > LEAST).max_by(|a, b| (a.1 * px(&a.2) * (px(&a.2) / 65536.0).max(1.0)).total_cmp(&(b.1 * px(&b.2) * (px(&b.2) / 65536.0).max(1.0)))) else { break };
        sum -= px(&x.2);
        x.2 = x.2.map(|n| n / 2);
        sum += px(&x.2);
    }
    let todo: Vec<(String, u32)> = l.iter().zip(&was).filter(|(x, w)| x.2 != **w).map(|(x, _)| (x.0.clone(), x.2[0].max(x.2[1]))).collect();
    let small = crate::par::rows(todo.len() as u32, &|i| { let (n, side) = &todo[i as usize]; Arc::new(crate::imgfile::shrink((*st.texs[n]).clone(), *side)) });
    let n = todo.len();
    todo.into_iter().zip(small).for_each(|((n, _), t)| drop(st.texs.insert(n, t)));
    n
}
