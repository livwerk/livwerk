use super::kinds;
use super::lumps::{Lump, Shape};
use super::stick::soup;
use crate::ray::Bvh;
use crate::stage::Stage;
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use std::collections::HashSet;

const RAYS: u32 = 1_000_000;
const SWAY: f32 = 0.1;
const ROW: u32 = 4000;

pub fn look(st: &Stage, ids: &[String], list: &mut [Lump], eyes: &[V3]) {
    if eyes.is_empty() {
        return;
    }
    let (mut all, mut owner) = (Vec::new(), Vec::new());
    for (i, l) in list.iter().enumerate().filter(|x| !matches!(x.1.shape, Shape::Raw)) {
        for x in &l.at {
            all.extend(soup(&l.hi).into_iter().map(|t| t.map(|p| x.point(p))));
            owner.resize(all.len(), i as u32);
        }
    }
    let taken: HashSet<&String> = ids.iter().collect();
    for o in st.objs.iter().filter(|o| !taken.contains(o.0)).map(|o| o.1).filter(|o| !kinds::glows(st, &o.mesh)) {
        for x in o.places() {
            all.extend(soup(&o.mesh).into_iter().map(|t| t.map(|p| x.point(p))));
        }
        owner.resize(all.len(), u32::MAX);
    }
    let world = Bvh::build(&all);
    let cell = 0.006;
    let sway = [[0.0; 3], X, mul(X, -1.0), Y, mul(Y, -1.0), Z, mul(Z, -1.0)].map(|d| mul(d, SWAY));
    let mut had: HashSet<(u32, [i32; 3], bool)> = HashSet::new();
    for eye in eyes.iter().flat_map(|e| sway.map(|d| add(*e, d))) {
        let eye = &eye;
        let hits = crate::par::rows(RAYS / ROW, &|r| {
            (r * ROW..(r + 1) * ROW).filter_map(|i| {
                let y = 1.0 - (i as f32 + 0.5) * 2.0 / RAYS as f32;
                let (a, w) = ((i as f64 * 2.399_963_229_728_653).rem_euclid(std::f64::consts::TAU) as f32, (1.0 - y * y).max(0.0).sqrt());
                let d = [a.cos() * w, y, a.sin() * w];
                let h = world.closest(*eye, d, 0.02, 1e3, &mut |_, _, _, _| true)?;
                (owner[h.tri as usize] != u32::MAX).then(|| { let t = all[h.tri as usize]; (owner[h.tri as usize], madd(*eye, d, h.t), norm(cross(sub(t[1], t[0]), sub(t[2], t[0])))) })
            }).collect::<Vec<_>>()
        }).concat();
        for (k, p, n) in hits {
            if had.insert((k, p.map(|x| (x / cell).floor() as i32), n[0] + n[1] * 1.1 + n[2] * 1.2 > 0.0)) {
                list[k as usize].glimpse.push((p, n));
            }
        }
    }
}

pub fn mark(m: &Mesh, places: &[Xf], seen: &[(V3, V3)], near: f32) -> HashSet<usize> {
    if seen.is_empty() || m.nt() == 0 {
        return HashSet::new();
    }
    let tree = Bvh::build(&soup(m));
    let unit: Vec<V3> = (0..m.nt()).map(|t| norm(m.face_normal(t))).collect();
    let back: Vec<(Xf, f32)> = places.iter().filter_map(|x| Some((x.inverse()?, x.det().signum()))).collect();
    seen.iter().filter_map(|(p, n)| back.iter().filter_map(|(x, s)| {
        let (q, n) = (x.point(*p), mul(norm(x.dir(*n)), *s));
        let h = tree.closest(madd(q, n, near), mul(n, -1.0), 0.0, near * 2.0, &mut |t, _, _, _| dot(unit[t as usize], n) * s > 0.4)?;
        Some(((h.t - near).abs(), h.tri as usize))
    }).min_by(|a, b| a.0.total_cmp(&b.0))).map(|x| x.1).collect()
}
