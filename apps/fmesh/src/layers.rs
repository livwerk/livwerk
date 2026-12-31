use crate::quant::Src;
use engine_assets::crew;
use glam::{Vec2, Vec3};
use std::collections::HashMap;

const COPIES: usize = 4;
const LEAST: f32 = 2e-5;
const FLAT: f32 = 0.9995;
const SAME: f32 = 2e-5;
const SLICE: usize = 4096;

pub struct Scene<'a> {
    pub list: &'a [Src],
    pub places: &'a [Vec<[u32; 12]>],
    pub double: &'a [bool],
}

type Corner = [f64; 3];

struct Tile {
    mesh: u32,
    place: u32,
    tri: u32,
    level: i32,
    n: Vec3,
    lo: Vec3,
    hi: Vec3,
}

fn cell(level: i32, at: [i64; 3]) -> u64 {
    at.iter().fold(level as i64 as u64 ^ 0x9e37_79b9_7f4a_7c15, |h, x| (h ^ *x as u64).wrapping_mul(0xc2b2_ae3d_27d4_eb4f).rotate_left(31))
}

fn from(o: Corner, t: [Corner; 3]) -> [Vec3; 3] {
    t.map(|p| Vec3::from_array(std::array::from_fn(|k| (p[k] - o[k]) as f32)))
}

fn cells(t: &Tile, level: i32, pad: f32) -> impl Iterator<Item = u64> {
    let s = 2f32.powi(level);
    let (lo, hi) = (((t.lo - pad) / s).floor(), ((t.hi + pad) / s).floor());
    let span = |k: usize| lo[k] as i64..=hi[k] as i64;
    let (y, z) = (span(1), span(2));
    span(0).flat_map(move |x| {
        let z = z.clone();
        y.clone().flat_map(move |y| z.clone().map(move |z| cell(level, [x, y, z])))
    })
}

fn clip(mut poly: Vec<Vec2>, by: [Vec2; 3]) -> Vec<Vec2> {
    let turn = (by[1] - by[0]).perp_dot(by[2] - by[0]).signum();
    for k in 0..3 {
        let (a, b) = (by[k], by[(k + 1) % 3]);
        let side = |p: Vec2| (b - a).perp_dot(p - a) * turn;
        let mut out = Vec::with_capacity(poly.len() + 1);
        for i in 0..poly.len() {
            let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
            let (x, y) = (side(p), side(q));
            if x >= 0.0 {
                out.push(p);
            }
            if x * y < 0.0 {
                out.push(p + (q - p) * (x / (x - y)));
            }
        }
        poly = out;
    }
    poly
}

fn area(p: &[Vec2]) -> f32 {
    (2..p.len()).map(|i| (p[i - 1] - p[0]).perp_dot(p[i] - p[0])).sum::<f32>().abs() * 0.5
}

fn height(at: Vec2, q: [Vec2; 3], h: [f32; 3]) -> f32 {
    let all = (q[1] - q[0]).perp_dot(q[2] - q[0]);
    if all.abs() < 1e-18 {
        return h[0];
    }
    let (b, c) = ((at - q[0]).perp_dot(q[2] - q[0]) / all, (q[1] - q[0]).perp_dot(at - q[0]) / all);
    h[0] + b * (h[1] - h[0]) + c * (h[2] - h[0])
}

