use crate::gap::gap;
use crate::solid::{Put, Solid};
use engine_core_mesh::v::*;
use std::sync::Arc;

pub struct Thing {
    pub puts: Vec<Put>,
    pub lo: V3,
    pub hi: V3,
}

pub struct Near {
    pub d: f32,
    pub who: usize,
    pub on: V3,
    pub at: V3,
}

pub struct Room {
    pub things: Vec<Thing>,
    pub lo: V3,
    pub hi: V3,
    pub faces: [Vec<(f32, f32, f32)>; 3],
}

pub fn tangent(a: V3, b: V3, bend: f32) -> f32 {
    let c = dot(a, b).clamp(-1.0, 1.0);
    bend * ((1.0 - c) / (1.0 + c).max(1e-6)).sqrt()
}

pub fn arc(at: V3, a: V3, b: V3, bend: f32, n: usize) -> Vec<V3> {
    let (t, side) = (tangent(a, b, bend), sub(b, mul(a, dot(a, b))));
    if t < 1e-6 || len(side) < 1e-5 {
        return vec![at];
    }
    let (from, side) = (madd(at, a, -t), norm_or(side, a));
    let turn = engine_core_base::fm::acosf(dot(a, b).clamp(-1.0, 1.0));
    (0..=n).map(|i| {
        let w = turn * i as f32 / n as f32;
        madd(madd(from, a, bend * engine_core_base::fm::sinf(w)), side, bend * (1.0 - engine_core_base::fm::cosf(w)))
    }).collect()
}

fn stick(a: V3, b: V3) -> Put {
    let d = sub(b, a);
    let side = norm_or(cross(d, if d[1].abs() > d[0].abs().max(d[2].abs()) { X } else { Y }), Z);
    Put::new(&Arc::new(Solid::new(1, vec![[a, b, madd(b, side, 2e-6)]], vec![0], false)), Xf::ID)
}

impl Room {
    pub fn new(list: Vec<Vec<Put>>) -> Room {
        let span = |l: &[Put]| l.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(a, b), p| (vmin(a, p.lo), vmax(b, p.hi)));
        let things: Vec<Thing> = list.into_iter().map(|puts| { let (lo, hi) = span(&puts); Thing { puts, lo, hi } }).collect();
        let (lo, hi) = things.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(a, b), t| (vmin(a, t.lo), vmax(b, t.hi)));
        let mut faces: [Vec<(f32, f32, f32)>; 3] = Default::default();
        for p in things.iter().flat_map(|t| &t.puts) {
            let mut own: std::collections::BTreeMap<(usize, bool, i32), (f32, f32)> = Default::default();
            for t in &p.s.tris {
                let [a, b, c] = t.map(|q| p.x.point(q));
                let n = cross(sub(b, a), sub(c, a));
                let area = len(n) * 0.5;
                if let Some(k) = (0..3).find(|k| n[*k].abs() > area * 1.999) {
                    let e = own.entry((k, n[k] > 0.0, (a[k] * 2000.0).round() as i32)).or_insert((a[k], 0.0));
                    e.1 += area;
                }
            }
            for ((k, up, _), (at, area)) in own {
                faces[k].push((at, if up { 1.0 } else { -1.0 }, area));
            }
        }
        faces.iter_mut().for_each(|l| { l.sort_by(|a, b| b.2.total_cmp(&a.2)); l.truncate(400) });
        Room { things, lo, hi, faces }
    }

    pub fn near(&self, a: V3, b: V3, most: f32, skip: Option<usize>, any: bool) -> Option<Near> {
        let mut best: Option<Near> = None;
        let mut line = None;
        let (lo, hi) = (vmin(a, b), vmax(a, b));
        for (i, t) in self.things.iter().enumerate().filter(|(i, _)| Some(*i) != skip) {
            let most = best.as_ref().map_or(most, |b| b.d);
            if (0..3).any(|k| t.lo[k] > hi[k] + most || t.hi[k] < lo[k] - most) {
                continue;
            }
            let line = line.get_or_insert_with(|| stick(a, b));
            for p in &t.puts {
                let most = best.as_ref().map_or(most, |b| b.d);
                if p.apart(line, most) {
                    continue;
                }
                if let Some(g) = gap(p, line, most).filter(|g| g.d < most) {
                    best = Some(Near { d: g.d, who: i, on: g.a, at: g.b });
                    if any {
                        return best;
                    }
                }
            }
        }
        best
    }

    pub fn free(&self, a: V3, b: V3, need: f32) -> bool {
        self.near(a, b, need, None, true).is_none()
    }

    pub fn inside(&self, p: V3, skip: Option<usize>) -> Option<usize> {
        self.things.iter().enumerate().find(|(i, t)| Some(*i) != skip && t.puts.iter().any(|q| q.within(p))).map(|x| x.0)
    }

    pub fn across(&self, at: V3, from: V3, far: f32) -> Option<(f32, usize)> {
        let d = norm_or(sub(at, from), Y);
        self.things.iter().enumerate().flat_map(|(i, t)| t.puts.iter().filter_map(move |p| p.hit(at, d, 1e-5, far).map(|h| (h.0, i)))).min_by(|a, b| a.0.total_cmp(&b.0))
    }

    pub fn turns(&self, at: V3, a: V3, b: V3, bend: f32, need: f32) -> bool {
        arc(at, a, b, bend, 5).windows(2).all(|w| self.free(w[0], w[1], need))
    }
}
