use super::spin::Dots;
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, topo};

pub const MANY: usize = 60;

pub fn loss(m: &Mesh, step: usize) -> f32 {
    super::hull::thick(m).max(super::melt::size(m) * 1e-3) * ((1 << step) - 1) as f32
}

pub fn sparse(m: &Mesh, step: usize) -> Option<Mesh> {
    if step == 0 {
        return None;
    }
    let w = topo::weld(&m.pos, super::melt::size(m) * 1e-6);
    let (of, n) = topo::components(&m.idx, &w.class, w.n);
    if n < MANY {
        return None;
    }
    let mut parts: Vec<Vec<usize>> = vec![Vec::new(); n];
    (0..m.nt()).for_each(|t| parts[of[t] as usize].push(t));
    let all = m.area();
    if parts.iter().any(|p| p.iter().map(|t| len(m.face_normal(*t)) as f64 * 0.5).sum::<f64>() > all * 0.06) {
        return None;
    }
    let every = 1 << step;
    let mut out = Mesh { mats: m.mats.clone(), ..Mesh::default() };
    for p in parts.iter().step_by(every) {
        let mut on = vec![false; m.nt()];
        p.iter().for_each(|t| on[*t] = true);
        let mut one = m.clone();
        one.keep_tris(&on);
        let (mid, l, v) = Dots::of(&one).frames();
        let mut by = [0, 1, 2];
        by.sort_by(|a, b| l[*b].total_cmp(&l[*a]));
        let more = every as f32;
        let grow = if l[by[0]] > l[by[1]] * 16.0 { [1.0, more, more] } else { [more.sqrt(), more.sqrt(), 1.0] };
        for q in &mut one.pos {
            let d = sub(*q, mid);
            *q = (0..3).fold(mid, |s, k| madd(s, v[by[k]], dot(d, v[by[k]]) * grow[k]));
        }
        out.append(&one, Xf::ID);
    }
    Some(out)
}
