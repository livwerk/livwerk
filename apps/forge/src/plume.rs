use crate::smoke::{dither, unpack};
use engine_core_base::fm;
use engine_core_mesh::v::*;
use engine_core_trace::{Camera, Frame, Lamp, Setup};

pub struct Plume {
    pub n: [usize; 3],
    pub h: f32,
    pub lo: V3,
    pub fps: f32,
    pub color: V3,
    pub thick: f32,
    pub glow: f32,
    pub lamp: f32,
    pub reds: [f32; 2],
    pub frames: Vec<Vec<u8>>,
}

pub struct Now {
    n: [usize; 3],
    h: f32,
    lo: V3,
    color: V3,
    thick: f32,
    glow: f32,
    lamp: f32,
    reds: [f32; 2],
    soot: Vec<f32>,
    heat: Vec<f32>,
    clear: Vec<f32>,
    pub warm: Option<(V3, f32)>,
}

fn flame(q: f32, [r0, r1]: [f32; 2]) -> V3 {
    let t = (q / 1.1).clamp(0.0, 1.0);
    let s = |a: f32, b: f32| { let x = ((t - a) / (b - a)).clamp(0.0, 1.0); x * x * (3.0 - 2.0 * x) };
    mul([s(r0, r1), 0.55 * s(r0 + 0.08, r1 + 0.32), 0.2 * s(0.5, 1.0)], 1.0 + 1.8 * t)
}

impl Plume {
    pub fn at(&self, t: f32, sun: V3) -> Option<Now> {
        let q = t * self.fps;
        if self.frames.is_empty() || q < 0.0 {
            return None;
        }
        let i = (q as usize).min(self.frames.len() - 1);
        let j = (i + 1).min(self.frames.len() - 1);
        let k = (q - i as f32).clamp(0.0, 1.0);
        let (a, b) = (unpack(&self.frames[i]), if j == i { Vec::new() } else { unpack(&self.frames[j]) });
        let both: Vec<f32> = if b.len() == a.len() { a.iter().zip(&b).map(|(x, y)| x + (y - x) * k).collect() } else { a };
        let half = both.len() / 2;
        if half == 0 || both.iter().all(|x| *x < 1e-4) {
            return None;
        }
        let mut now = Now { n: self.n, h: self.h, lo: self.lo, color: self.color, thick: self.thick, glow: self.glow, lamp: self.lamp, reds: self.reds, soot: both[..half].to_vec(), heat: both[half..].to_vec(), clear: Vec::new(), warm: None };
        let to = mul(sun, 1.0);
        let n = now.n;
        now.clear = engine_core_trace::par::rows(n[2] as u32, 0, &|z| (0..n[0] * n[1]).map(|c| {
            let p = [(c % n[0]) as f32, (c / n[0]) as f32, z as f32];
            let mut tau = 0f32;
            for s in 1..26 {
                let q = madd(p, to, s as f32 * 1.7);
                if (0..3).any(|k| q[k] < 0.0 || q[k] > n[k] as f32 - 1.0) {
                    break;
                }
                tau += now.look(&now.soot, q);
            }
            fm::expf(-tau * now.thick * now.h * 1.7 * 0.6)
        }).collect::<Vec<f32>>()).into_iter().flatten().collect();
        let (mut sum, mut mid) = (0f32, [0f32; 3]);
        for (c, e) in now.heat.iter().enumerate().filter(|(_, e)| **e > 0.08) {
            let p = [(c % n[0]) as f32, (c / n[0] % n[1]) as f32, (c / n[0] / n[1]) as f32];
            (sum, mid) = (sum + e * e, madd(mid, p, e * e));
        }
        if sum > 0.0 {
            now.warm = Some((madd(self.lo, mul(mid, 1.0 / sum), self.h), sum * self.h * self.h * self.h * self.glow));
        }
        Some(now)
    }
}

impl Now {
    fn look(&self, a: &[f32], q: V3) -> f32 {
        let c = [0, 1, 2].map(|k| (q[k].max(0.0) as usize).min(self.n[k] - 2));
        let f = [0, 1, 2].map(|k| (q[k] - c[k] as f32).clamp(0.0, 1.0));
        let i = (c[2] * self.n[1] + c[1]) * self.n[0] + c[0];
        let (dy, dz) = (self.n[0], self.n[0] * self.n[1]);
        let m = |a: f32, b: f32, k: f32| a + (b - a) * k;
        let row = |j: usize| m(a[j], a[j + 1], f[0]);
        m(m(row(i), row(i + dy), f[1]), m(row(i + dz), row(i + dz + dy), f[1]), f[2])
    }

