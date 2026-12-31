use crate::args;
use crate::stage::{Stage, Tex};
use crate::tnoise::{perlin as round, sm};
use engine_api::{ApiError, Value, json};
use engine_core_base::fm;
use engine_core_mesh::noise::{Rng, perlin};
use engine_core_mesh::v::*;
use std::sync::Arc;

#[derive(Clone)]
struct Stroke {
    mid: V2,
    swing: f32,
    face: f32,
    reach: f32,
    half: f32,
    tone: f32,
    gloss: f32,
    tilt: f32,
    id: f32,
}

const BIN: f32 = 0.08;

struct Coat {
    seed: u32,
    size: V2,
    depth: f32,
    wave: f32,
    drag: f32,
    cloud: f32,
    strokes: Vec<Stroke>,
    bins: Vec<Vec<u32>>,
    many: [usize; 2],
}

fn strokes(r: &mut Rng, size: V2, blade: f32, arc: f32, cloud: f32) -> Vec<Stroke> {
    let count = (7.0 * size[0] * size[1] / (blade * arc * 0.75)).ceil() as usize;
    let mut out = Vec::new();
    for i in 0..count {
        let half = blade * 0.5 * r.range(0.62, 1.1);
        let swing = arc * r.range(0.7, 1.5);
        let long = arc * r.range(0.4, 1.05);
        let at = [r.f32() * size[0], r.f32() * size[1]];
        let face = if r.f32() < 0.7 { core::f32::consts::FRAC_PI_2 + r.range(-0.75, 0.75) } else { r.range(0.0, core::f32::consts::TAU) } + if r.f32() < 0.5 { core::f32::consts::PI } else { 0.0 };
        let one = Stroke { mid: [at[0] - swing * fm::cosf(face), at[1] - swing * fm::sinf(face)], swing, face, reach: 0.5 * long / swing, half, tone: cloud * 0.07 * (r.f32() + r.f32() - 1.0), gloss: r.range(-1.0, 1.0), tilt: r.range(-1.0, 1.0), id: i as f32 * 3.7 };
        for k in 0..9 {
            let by = [(k % 3) as f32 - 1.0, (k / 3) as f32 - 1.0];
            out.push(Stroke { mid: [one.mid[0] + by[0] * size[0], one.mid[1] + by[1] * size[1]], ..one.clone() });
        }
    }
    out
}

impl Coat {
    fn fill(&mut self) {
        self.many = self.size.map(|x| (x / BIN).ceil() as usize);
        self.bins = vec![Vec::new(); self.many[0] * self.many[1]];
        for (i, s) in self.strokes.iter().enumerate() {
            let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
            for k in 0..=12 {
                let a = s.face + s.reach * (k as f32 / 6.0 - 1.0);
                let p = [s.mid[0] + s.swing * fm::cosf(a), s.mid[1] + s.swing * fm::sinf(a)];
                (0..2).for_each(|q| (lo[q], hi[q]) = (lo[q].min(p[q] - s.half * 1.2), hi[q].max(p[q] + s.half * 1.2)));
            }
            if (0..2).any(|q| hi[q] < 0.0 || lo[q] > self.size[q]) {
                continue;
            }
            let (a, b) = ([0, 1].map(|q| (lo[q].max(0.0) / BIN) as usize), [0, 1].map(|q| ((hi[q] / BIN) as usize).min(self.many[q] - 1)));
            for y in a[1]..=b[1] {
                for x in a[0]..=b[0] {
                    self.bins[y * self.many[0] + x].push(i as u32);
                }
            }
        }
    }

    fn at(&self, p: V2, px: f32) -> (f32, f32, f32) {
        let (s, u, v) = (self.seed, p[0] / self.size[0], p[1] / self.size[1]);
        let soft = |far: f32, k: u32| round(u, v, self.size.map(|x| ((x / far).round() as i32).max(1)), s + k);
        let bed = self.wave * (0.62 * soft(0.95, 0) + 0.34 * soft(0.42, 1) + 0.14 * soft(0.19, 2));
        let ground = self.cloud * (0.07 * soft(0.8, 3) + 0.05 * soft(0.3, 4) + 0.035 * soft(0.11, 5) + 0.03 * soft(0.035, 6));
        let (mut h, mut tone, mut gloss) = (bed, ground, 0.0);
        let bin = (p[1] / BIN) as usize * self.many[0] + ((p[0] / BIN) as usize).min(self.many[0] - 1);
        for i in &self.bins[bin.min(self.bins.len() - 1)] {
            let k = &self.strokes[*i as usize];
            let d = sub2(p, k.mid);
            let far = fm::sqrtf(d[0] * d[0] + d[1] * d[1]);
            let turn = fm::atan2f(d[1], d[0]) - k.face;
            let turn = turn - core::f32::consts::TAU * (turn / core::f32::consts::TAU).round();
            let along = turn * k.swing;
            let t = (far - k.swing) / k.half + 0.05 * perlin([along * 7.0, k.id, 1.0], s + 20);
            let e = (turn / k.reach).abs() + 0.12 * perlin([t * 2.0, k.id, 2.0], s + 21);
            if t.abs() > 1.0 || e > 1.0 {
                continue;
            }
            let ends = sm(1.0, 0.62, e);
            let press = (0.72 + 0.7 * perlin([along * 5.0, t * 1.3, k.id], s + 22)).clamp(0.12, 1.0);
            let sheer = 1.0 - sm(1.0 - (0.9 * px / k.half).max(0.012), 1.0, t);
            let on = ends * press * sm(-1.0, -0.45, t) * sheer;
            let across = t * k.half;
            let thin = |w: f32, z: f32| perlin([across / w, along / 0.22, k.id + z], s + 23) * (w / px.max(w));
            let hair = 0.55 * thin(0.011, 0.0) + 0.6 * thin(0.0042, 5.0) + 0.5 * thin(0.0018, 9.0);
            h += (bed + self.depth * (0.55 * k.tilt * t + 0.35 * self.drag * hair) - h) * on;
            let lip = fm::expf(-((t - 0.985) * k.half / (0.0011 + 0.5 * px)).powi(2)) * ends * sm(-0.05, 0.4, perlin([along * 8.0, k.id, 4.0], s + 24));
            h += 0.7 * self.depth * lip;
            tone += (ground * 0.6 + k.tone + 0.045 * self.cloud * self.drag * hair - tone) * on * 0.8 - 0.03 * self.cloud * lip;
            gloss += (k.gloss + self.drag * hair - gloss) * on;
        }
        (h, tone, gloss)
    }
}

