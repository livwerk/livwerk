use crate::args;
use crate::stage::{Stage, Tex};
use crate::tnoise::{perlin, sm};
use engine_api::{ApiError, Value, json};
use engine_core_base::fm;
use engine_core_mesh::v::*;
use std::sync::Arc;

struct Bark {
    seed: u32,
    color: V3,
    dark: V3,
    moss: V3,
    many: V2,
    ridge: f32,
    deep: f32,
    gap: f32,
    flake: f32,
    green: f32,
    grey: f32,
}

impl Bark {
    fn at(&self, u: f32, v: f32) -> (V3, f32, f32) {
        let s = self.seed;
        let p = |x: f32, y: f32, k: u32, u: f32, v: f32| perlin(u, v, [(self.many[0] * x).round().max(1.0) as i32, (self.many[1] * y).round().max(1.0) as i32], s + k);
        let sway = [0.5 * p(0.35, 0.8, 0, u, v) + 0.16 * p(1.3, 3.0, 1, u, v), 0.5 * p(0.6, 0.7, 2, u, v)];
        let (a, b) = (u + sway[0] / self.many[0], v + sway[1] / self.many[1]);
        let broad = p(0.4, 0.5, 3, u, v);
        let torn = |k: u32| 0.17 * p(6.0, 8.0, k, u, v) + 0.12 * p(15.0, 22.0, k + 1, u, v) + 0.08 * p(34.0, 60.0, k + 2, u, v);
        let wide = self.gap * (1.0 + 0.9 * p(0.7, 0.9, 4, u, v)).max(0.25);
        let long = (p(1.0, 1.0, 5, a, b) + 0.26 * p(3.1, 3.4, 6, a, b) + torn(30)).abs() / wide;
        let side = (p(1.9, 1.5, 7, a, b) + 0.24 * p(5.1, 5.0, 8, a, b) + torn(33)).abs() / (wide * 0.8) + 0.22;
        let across = (p(1.5, 5.5, 9, a, b) + 0.25 * p(4.0, 13.0, 10, a, b) + torn(36)).abs() / (wide * 0.6) + 0.4 + 0.5 * broad;
        let near = long.min(side);
        let plate = 1.0 - fm::expf(-1.7 * near.min(across));
        let top = sm(0.35, 0.95, plate);
        let step = |x: f32, y: f32, k: u32| { let n = 2.6 * p(x, y, k, a, b) + 0.4 * p(x * 4.0, y * 4.0, k + 1, a, b); n - n.floor() };
        let scale = self.flake * (0.6 * step(1.1, 2.6, 11) + 0.4 * step(2.4, 5.0, 13));
        let line = |x: f32, y: f32, k: u32| 0.42 - 1.6 * p(x, y, k, a, b).abs();
        let fibre = 0.42 * line(4.5, 2.4, 15) + 0.34 * line(10.0, 5.0, 16) + 0.3 * line(22.0, 9.0, 22);
        let grit = 0.6 * p(16.0, 60.0, 17, u, v) + 0.4 * p(34.0, 130.0, 18, u, v);
        let lift = self.deep * (0.8 * plate + 0.16 * top * (scale - 0.5) + 0.3 * fibre * (0.4 + 0.6 * top) + 0.07 * grit);
        let tone = 0.45 * broad + 0.3 * (scale - 0.3) * top + 0.95 * fibre + 0.5 * grit;
        let mut c = lerp(self.dark, self.color, sm(0.12, 0.86, plate));
        let ash = [0.3 * c[0] + 0.5 * c[1] + 0.2 * c[2]; 3];
        c = lerp(c, mul(ash, 1.25), self.grey * top * sm(-0.1, 0.45, broad + 0.4 * p(2.0, 2.2, 19, u, v)));
        c = lerp(c, self.moss, self.green * sm(0.05, 0.5, p(0.5, 0.35, 20, u, v) + 0.45 * p(3.0, 4.0, 21, u, v)) * (0.35 + 0.65 * top));
        (mul(c, fm::expf(tone)).map(|x| x.clamp(0.0, 1.0)), lift, 0.05 * (1.0 - top) - 0.04 * fibre)
    }
}

