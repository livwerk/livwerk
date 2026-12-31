use crate::par::rows;
use crate::reel_cast::{Tri, flat};
use engine_core_base::fm;
use engine_core_mesh::noise::Rng;
use engine_core_mesh::v::*;

pub const FALL: f32 = 9.81;

#[derive(Clone, Copy)]
pub struct Drop {
    pub from: f32,
    pub to: f32,
    pub p: V3,
    pub v: V3,
    pub r: f32,
    pub thread: f32,
}

impl Drop {
    pub fn at(&self, t: f32) -> (V3, V3) {
        let s = t - self.from;
        let v = [self.v[0], self.v[1] - FALL * s, self.v[2]];
        ([self.p[0] + self.v[0] * s, self.p[1] + self.v[1] * s - 0.5 * FALL * s * s, self.p[2] + self.v[2] * s], v)
    }

    pub fn throw(from: f32, p: V3, v: V3, r: f32, thread: f32, floor: f32) -> Drop {
        let high = (p[1] - floor).max(0.0);
        Drop { from, to: from + ((v[1] + fm::sqrtf((v[1] * v[1] + 2.0 * FALL * high).max(0.0))) / FALL).clamp(0.02, 4.0), p, v, r, thread }
    }
}

pub struct Spray {
    pub drops: Vec<Drop>,
    pub slots: [usize; 2],
    ball: [Vec<[V3; 3]>; 2],
    seed: Vec<f32>,
}

fn ball(fine: bool) -> Vec<[V3; 3]> {
    let g = 0.5 * (1.0 + 5f32.sqrt());
    let p: Vec<V3> = [[-1.0, g, 0.0], [1.0, g, 0.0], [-1.0, -g, 0.0], [1.0, -g, 0.0], [0.0, -1.0, g], [0.0, 1.0, g], [0.0, -1.0, -g], [0.0, 1.0, -g], [g, 0.0, -1.0], [g, 0.0, 1.0], [-g, 0.0, -1.0], [-g, 0.0, 1.0]].map(norm).to_vec();
    let f = [[0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11], [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8], [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9], [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1]];
    let l: Vec<[V3; 3]> = f.iter().map(|t| t.map(|i| p[i])).collect();
    if !fine {
        return l;
    }
    l.into_iter().flat_map(|[a, b, c]| {
        let (d, e, f) = (norm(add(a, b)), norm(add(b, c)), norm(add(c, a)));
        [[a, d, f], [d, b, e], [f, e, c], [d, e, f]]
    }).collect()
}

impl Spray {
    pub fn new(drops: Vec<Drop>, slots: [usize; 2]) -> Spray {
        let mut r = Rng::new(77);
        Spray { drops, slots, ball: [ball(true), ball(false)], seed: (0..slots[0] + slots[1]).map(|_| r.f32()).collect() }
    }

    pub fn tris(&self) -> usize {
        self.slots[0] * self.ball[0].len() + self.slots[1] * self.ball[1].len()
    }

    pub fn place(&self, t: f32, open: f32, first: u32, sink: V3) -> Vec<Tri> {
        let mut now: Vec<&Drop> = self.drops.iter().filter(|d| d.from <= t && t < d.to).collect();
        now.sort_by(|a, b| b.r.total_cmp(&a.r));
        let all = self.slots[0] + self.slots[1];
        let l = rows(all.div_ceil(64) as u32, &|b| {
            let mut out = Vec::new();
            for i in b as usize * 64..((b as usize + 1) * 64).min(all) {
                let (kind, at) = if i < self.slots[0] { (0, i * self.ball[0].len()) } else { (1, self.slots[0] * self.ball[0].len() + (i - self.slots[0]) * self.ball[1].len()) };
                let ball = &self.ball[kind];
                let Some(d) = now.get(i) else {
                    out.extend((0..ball.len()).map(|k| flat(first + (at + k) as u32, [sink; 3], [Y; 3])));
                    continue;
                };
                let (p, v) = d.at(t);
                let age = t - d.from;
                let speed = len(v);
                let along = norm_or(v, Y);
                let wobble = 1.0 + 0.22 * fm::sinf(age * 55.0 + self.seed[i] * 40.0) * (-age * 3.0).exp();
                let grown = (age * 40.0).min(1.0) * ((d.to - t) * 60.0).clamp(0.2, 1.0);
                let r = d.r * grown;
                let own = wobble * (1.0 + d.thread * speed * (-age * 5.0).exp() + (speed * 0.05).min(0.25));
                let long = own + speed * open * 0.5 / r.max(1e-5);
                let thin = 1.0 / fm::sqrtf(own).min(3.0) * fm::sqrtf(own / long);
                let p = madd(p, v, open * 0.5);
                let put = |q: V3| { let a = dot(q, along); add(mul(along, a * long * r), mul(sub(q, mul(along, a)), thin * r)) };
                let turn = |q: V3| { let a = dot(q, along); norm(add(mul(along, a / long), mul(sub(q, mul(along, a)), 1.0 / thin))) };
                out.extend(ball.iter().enumerate().map(|(k, t)| flat(first + (at + k) as u32, t.map(|q| add(p, put(q))), t.map(turn))));
            }
            out
        });
        l.into_iter().flatten().collect()
    }
}
