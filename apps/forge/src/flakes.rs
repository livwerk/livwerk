use crate::lantern::Lantern;
use engine_core_base::fm;
use engine_core_mesh::v::*;
use engine_core_trace::wnoise::ihash;
use engine_core_trace::{Frame, Setup};

pub struct Fall {
    pub amount: f32,
    pub size: f32,
    pub wind: V3,
    pub far: f32,
    pub sky: V3,
    pub moon: V3,
    pub seed: i32,
}

struct Flake {
    x: f32,
    y: f32,
    z: f32,
    r: f32,
    run: [f32; 2],
    rgb: V3,
    cover: f32,
}

pub fn fall(f: &mut Frame, set: &Setup, l: &[Lantern], s: &Fall) {
    let cam = &set.cam;
    if s.amount <= 0.0 || cam.ortho.is_some() {
        return;
    }
    let (w, h) = (f.w as f32, f.h as f32);
    let (aspect, focal) = (w / h, h * 0.5 / cam.tan_half);
    let room = (2.0 * cam.tan_half).powi(2) * aspect * s.far.powi(3) / 3.0;
    let many = ((room * s.amount) as u32).min(60_000);
    let list: Vec<Flake> = engine_core_trace::par::rows(many, 0, &|k| {
        let r = |n: i32| ihash(k as i32, s.seed, n);
        let z = s.far * fm::cbrtf(r(1)).max(0.02);
        if z < 0.45 {
            return None;
        }
        let (sx, sy) = (r(2) * 2.0 - 1.0, r(3) * 2.0 - 1.0);
        let p = madd(cam.pos, add(cam.fwd, add(mul(cam.right, sx * cam.tan_half * aspect), mul(cam.up, sy * cam.tan_half))), z);
        let size = s.size * (0.55 + 0.9 * r(4) * r(5) + 0.35 * r(6));
        let blur = if cam.focus > 0.0 { 0.012 * (1.0 / z - 1.0 / cam.focus).abs() } else { 0.0 };
        let own = size * 0.5 / z * focal;
        let wide = fm::sqrtf(own * own + (blur * focal).powi(2));
        let speed = add(s.wind, mul([r(7) - 0.5, r(8) - 0.5, r(9) - 0.5], 0.5));
        let run = [dot(speed, cam.right), -dot(speed, cam.up)].map(|v| v * focal / z * 0.02);
        let mut lit = add(s.sky, mul(s.moon, 0.5));
        for q in l {
            lit = add(lit, mul(q.reach(p), 0.55));
        }
        let shown = wide.max(0.75);
        let long = (run[0] * run[0] + run[1] * run[1]).sqrt();
        let cover = (own / shown).powi(2) * shown / (shown + long * 0.5) * fm::expf(-z / s.far * 1.2);
        Some(Flake { x: (sx * 0.5 + 0.5) * w, y: (0.5 - sy * 0.5) * h, z, r: shown, run, rgb: lit.map(|x| x.min(6.0)), cover: cover.min(0.92) })
    }).into_iter().flatten().collect();
    let wide = f.w as usize;
    for q in &list {
        let (ex, ey) = (q.r * 1.6 + q.run[0].abs() * 0.5 + 1.0, q.r * 1.6 + q.run[1].abs() * 0.5 + 1.0);
        let l2 = q.run[0] * q.run[0] + q.run[1] * q.run[1];
        for y in ((q.y - ey).max(0.0) as usize)..((q.y + ey).max(0.0) as usize + 1).min(f.h as usize) {
            for x in ((q.x - ex).max(0.0) as usize)..((q.x + ex).max(0.0) as usize + 1).min(wide) {
                let i = y * wide + x;
                if f.alpha[i] > 0.5 && f.depth[i] < q.z {
                    continue;
                }
                let (dx, dy) = (x as f32 + 0.5 - q.x, y as f32 + 0.5 - q.y);
                let t = if l2 > 1e-6 { ((dx * q.run[0] + dy * q.run[1]) / l2).clamp(-0.5, 0.5) } else { 0.0 };
                let (ax, ay) = (dx - q.run[0] * t, dy - q.run[1] * t);
                let d = fm::sqrtf(ax * ax + ay * ay) / q.r;
                if d >= 1.5 {
                    continue;
                }
                let k = q.cover * (1.0 - engine_core_trace::dirs::smooth(0.35, 1.5, d));
                f.rgb[i] = lerp(f.rgb[i], q.rgb, k);
            }
        }
    }
}
