use crate::liquid::Liquid;
use engine_core_base::fm;
use engine_core_mesh::noise::Rng;
use engine_core_mesh::v::*;

pub struct Spout {
    pub path: Vec<[V3; 2]>,
    pub fps: f32,
    pub from: f32,
    pub to: f32,
    pub radius: f32,
    pub speed: f32,
    pub rough: f32,
    pub rng: Rng,
    pub owed: f32,
    pub own: u32,
    pub laid: u32,
}

impl Spout {
    fn spot(&self, t: f32) -> [V3; 2] {
        let q = (t * self.fps).clamp(0.0, (self.path.len() - 1) as f32);
        let i = (q as usize).min(self.path.len() - 1);
        let j = (i + 1).min(self.path.len() - 1);
        [lerp(self.path[i][0], self.path[j][0], q - i as f32), norm_or(lerp(self.path[i][1], self.path[j][1], q - i as f32), [0.0, -1.0, 0.0])]
    }

    pub fn run(&mut self, l: &mut Liquid, t: f32, dt: f32) {
        if t < self.from || t >= self.to {
            return;
        }
        let d = l.of.grain;
        let ease = |u: f32| { let u = u.clamp(0.0, 1.0); u * (2.0 - u) };
        let open = ease((t - self.from) / 0.18).min(ease((self.to - t) / 0.3)).max(0.02);
        let (r, [p, way], before) = (self.radius * fm::sqrtf(open), self.spot(t + dt), self.spot(t));
        let ride = mul(sub(p, before[0]), 1.0 / dt);
        let speed = self.speed * (0.55 + 0.45 * open);
        self.owed += speed * dt;
        while self.owed >= d {
            self.owed -= d;
            let (a, b) = (perp(way), cross(way, perp(way)));
            let (turn, off) = (self.rng.f32() * std::f32::consts::TAU, [self.rng.f32() - 0.5, self.rng.f32() - 0.5]);
            let (c, s) = (fm::cosf(turn), fm::sinf(turn));
            let n = (r / d).ceil() as i32 + 1;
            let mut all = Vec::new();
            for i in -n..=n {
                for j in -n..=n {
                    let q = [(i as f32 + 0.5 * (j.rem_euclid(2)) as f32 + off[0]) * d, (j as f32 * 0.866 + off[1]) * d];
                    if q[0] * q[0] + q[1] * q[1] > r * r && (r > d * 0.5 || i != 0 || j != 0) {
                        continue;
                    }
                    let (u, w) = (q[0] * c - q[1] * s, q[0] * s + q[1] * c);
                    let noise = self.rng.dir();
                    let at = add(madd(madd(p, a, u), b, w), madd(mul(way, self.owed), noise, d * 0.06));
                    all.push((at, add(ride, madd(mul(way, speed), noise, speed * self.rough * 0.06))));
                }
            }
            let tag = self.own << 20 | self.laid & 0xf_ffff;
            self.laid += 1;
            l.add(all.into_iter(), tag);
        }
    }
}

pub struct Crown {
    pub at: f32,
    pub p: V3,
    pub n: V3,
    pub many: usize,
    pub speed: f32,
    pub spread: f32,
    pub rng: Rng,
    pub sent: usize,
    fingers: Vec<[f32; 3]>,
}

const LAST: f32 = 0.09;

impl Crown {
    pub fn new(at: f32, p: V3, n: V3, volume: f32, speed: f32, spread: f32, grain: f32, seed: u64) -> Crown {
        let mut rng = Rng::new(seed);
        let count = 11;
        let fingers = (0..count).map(|i| [(i as f32 + 0.7 * (rng.f32() - 0.5)) / count as f32, 0.75 + 0.5 * rng.f32(), 0.8 + 0.4 * rng.f32()]).collect();
        Crown { at, p, n, many: (volume / (grain * grain * grain)).round().max(1.0) as usize, speed, spread, rng, sent: 0, fingers }
    }

    pub fn run(&mut self, l: &mut Liquid, t: f32, dt: f32) {
        if t + dt <= self.at || self.sent >= self.many {
            return;
        }
        let u = ((t + dt - self.at) / LAST).clamp(0.0, 1.0);
        let due = (self.many as f32 * (1.0 - (1.0 - u) * (1.0 - u))) as usize;
        let d = l.of.grain;
        let (a, b) = (perp(self.n), cross(self.n, perp(self.n)));
        let ring = fm::powf(self.many as f32, 1.0 / 3.0) * d * 0.8;
        let mut all = Vec::new();
        while self.sent < due.min(self.many) {
            let w = self.sent as f32 / self.many as f32;
            self.sent += 1;
            let f = self.fingers[((self.rng.f32() * self.fingers.len() as f32) as usize).min(self.fingers.len() - 1)];
            let pinch = 0.25 + 0.75 * w;
            let turn = (f[0] + (self.rng.f32() - 0.5) / self.fingers.len() as f32 * 1.1 * pinch) * std::f32::consts::TAU;
            let out = add(mul(a, fm::cosf(turn)), mul(b, fm::sinf(turn)));
            let lean = rad(12.0 + 58.0 * self.spread) * (0.9 + 0.2 * w) + (self.rng.f32() - 0.5) * 0.025;
            let way = add(mul(self.n, fm::cosf(lean)), mul(out, fm::sinf(lean)));
            let pace = self.speed * (1.0 - 0.6 * w) * (1.0 + (f[1] - 1.0) * (1.0 - w)) * (0.99 + 0.02 * self.rng.f32());
            let p = madd(madd(self.p, out, ring * (0.85 + 0.3 * self.rng.f32()) * f[2].min(1.1)), self.n, d * (0.6 + 1.2 * self.rng.f32()));
            all.push((madd(p, way, pace * dt * self.rng.f32()), mul(way, pace)));
        }
        l.add(all.into_iter(), u32::MAX);
    }
}