pub fn sheet(st: &mut Stage, a: &Value) -> Result<Value, ApiError> {
    let id = args::s(a, "id", "").to_string();
    let c = |k: &str, d: V3| args::color(a, k, [d[0], d[1], d[2], 1.0]).map(|c| [c[0], c[1], c[2]]);
    let size = { let v = args::floats(a, "tile"); [0, 1].map(|i| v.get(i).copied().unwrap_or(1.1).max(0.05)) };
    let ridge = args::f(a, "ridge", 46.0).max(2.0) * 0.001;
    let color = c("color", [0.2, 0.15, 0.1])?;
    let bark = Bark { seed: args::u(a, "seed", 1), color, dark: c("dark", mul(color, 0.16))?, moss: c("moss", [0.09, 0.11, 0.04])?, many: [size[0] / ridge, size[1] / (args::f(a, "length", 230.0).max(2.0) * 0.001)], ridge, deep: args::f(a, "depth", 12.0) * 0.001, gap: args::f(a, "gap", 0.16).clamp(0.02, 1.0), flake: args::f(a, "flake", 0.5), green: args::f(a, "green", 0.0).clamp(0.0, 1.0), grey: args::f(a, "grey", 0.3).clamp(0.0, 1.0) };
    let wide = args::u(a, "size", 1024).clamp(64, 4096);
    let high = ((wide as f32 * size[1] / size[0]).round() as u32).next_multiple_of(4 * (wide / 256).next_power_of_two().max(1));
    let (px, py, smooth) = (size[0] / wide as f32, size[1] / high as f32, args::f(a, "rough", 0.9));
    let rows = crate::par::rows(high, &|y| (0..wide).map(|x| {
        let four = [[0.25, 0.25], [0.75, 0.25], [0.25, 0.75], [0.75, 0.75]].map(|d| bark.at((x as f32 + d[0]) / wide as f32, 1.0 - (y as f32 + d[1]) / high as f32));
        four.iter().fold(([0.0; 3], 0.0, 0.0), |s, f| (madd(s.0, f.0, 0.25), s.1 + 0.25 * f.1, s.2 + 0.25 * f.2))
    }).collect::<Vec<_>>());
    let get = |x: u32, y: u32| rows[(y % high) as usize][(x % wide) as usize].1;
    let reach = ((bark.ridge * 0.35 / px).round() as u32).max(1);
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    let mut out = [Tex::new(wide, high, true), Tex::new(wide, high, false), Tex::new(wide, high, false)];
    let mut mean = [0f64; 3];
    for y in 0..high {
        for x in 0..wide {
            let (col, lift, rough) = rows[y as usize][x as usize];
            let around = [(reach, 0), (wide - reach, 0), (0, reach), (0, high - reach)].iter().map(|d| get(x + d.0, y + d.1)).sum::<f32>() * 0.25;
            let shut = ((around - lift) / bark.deep.max(1e-5)).clamp(0.0, 0.8);
            let col = mul(col, 1.0 - 0.45 * shut);
            (0..3).for_each(|k| mean[k] += col[k] as f64);
            let e = norm([(-(get(x + 1, y) - get(x + wide - 1, y)) / (2.0 * px)).clamp(-1.8, 1.8), ((get(x, y + 1) - get(x, y + high - 1)) / (2.0 * py)).clamp(-1.8, 1.8), 1.0]);
            out[0].put(x, y, [crate::color::to_byte(col[0]), crate::color::to_byte(col[1]), crate::color::to_byte(col[2]), 255]);
            out[1].put(x, y, [b(e[0] * 0.5 + 0.5), b(e[1] * 0.5 + 0.5), b(e[2] * 0.5 + 0.5), 255]);
            out[2].put(x, y, [b(smooth + rough), 128, b(1.0 - 0.7 * shut), 0]);
        }
    }
    let mean = mean.map(|x| x / (wide as f64 * high as f64));
    let mut m = st.mat(&id);
    m.params.insert("stock.mean".into(), mean.map(|x| x as f32).to_vec());
    (m.base, m.base_tex, m.normal_tex, m.data_tex) = ([1.0; 4], Some(format!("{id}.base")), Some(format!("{id}.normal")), Some(format!("{id}.data")));
    for k in ["surf.rough_map", "surf.normal", "surf.cavity"] {
        m.put(k, 1.0);
    }
    for (t, k) in out.into_iter().zip(["base", "normal", "data"]) {
        st.texs.insert(format!("{id}.{k}"), Arc::new(t));
    }
    st.mats.insert(id.clone(), m);
    st.tiles.insert(id.clone(), size);
    Ok(json!({"id": id, "size": [wide, high], "mm": px * 1000.0, "mean": mean}))
}
