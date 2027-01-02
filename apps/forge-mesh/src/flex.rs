use engine_core_base::fm;
use engine_core_mesh::v::*;

pub struct Path {
    pub fps: f32,
    pub p: Vec<V3>,
    pub s: Vec<f32>,
    pub roll: Vec<f32>,
    pub side: Vec<V3>,
    pub aim: Vec<[f32; 2]>,
}

pub struct Flex {
    pub rest: Vec<V3>,
    pub mid: V3,
    pub ax: [V3; 3],
    pub half: f32,
    pub path: std::sync::Arc<Path>,
    pub wave: f32,
    pub beat: f32,
    pub coil: f32,
}

impl Path {
    pub fn new(fps: f32, p: Vec<V3>, roll: Vec<f32>, aim: Vec<[f32; 2]>, head: V3) -> Path {
        let mut s = vec![0f32];
        for w in p.windows(2) {
            s.push(s[s.len() - 1] + dist(w[0], w[1]));
        }
        let gap = (fps * 0.12).ceil() as usize;
        let mut way = norm_or([head[0], 0.0, head[2]], Z);
        let side = (0..p.len()).map(|i| {
            let d = sub(p[(i + gap).min(p.len() - 1)], p[i.saturating_sub(gap)]);
            let flat = [d[0], 0.0, d[2]];
            if len(flat) > 0.02 {
                way = norm(add(mul(way, 0.8), mul(norm(flat), 0.2)));
            }
            norm(cross(Y, way))
        }).collect();
        Path { fps, p, s, roll, side, aim }
    }

    fn time(&self, t: f32) -> (usize, usize, f32) {
        let q = (t * self.fps).clamp(0.0, (self.p.len() - 1) as f32);
        let i = (q as usize).min(self.p.len() - 1);
        (i, (i + 1).min(self.p.len() - 1), q - i as f32)
    }

    pub fn at(&self, t: f32) -> V3 {
        let (a, b, k) = self.time(t);
        lerp(self.p[a], self.p[b], k)
    }

    fn spot(&self, s: f32) -> (V3, V3) {
        let n = self.p.len();
        let dir = |i: usize| { let (a, b) = (i.saturating_sub(2), (i + 2).min(n - 1)); norm_or(sub(self.p[b], self.p[a]), cross(self.side[i], Y)) };
        if s <= 0.0 {
            return (madd(self.p[0], dir(0), s), self.side[0]);
        }
        if s >= self.s[n - 1] {
            return (madd(self.p[n - 1], dir(n - 1), s - self.s[n - 1]), self.side[n - 1]);
        }
        let j = self.s.partition_point(|x| *x <= s).clamp(1, n - 1);
        let k = (s - self.s[j - 1]) / (self.s[j] - self.s[j - 1]).max(1e-9);
        (lerp(self.p[j - 1], self.p[j], k), norm_or(lerp(self.side[j - 1], self.side[j], k), X))
    }
}

impl Flex {
    pub fn shape(&self, t: f32) -> Vec<V3> {
        let (a, b, k) = self.path.time(t);
        let now = self.path.s[a] + (self.path.s[b] - self.path.s[a]) * k;
        let bins = 48usize;
        let step = self.half * 2.2 / bins as f32;
        let wide = self.half * 0.16;
        let held = |i: usize| self.path.aim.get(i).copied().unwrap_or([0.0; 2]);
        let (from, to) = (held(a), held(b));
        let (stiff, tilt) = (from[0] + (to[0] - from[0]) * k, (from[1] + (to[1] - from[1]) * k).to_radians());
        let way = cross(norm_or(lerp(self.path.side[a], self.path.side[b], k), X), Y);
        let (core, line) = (lerp(self.path.p[a], self.path.p[b], k), add(mul(way, fm::cosf(tilt)), mul(Y, fm::sinf(tilt))));
        let ribs: Vec<(V3, V3, V3, V3)> = (0..=bins).map(|i| {
            let x = -self.half * 1.1 + step * i as f32;
            let (mut p, mut side, mut all) = ([0f32; 3], [0f32; 3], 0f32);
            for g in -3i32..=3 {
                let w = (-(g * g) as f32 / 4.5).exp();
                let (q, s) = self.path.spot(now + x + g as f32 * wide * 0.5);
                (p, side, all) = (madd(p, q, w), madd(side, s, w), all + w);
            }
            (lerp(mul(p, 1.0 / all), madd(core, line, x), stiff), norm_or(side, X), x)
        }).collect::<Vec<_>>().windows(3).map(|w| {
            let (_, side, x) = w[1];
            let tan = norm_or(sub(w[2].0, w[0].0), Z);
            let up = norm_or(cross(tan, side), Y);
            let lag = self.path.time(t + x / 3.2);
            let deg = self.path.roll[lag.0] + (self.path.roll[lag.1] - self.path.roll[lag.0]) * lag.2;
            let (up, side) = (rotate(up, tan, deg), rotate(side, tan, deg));
            let tail = ((self.half - x) / (2.0 * self.half)).clamp(0.0, 1.0);
            let beat = self.wave * (0.22 + 0.78 * tail * tail.sqrt()) * fm::sinf(std::f32::consts::TAU * (self.beat * t + x / self.coil));
            (madd(w[1].0, up, beat), tan, up, side)
        }).collect();
        let first = -self.half * 1.1 + step;
        self.rest.iter().map(|q| {
            let d = sub(*q, self.mid);
            let (x, y, z) = (dot(d, self.ax[0]), dot(d, self.ax[1]), dot(d, self.ax[2]));
            let f = ((x - first) / step).clamp(0.0, (ribs.len() - 2) as f32 + 0.999);
            let (i, k) = (f as usize, f - (f as usize) as f32);
            let (a, b) = (&ribs[i], &ribs[i + 1]);
            let l = |u: V3, v: V3| lerp(u, v, k);
            let over = x - (first + step * f);
            add(add(madd(l(a.0, b.0), l(a.1, b.1), over), mul(norm(l(a.2, b.2)), y)), mul(norm(l(a.3, b.3)), z))
        }).collect()
    }
}