fn sub2(a: V2, b: V2) -> V2 {
    [a[0] - b[0], a[1] - b[1]]
}

pub fn sheet(st: &mut Stage, a: &Value) -> Result<Value, ApiError> {
    let id = args::s(a, "id", "").to_string();
    let c = args::color(a, "color", [0.5, 0.45, 0.38, 1.0])?;
    let size = { let v = args::floats(a, "tile"); [0, 1].map(|i| v.get(i).copied().unwrap_or(4.8).max(0.3)) };
    let mm = |k: &str, d: f32| args::f(a, k, d) * 0.001;
    let (seed, cloud, smooth) = (args::u(a, "seed", 1), args::f(a, "cloud", 0.4), args::f(a, "rough", 0.7));
    let list = strokes(&mut Rng::new(seed as u64 ^ 0x7a0e), size, mm("blade", 240.0).max(0.02), mm("arc", 620.0).max(0.05), cloud);
    let mut coat = Coat { seed, size, depth: mm("depth", 0.35), wave: mm("wave", 1.4), drag: args::f(a, "drag", 0.5), cloud, strokes: list, bins: Vec::new(), many: [1; 2] };
    coat.fill();
    let wide = args::u(a, "size", 4096).clamp(256, 8192);
    let px = size[0] / wide as f32;
    let high = ((size[1] / px).round() as u32).next_multiple_of(4 * (wide / 256).next_power_of_two().max(1));
    let py = size[1] / high as f32;
    let rows = crate::par::rows(high, &|y| (0..wide).map(|x| coat.at([(x as f32 + 0.5) * px, (y as f32 + 0.5) * py], px)).collect::<Vec<_>>());
    let get = |x: u32, y: u32| rows[(y % high) as usize][(x % wide) as usize].0;
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    let mut out = [Tex::new(wide / 2, high / 2, true), Tex::new(wide, high, false), Tex::new(wide / 4, high / 4, false)];
    let mut mean = [0f64; 3];
    let steep = 5.0;
    let near = |x: u32, y: u32, n: u32, k: fn(&(f32, f32, f32)) -> f32| (0..n * n).map(|q| k(&rows[(y * n + q / n) as usize][(x * n + q % n) as usize])).sum::<f32>() / (n * n) as f32;
    for y in 0..high {
        for x in 0..wide {
            let e = norm([-steep * (get(x + 1, y) - get(x + wide - 1, y)) / (2.0 * px), steep * (get(x, y + 1) - get(x, y + high - 1)) / (2.0 * py), 1.0]);
            out[1].put(x, y, [b(e[0] * 0.5 + 0.5), b(e[1] * 0.5 + 0.5), b(e[2] * 0.5 + 0.5), 255]);
        }
    }
    for y in 0..high / 2 {
        for x in 0..wide / 2 {
            let tone = fm::expf(near(x, y, 2, |t| t.1));
            let col = [0, 1, 2].map(|k| (c[k] * (1.0 + (tone - 1.0) * [0.94, 1.0, 1.1][k])).clamp(0.0, 1.0));
            (0..3).for_each(|k| mean[k] += 4.0 * col[k] as f64);
            out[0].put(x, y, [crate::color::to_byte(col[0]), crate::color::to_byte(col[1]), crate::color::to_byte(col[2]), 255]);
        }
    }
    for y in 0..high / 4 {
        for x in 0..wide / 4 {
            out[2].put(x, y, [b(smooth + 0.09 * near(x, y, 4, |t| t.2)), 128, 255, 0]);
        }
    }
    let mut m = st.mat(&id);
    (m.base, m.base_tex, m.normal_tex, m.data_tex) = ([1.0; 4], Some(format!("{id}.base")), Some(format!("{id}.normal")), Some(format!("{id}.data")));
    m.put("surf.rough_map", 1.0);
    m.put("surf.normal", 1.0 / steep);
    let mean = mean.map(|x| x / (wide as f64 * high as f64));
    m.params.insert("stock.mean".into(), mean.map(|x| x as f32).to_vec());
    for (t, k) in out.into_iter().zip(["base", "normal", "data"]) {
        st.texs.insert(format!("{id}.{k}"), Arc::new(t));
    }
    st.mats.insert(id.clone(), m);
    st.tiles.insert(id.clone(), [1.0; 2]);
    Ok(json!({"id": id, "size": [wide, high], "mm": px * 1000.0, "strokes": coat.strokes.len() / 9, "mean": mean}))
}
