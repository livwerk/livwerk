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
            l.add(all.into_iter());
        }
    }
}

pub fn burst(l: &mut Liquid, at: V3, n: V3, volume: f32, speed: f32, spread: f32, rng: &mut Rng) {
    let d = l.of.grain;
    let many = (volume / (d * d * d)).round().max(1.0) as usize;
    let (a, b) = (perp(n), cross(n, perp(n)));
    let size = fm::powf(many as f32, 1.0 / 3.0) * d * 0.7;
    let lobes: Vec<f32> = (0..9).map(|_| 0.7 + 0.6 * rng.f32()).collect();
    let all: Vec<(V3, V3)> = (0..many).map(|_| {
        let turn = rng.f32() * std::f32::consts::TAU;
        let lobe = lobes[((turn / std::f32::consts::TAU * 9.0) as usize).min(8)];
        let out = add(mul(a, fm::cosf(turn)), mul(b, fm::sinf(turn)));
        let r = size * fm::sqrtf(rng.f32());
        let rise = rng.f32();
        let lean = rad(18.0 + 62.0 * spread * (1.0 - 0.6 * rise));
        let way = add(mul(n, fm::cosf(lean)), mul(out, fm::sinf(lean)));
        (madd(madd(at, out, r), n, d * (0.6 + 2.5 * rise)), mul(way, speed * lobe * (0.35 + 0.65 * rise)))
    }).collect();
    l.add(all.into_iter());
}
