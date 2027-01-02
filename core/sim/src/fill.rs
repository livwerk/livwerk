use crate::wall::Wall;
use engine_core_base::fm;
use engine_core_mesh::v::*;

const RAYS: usize = 14;

fn held(wall: &Wall, p: V3, gap: f32, far: f32) -> bool {
    if wall.ray(p, [0.0, -1.0, 0.0], far).is_none() || wall.closest(p, gap).is_some() || wall.inside(p) {
        return false;
    }
    let hits = (0..RAYS).filter(|k| { let a = std::f32::consts::TAU * (*k as f32 + 0.37) / RAYS as f32; wall.ray(p, [fm::cosf(a), 0.0, fm::sinf(a)], far).is_some() }).count();
    hits * 7 >= RAYS * 6
}

fn lattice(wall: &Wall, d: f32, gap: f32) -> Vec<V3> {
    let (lo, hi) = wall.bounds();
    let n = [0, 1, 2].map(|a| ((hi[a] - lo[a]) / d).ceil().max(1.0) as u32);
    let far = dist(lo, hi);
    engine_core_trace::par::rows(n[1], if n[0] * n[2] > 200 { 8 } else { 1 }, &|y| {
        let mut row = Vec::new();
        for z in 0..n[2] {
            for x in 0..n[0] {
                let p = [lo[0] + (x as f32 + 0.5) * d, lo[1] + (y as f32 + 0.5) * d, lo[2] + (z as f32 + 0.5) * d];
                if held(wall, p, gap, far) {
                    row.push(p);
                }
            }
        }
        row
    }).concat()
}

pub fn room(wall: &Wall) -> f32 {
    let (lo, hi) = wall.bounds();
    let d = fm::powf(((hi[0] - lo[0]) * (hi[1] - lo[1]) * (hi[2] - lo[2])).max(1e-12) / 30_000.0, 1.0 / 3.0);
    lattice(wall, d, d * 0.02).len() as f32 * d * d * d
}

pub fn fill(wall: &Wall, share: f32, d: f32, clear: &dyn Fn(V3) -> bool) -> Vec<V3> {
    let all = lattice(wall, d, d * 0.46);
    let (Some(low), Some(high)) = (all.iter().map(|p| p[1]).reduce(f32::min), all.iter().map(|p| p[1]).reduce(f32::max)) else { return Vec::new() };
    let want = (all.len() as f32 * share.clamp(0.0, 1.0)).round() as usize;
    let mut level = low;
    while level < high && all.iter().filter(|p| p[1] <= level + d * 0.01).count() < want {
        level += d;
    }
    all.into_iter().filter(|p| p[1] <= level + d * 0.01 && clear(*p)).collect()
}