    fn span(&self, o: V3, d: V3) -> Option<(f32, f32)> {
        let (mut a, mut b) = (0f32, f32::MAX);
        for k in 0..3 {
            let hi = self.lo[k] + (self.n[k] - 1) as f32 * self.h;
            let r = 1.0 / if d[k].abs() < 1e-9 { 1e-9f32.copysign(d[k]) } else { d[k] };
            let (x, y) = ((self.lo[k] - o[k]) * r, (hi - o[k]) * r);
            (a, b) = (a.max(x.min(y)), b.min(x.max(y)));
        }
        (b > a).then_some((a, b))
    }
}

pub fn lamp(l: &Now) -> Lamp {
    let (pos, power) = l.warm.unwrap_or(([0.0; 3], 0.0));
    let size = (l.n[1] as f32 * l.h) * 0.12;
    Lamp::Local { pos, rgb: mul([1.0, 0.5, 0.17], power * l.lamp * 4.5 / size.max(1e-3)), range: 400.0, radius: size, cone: 0.0, axis: [0.0, -1.0, 0.0], shadow: true }
}

pub fn dark() -> Lamp {
    Lamp::Local { pos: [0.0, -1e4, 0.0], rgb: [0.0; 3], range: 1.0, radius: 0.01, cone: 0.0, axis: [0.0, -1.0, 0.0], shadow: false }
}

pub fn sun(set: &Setup) -> (V3, V3) {
    set.lamps.iter().find_map(|l| if let Lamp::Dir { to, rgb, .. } = l { Some((norm_or(*to, Y), *rgb)) } else { None }).unwrap_or((Y, [0.0; 3]))
}

pub fn paint(f: &mut Frame, l: &[Now], cam: &Camera, set: &Setup, seed: u32) {
    if l.is_empty() {
        return;
    }
    let aspect = f.w as f32 / f.h as f32;
    let (to, rgb) = sun(set);
    let sky = mul(add(set.sky.radiance(Y), set.sky.radiance([1.0, 0.0, 0.0])), 0.5);
    let (w, src, depth, alpha) = (f.w, &f.rgb, &f.depth, &f.alpha);
    let rows = engine_core_trace::par::rows(f.h, 0, &|y| (0..w).map(|x| {
        let i = (y * w + x) as usize;
        let (o, d) = cam.ray((x as f32 + 0.5) / w as f32 * 2.0 - 1.0, 1.0 - (y as f32 + 0.5) / f.h as f32 * 2.0, aspect);
        let wall = if f.id[i] > 0 { depth[i] } else { f32::MAX };
        let (mut light, mut left) = ([0f32; 3], 1f32);
        let c = dot(d, to);
        let phase = 0.55 + 0.45 * (0.75 / fm::powf(1.5625 - 1.5 * c, 1.5).max(0.05)).min(4.0);
        for v in l {
            let Some((a, b)) = v.span(o, d) else { continue };
            let b = b.min(wall);
            let step = v.h * 0.8;
            let mut t = a + step * dither(x, y, seed);
            while t < b && left > 0.01 {
                let q = mul(sub(madd(o, d, t), v.lo), 1.0 / v.h);
                let (s, e) = (v.look(&v.soot, q), v.look(&v.heat, q));
                if s > 1e-3 || e > 1e-3 {
                    let k = 1.0 - fm::expf(-(s * v.thick + e * 2.0) * step);
                    let lit = add(mul(rgb, v.look(&v.clear, q) * phase), sky);
                    let own = [lit[0] * v.color[0], lit[1] * v.color[1], lit[2] * v.color[2]];
                    light = madd(light, own, left * k * (s * v.thick / (s * v.thick + e * 2.0 + 1e-6)));
                    light = madd(light, flame(e, v.reds), left * v.glow * step / v.h * 0.42);
                    left *= 1.0 - k;
                }
                t += step;
            }
        }
        (add(mul(src[i], left), light), alpha[i].max(1.0 - left))
    }).collect::<Vec<(V3, f32)>>());
    let (px, al): (Vec<V3>, Vec<f32>) = rows.into_iter().flatten().unzip();
    (f.rgb, f.alpha) = (px, al);
}
