use crate::skin::Sheet;
use engine_core_base::fm;
use engine_core_mesh::noise::perlin;
use engine_core_mesh::v::*;

const SIDES: usize = 20;
const CAP: usize = 4;

#[derive(Clone, Debug)]
pub struct Jet {
    pub path: Vec<[V3; 2]>,
    pub fps: f32,
    pub from: f32,
    pub to: f32,
    pub radius: f32,
    pub speed: f32,
    pub rough: f32,
    pub grow: f32,
    pub seed: f32,
}

struct Ring {
    at: V3,
    way: V3,
    r: f32,
    vel: V3,
    born: f32,
    age: f32,
}

impl Jet {
    fn spot(&self, t: f32) -> [V3; 2] {
        let q = (t * self.fps).clamp(0.0, (self.path.len() - 1) as f32);
        let i = (q as usize).min(self.path.len() - 1);
        let j = (i + 1).min(self.path.len() - 1);
        [lerp(self.path[i][0], self.path[j][0], q - i as f32), norm_or(lerp(self.path[i][1], self.path[j][1], q - i as f32), [0.0, -1.0, 0.0])]
    }

    pub fn flow(&self, t: f32) -> (V3, V3, V3, f32) {
        let ease = |u: f32| { let u = u.clamp(0.0, 1.0); u * (2.0 - u) };
        let open = ease((t - self.from) / 0.18).min(ease((self.to - t) / 0.3)).max(0.02);
        let (now, next) = (self.spot(t), self.spot(t + 1.0 / 120.0));
        let ride = mul(sub(next[0], now[0]), 120.0);
        (now[0], now[1], madd(ride, now[1], self.speed * (0.55 + 0.45 * open)), self.radius * fm::sqrtf(open))
    }

    fn ring(&self, born: f32, t: f32) -> Ring {
        let (p, way, v, r) = self.flow(born);
        let age = (t - born).max(0.0);
        let vel = [v[0], v[1] - 9.81 * age, v[2]];
        let at = [p[0] + v[0] * age, p[1] + v[1] * age - 4.905 * age * age, p[2] + v[2] * age];
        let (a, b) = (perp(way), cross(way, perp(way)));
        let drift = |k: f32| perlin([born * 5.0, self.seed + k, 0.3], 21) * 0.05 * age * age;
        let at = madd(madd(at, a, drift(1.0)), b, drift(4.0));
        let run = born * self.speed / (3.6 * self.radius.max(1e-4));
        let wave = 1.5 * perlin([run, self.seed * 3.1, 0.7], 22) + 0.6 * perlin([run * 2.3, self.seed, 1.9], 23);
        let swell = (0.016 + 0.05 * self.rough) * fm::expf((self.grow * age).min(6.0));
        let thin = fm::sqrtf((len(v) / len(vel).max(1e-3)).min(1.6));
        Ring { at, way: norm_or(vel, way), r: r * thin * (1.0 + (swell * wave).clamp(-1.0, 1.1)), vel, born, age }
    }

    pub fn tube(&self, t: f32, oldest: f32, out: &mut Sheet) {
        let newest = t.min(self.to);
        if newest - oldest < 2e-3 {
            return;
        }
        let gap = (self.radius * 0.22).clamp(0.0006, 0.004);
        let mut list: Vec<Ring> = Vec::new();
        let mut born = newest;
        while born > oldest && list.len() < 900 {
            let r = self.ring(born, t);
            born -= (gap / len(r.vel).max(0.05)).max((newest - oldest) / 890.0);
            list.push(r);
        }
        list.push(self.ring(oldest, t));
        let thick = |r: &Ring| r.r > self.radius * 0.07;
        let mut from = 0;
        while from < list.len() {
            if !thick(&list[from]) {
                from += 1;
                continue;
            }
            let to = (from..list.len()).find(|i| !thick(&list[*i])).unwrap_or(list.len());
            if to - from > 2 {
                self.piece(&list[from..to], out);
            }
            from = to;
        }
    }

    fn piece(&self, l: &[Ring], out: &mut Sheet) {
        let mut up = perp(l[0].way);
        let base = out.pos.len() as u32;
        let mut rows: Vec<(V3, V3, V3, f32, V3, f32, f32)> = Vec::new();
        let (first, last) = (&l[0], &l[l.len() - 1]);
        for k in 0..CAP {
            let a = std::f32::consts::FRAC_PI_2 * k as f32 / CAP as f32;
            rows.push((madd(first.at, first.way, -first.r * 0.9 * fm::cosf(a)), first.way, up, first.r * fm::sinf(a).max(0.02), first.vel, first.born, first.age));
        }
        for r in l {
            up = norm_or(sub(up, mul(r.way, dot(up, r.way))), perp(r.way));
            rows.push((r.at, r.way, up, r.r, r.vel, r.born, r.age));
        }
        for k in (0..CAP).rev() {
            let a = std::f32::consts::FRAC_PI_2 * k as f32 / CAP as f32;
            rows.push((madd(last.at, last.way, last.r * 1.15 * fm::cosf(a)), last.way, up, last.r * fm::sinf(a).max(0.02), last.vel, last.born, last.age));
        }
        for (at, way, up, r, vel, born, age) in &rows {
            let side = cross(*way, *up);
            let (oval, turn) = (0.10 * fm::expf(-age * 5.0) + 0.05, 7.0 * perlin([born * 4.0, self.seed + 9.0, 0.1], 24));
            for k in 0..SIDES {
                let a = std::f32::consts::TAU * k as f32 / SIDES as f32;
                let (c, s) = (fm::cosf(a), fm::sinf(a));
                let rip = perlin([c * 1.1 + 7.0, s * 1.1 + self.seed, born * self.speed / (self.radius * 2.2)], 25) * (0.05 + 0.25 * age).min(0.16);
                let r = r * (1.0 + oval * fm::cosf(2.0 * a + turn) + rip);
                out.pos.push(madd(madd(*at, *up, c * r), side, s * r));
                out.vel.push(*vel);
            }
        }
        let (n, m) = (rows.len(), SIDES);
        let id = |i: usize, k: usize| base + (i * m + k % m) as u32;
        for i in 0..n {
            for k in 0..m {
                let p = |i: usize, k: usize| out.pos[id(i, k) as usize];
                let long = sub(p((i + 1).min(n - 1), k), p(i.saturating_sub(1), k));
                let round = sub(p(i, k + 1), p(i, k + m - 1));
                let out_ = norm_or(sub(p(i, k), rows[i].0), rows[i].1);
                let mut q = norm_or(cross(round, long), out_);
                if i == 0 || i == n - 1 {
                    q = mul(rows[i].1, if i == 0 { -1.0 } else { 1.0 });
                }
                out.nrm.push(q);
            }
        }
        for i in 0..n - 1 {
            for k in 0..m {
                let (a, b, c, d) = (id(i, k), id(i, k + 1), id(i + 1, k), id(i + 1, k + 1));
                out.tris.push([a, b, c]);
                out.tris.push([c, b, d]);
            }
        }
        for (i, flip) in [(0, true), (n - 1, false)] {
            for k in 1..m - 1 {
                let t = [id(i, 0), id(i, k), id(i, k + 1)];
                out.tris.push(if flip { [t[0], t[2], t[1]] } else { t });
            }
        }
    }
}
