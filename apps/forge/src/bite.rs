use crate::solid::Put;
use crate::touch::runs;
use engine_core_mesh::v::*;

const N: usize = 10;

pub fn bite(a: &Put, b: &Put) -> Option<(f32, V3)> {
    if !a.s.closed || !b.s.closed {
        return None;
    }
    let (lo, hi) = ([0, 1, 2].map(|k| a.lo[k].max(b.lo[k])), [0, 1, 2].map(|k| a.hi[k].min(b.hi[k])));
    let mut best = (0f32, a.mid());
    if (0..3).any(|k| hi[k] <= lo[k]) {
        return Some(best);
    }
    for u in 0..3 {
        let (v, w, wide) = ((u + 1) % 3, (u + 2) % 3, hi[u] - lo[u]);
        for q in 0..N * N {
            let mut o = lo;
            o[v] += (hi[v] - lo[v]) * ((q % N) as f32 + 0.5 + 0.017 * ((q * 7 % 11) as f32 - 5.0)) / N as f32;
            o[w] += (hi[w] - lo[w]) * ((q / N) as f32 + 0.5 + 0.019 * ((q * 5 % 13) as f32 - 6.0)) / N as f32;
            let (x, y) = (runs(a, o, u, wide).0, runs(b, o, u, wide).0);
            for (s, e) in x.iter().flat_map(|x| y.iter().map(move |y| (x.s.max(y.s), x.e.min(y.e)))) {
                if e - s <= best.0 {
                    continue;
                }
                for t in [0.5, 0.2, 0.8] {
                    let mut p = o;
                    p[u] += s + (e - s) * t;
                    let thick = [a, b].iter().fold(e - s, |m, c| c.s.bvh().nearest(c.inv.point(p), m * 0.5 / c.k).map_or(m, |h| h.2.sqrt() * c.k * 2.0));
                    if thick > best.0 && a.within(p) && b.within(p) {
                        best = (thick, p);
                    }
                }
            }
        }
    }
    Some(best)
}

pub fn graze(a: &Put, b: &Put) -> f32 {
    let thin = |p: &Put| if p.s.closed { p.s.vol.abs() * 2.0 / p.s.area.max(1e-12) * p.k } else { 0.0 };
    (a.size().min(b.size()) * 0.002).clamp(0.0002, 0.001).min(thin(a).min(thin(b)) * 0.4).max(5e-5)
}
