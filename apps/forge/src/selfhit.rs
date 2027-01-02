use crate::bool_isect::{Points, Soup, axis, bbox, cut_pair, to2};
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;

pub fn selfhits(m: &Mesh, limit: usize, show: usize) -> Option<(usize, Vec<V3>)> {
    if m.nt() > limit {
        return None;
    }
    let (lo, hi) = m.bounds();
    let mut pts = Points::new((dist(lo, hi) as f64 * 1e-7).max(1e-12));
    let s = Soup::new(&mut pts, &m.pos, (0..m.nt()).map(|t| m.tri(t)));
    let tree = crate::bool_isect::tree(&pts, &s.tri);
    let (mut count, mut at, mut hits) = (0usize, Vec::new(), Vec::new());
    for i in 0..s.tri.len() {
        let (blo, bhi) = bbox(&pts, s.tri[i]);
        tree.query(blo, bhi, &mut hits);
        hits.sort_unstable();
        for &j in &hits {
            let j = j as usize;
            if j <= i || s.tri[i].iter().any(|x| s.tri[j].contains(x)) {
                continue;
            }
            let hit = match cut_pair(&mut pts, &s, i, &s, j) {
                None => false,
                Some(Ok(_)) => true,
                Some(Err(())) => overlap(&pts, &s, i, j) || overlap(&pts, &s, j, i),
            };
            if hit {
                count += 1;
                if at.len() < show {
                    let c = s.tri[i].map(|k| pts.p[k as usize]);
                    at.push([0, 1, 2].map(|k| ((c[0][k] + c[1][k] + c[2][k]) / 3.0) as f32));
                }
            }
        }
    }
    Some((count, at))
}

fn overlap(pts: &Points, s: &Soup, a: usize, b: usize) -> bool {
    let n = s.n[a];
    let ax = axis(n);
    let p = s.tri[a].map(|k| to2(pts.p[k as usize], ax, n[ax] < 0.0));
    let cb = s.tri[b].map(|k| pts.p[k as usize]);
    let q = to2([0, 1, 2].map(|k| (cb[0][k] + cb[1][k] + cb[2][k]) / 3.0), ax, n[ax] < 0.0);
    let c = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
    c(p[0], p[1], q) > 0.0 && c(p[1], p[2], q) > 0.0 && c(p[2], p[0], q) > 0.0
}