impl Scene<'_> {
    fn corners(&self, mesh: usize, place: usize, tri: usize, step: Option<f32>) -> [Corner; 3] {
        let (s, xf) = (&self.list[mesh], self.places[mesh][place].map(|x| f32::from_bits(x) as f64));
        s.levels[0][tri].map(|i| {
            let p = s.pos[i as usize].map(|x| step.map_or(x, |s| (x / s).round() * s) as f64);
            std::array::from_fn(|r| xf[r * 4] * p[0] + xf[r * 4 + 1] * p[1] + xf[r * 4 + 2] * p[2] + xf[r * 4 + 3])
        })
    }

    fn tiles(&self, mesh: usize, pad: f32) -> Vec<Tile> {
        let mut out = Vec::new();
        for place in 0..self.places[mesh].len().min(COPIES) {
            for tri in 0..self.list[mesh].levels[0].len() {
                let at = self.corners(mesh, place, tri, None);
                let [a, b, c] = from(at[0], at);
                let n = (b - a).cross(c - a);
                if n.length() * 0.5 < LEAST {
                    continue;
                }
                let o = Vec3::from_array(at[0].map(|x| x as f32));
                let (lo, hi) = (o + a.min(b).min(c), o + a.max(b).max(c));
                let level = ((hi - lo).max_element() + 2.0 * pad).log2().ceil() as i32;
                out.push(Tile { mesh: mesh as u32, place: place as u32, tri: tri as u32, level, n: n.normalize(), lo, hi });
            }
        }
        out
    }

    fn reach(&self, mesh: usize, step: &[Option<f32>]) -> f32 {
        step[mesh].map_or(0.0, |s| s * self.list[mesh].scale * 0.87)
    }

    fn clash(&self, a: &Tile, b: &Tile, step: &[Option<f32>]) -> bool {
        let (i, j) = (a.mesh as usize, b.mesh as usize);
        let far = self.reach(i, step) + self.reach(j, step);
        let facing = a.n.dot(b.n);
        if i == j || far == 0.0 || facing.abs() < FLAT || facing < 0.0 && !self.double[i] && !self.double[j] {
            return false;
        }
        let (n, now) = (a.n, [a, b].map(|t| self.corners(t.mesh as usize, t.place as usize, t.tri as usize, None)));
        let (o, (u, v)) = (now[0][0], n.any_orthonormal_pair());
        let now = now.map(|t| from(o, t));
        let flat = |t: [Vec3; 3]| t.map(|p| Vec2::new(p.dot(u), p.dot(v)));
        let up = |t: [Vec3; 3]| t.map(|p| p.dot(n));
        if up(now[1]).iter().map(|h| h.abs()).fold(f32::MAX, f32::min) > far + 0.05 {
            return false;
        }
        let two = now.map(flat);
        let shared = clip(two[1].to_vec(), two[0]);
        if area(&shared) < (0.01 * area(&two[0]).min(area(&two[1]))).max(1e-6) {
            return false;
        }
        let at = shared.iter().copied().sum::<Vec2>() / shared.len() as f32;
        let was = height(at, two[1], up(now[1])) - height(at, two[0], up(now[0]));
        if was.abs() > far + 3e-4 {
            return false;
        }
        let new = [a, b].map(|t| from(o, self.corners(t.mesh as usize, t.place as usize, t.tri as usize, step[t.mesh as usize])));
        let is = height(at, flat(new[1]), up(new[1])) - height(at, flat(new[0]), up(new[0]));
        if was.abs() <= SAME { is.abs() > SAME } else { is * was <= 0.0 || is.abs() < 0.5 * was.abs() }
    }

    pub fn bad(&self, step: &[Option<f32>]) -> Vec<bool> {
        let pad = (0..self.list.len()).map(|i| self.reach(i, step)).fold(0.0, f32::max) + 3e-4;
        let all: Vec<Tile> = crew::ordered(self.list.len(), |i| self.tiles(i, pad)).into_iter().flatten().collect();
        let mut rows: Vec<(u64, u32)> = all.iter().enumerate().flat_map(|(k, t)| cells(t, t.level, pad).map(move |c| (c, k as u32))).collect();
        rows.sort_unstable();
        let mut at: HashMap<u64, (u32, u32)> = HashMap::new();
        rows.iter().enumerate().for_each(|(k, r)| at.entry(r.0).or_insert((k as u32, 0)).1 += 1);
        let mut levels: Vec<i32> = all.iter().map(|t| t.level).collect();
        levels.sort_unstable();
        levels.dedup();
        let found = crew::ordered(all.len().div_ceil(SLICE), |part| {
            let mut out = Vec::new();
            for k in part * SLICE..((part + 1) * SLICE).min(all.len()) {
                let t = &all[k];
                for level in levels.iter().copied().filter(|l| *l >= t.level) {
                    for c in cells(t, level, pad) {
                        let Some((from, n)) = at.get(&c) else { continue };
                        for r in &rows[*from as usize..(*from + *n) as usize] {
                            let o = &all[r.1 as usize];
                            if (o.level > t.level || r.1 as usize > k) && o.level == level && self.clash(t, o, step) {
                                out.extend([t.mesh, o.mesh]);
                            }
                        }
                    }
                }
            }
            out.sort_unstable();
            out.dedup();
            out
        });
        let mut bad = vec![false; self.list.len()];
        found.into_iter().flatten().for_each(|i| bad[i as usize] = true);
        bad
    }
}
