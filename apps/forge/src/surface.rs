use crate::args;
use crate::cmd_pbr::{Maps, store};
use crate::stage::{Stage, Tex, stage};
use crate::tnoise::*;
use engine_api::{ApiError, Registry, Value, json};
use engine_core_base::fm;
use engine_core_mesh::v::*;

const SHAPES: [&str; 9] = ["noise", "fiber", "weave", "grid", "grain", "hide", "cement", "ripple", "crack"];
const FULL: f32 = std::f32::consts::PI;

pub static QUICK: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

struct Layer {
    kind: usize,
    a: f32,
    b: f32,
    cols: Vec<V3>,
    mix: f32,
    bump: f32,
    rough: Option<f32>,
    metal: Option<f32>,
    amount: f32,
    gap: f32,
    shift: f32,
    vary: f32,
    turn: [i32; 2],
    own: bool,
    seed: u32,
    over: i32,
}

struct Way {
    id: f32,
    upright: bool,
}

struct Hit {
    k: f32,
    h: f32,
    id: f32,
}

fn list(v: &Value) -> Vec<Value> {
    match v {
        Value::Null => Vec::new(),
        Value::Array(l) if !l.iter().all(Value::is_number) => l.clone(),
        x => vec![x.clone()],
    }
}

fn layer(v: &Value, i: usize, seed: u32) -> Result<Layer, ApiError> {
    let name = args::s(v, "shape", "");
    let kind = SHAPES.iter().position(|s| *s == name).ok_or_else(|| args::bad("layers", format!("shape must be {}", SHAPES.join("、")), v))?;
    let size = args::floats(v, "size");
    let a = size.first().copied().filter(|x| *x > 0.0).ok_or_else(|| args::bad("layers", format!("layer {}: {name} needs a size in millimeters", i + 1), v))?;
    let b = size.get(1).copied().filter(|x| *x > 0.0).unwrap_or(if name == "fiber" { a * 60.0 } else { a });
    let cols = list(&v["color"]).iter().map(|c| args::color(&json!({"c": c}), "c", [0.0; 4]).map(|c| [c[0], c[1], c[2]])).collect::<Result<Vec<V3>, _>>()?;
    let deg = args::f(v, "turn", 0.0);
    let turn = (-3..=3).flat_map(|p| (0..=3).map(move |q| [p, q])).filter(|t| *t != [0, 0]).min_by(|x, y| {
        let off = |t: &[i32; 2]| {
            let d = (t[1] as f32).atan2(t[0] as f32).to_degrees() - deg;
            (d - 180.0 * (d / 180.0).round()).abs() + (t[0].abs() + t[1].abs()) as f32 * 0.4
        };
        off(x).total_cmp(&off(y))
    }).unwrap_or([1, 0]);
    let gap = args::f(v, "gap", match name { "weave" => a * 0.07, "grid" => (a.min(b) * 0.02).clamp(0.6, 12.0), "crack" => (a * 0.012).clamp(0.15, 4.0), _ => 0.0 }).max(0.0);
    let over = if name == "grid" { size.get(1).map_or(1, |x| (*x > 0.0) as i32) } else { (args::f(v, "twill", 1.0).round() as i32).clamp(-8, 8) };
    let bump = v["bump"].as_f64().map_or(match name { "weave" => a * if over.abs() > 1 { 0.08 } else { 0.22 }, "grid" => gap * 0.4, "crack" => gap * 0.6, "hide" => a * 0.12, "cement" => a * 0.3, "ripple" => a * 0.03, _ => 0.0 }, |x| x as f32);
    Ok(Layer { kind, a, b, cols, mix: args::f(v, "mix", 1.0).clamp(0.0, 1.0), bump, rough: v["rough"].as_f64().map(|x| x as f32), metal: v["metal"].as_f64().map(|x| x as f32), amount: args::f(v, "amount", 0.5).clamp(0.0, 1.0), gap, shift: args::f(v, "shift", 0.0).rem_euclid(1.0), over, vary: args::f(v, "vary", match name { "weave" => 0.10, "grid" => 0.08, "grain" => 0.06, "hide" => 0.05, "cement" => 0.08, _ => 0.0 }).clamp(0.0, 1.0), turn, own: v["turn"].is_number(), seed: args::u(v, "seed", seed.wrapping_add(i as u32 * 7919)) })
}

fn even(x: f32) -> i32 {
    whole(x, 2)
}

fn whole(x: f32, of: i32) -> i32 {
    ((x / of as f32).round() as i32 * of).max(of)
}

fn leap(t: f32, n: f32) -> f32 {
    let c = fm::cosf(FULL * (t - (n - 1.0) * 0.5) / n) * (1.0 + (n - 1.0) * 0.55);
    fm::sinf(FULL * 0.5 * c.clamp(-1.0, 1.0))
}

impl Layer {
    fn named(&self) -> &'static str {
        SHAPES[self.kind]
    }

    fn wants(&self) -> f32 {
        match self.named() {
            "noise" => self.a.max(self.b) * 3.0,
            "fiber" => (self.b * 1.5).max(self.a * 60.0),
            "weave" => self.a * if self.over.abs() > 1 { 32.0 } else { 24.0 },
            "grid" => self.a.max(self.b) * 5.0,
            "grain" => self.b * 24.0,
            "hide" => self.a * 110.0,
            "cement" => self.a * 90.0,
            "ripple" => self.a * 9.0,
            _ => self.a * 6.0,
        }
    }

    fn least(&self) -> f32 {
        match self.named() {
            "noise" => self.a.min(self.b) * 0.2,
            "fiber" => self.a,
            "weave" => self.a * 0.12,
            "grid" => if self.gap > 0.0 { self.gap } else { self.a.min(self.b) * 0.2 },
            "grain" => self.a * 0.4,
            "hide" => self.a * 0.3,
            "cement" => self.a * 0.4,
            "ripple" => self.a * 0.1,
            _ => self.gap,
        }
    }

    fn fades(&self) -> f32 {
        if matches!(self.named(), "hide" | "cement") { self.a * 6.0 } else { self.least() }
    }

    fn brick(&self, u: f32, v: f32, t: [f32; 2], px: f32) -> (f32, f32) {
        let [p, q] = self.turn;
        let long = fm::sqrtf((p * p + q * q) as f32);
        let n = |m: f32, k: usize| ((t[k] / m / long).round() as i32).clamp(1, 16_384);
        let (nx, ny) = (n(self.a, 0), if self.shift > 0.0 { even(t[1] / self.b / long) } else { n(self.b, 1) });
        let y = v * ny as f32;
        let r = y.floor();
        let x = u * nx as f32 + self.shift * (r as i32).rem_euclid(2) as f32;
        let i = x.floor();
        let (dx, dy) = ((x - i).min(i + 1.0 - x) * self.a, (y - r).min(r + 1.0 - y) * self.b);
        let c = self.gap * 0.5 + self.bump.max(px) * 1.2;
        let edge = if self.over == 0 { dx } else if dx < c && dy < c { c - fm::sqrtf((c - dx) * (c - dx) + (c - dy) * (c - dy)) } else { dx.min(dy) };
        (edge, h01((i as i32).rem_euclid(nx), (r as i32).rem_euclid(ny), 23, self.seed))
    }

    fn at(&self, u: f32, v: f32, t: [f32; 2], px: f32, way: &mut Option<Way>) -> Hit {
        let [p, q] = self.turn;
        let long = fm::sqrtf((p * p + q * q) as f32);
        let (u, v) = (u * p as f32 + v * q as f32, v * p as f32 - u * q as f32);
        let n = |m: f32, k: usize| ((t[k] / m / long).round() as i32).clamp(1, 16_384);
        let see = |m: f32| sm(1.2, 2.8, m / px);
        match self.named() {
            "noise" => {
                let (m, bend) = ([n(self.a, 0), n(self.b, 1)], [0.45 / n(self.a, 0) as f32, 0.45 / n(self.b, 1) as f32]);
                let (x, y) = (u + fbm(u, v, m, 3, 0.6, self.seed + 31) * bend[0] * 2.0, v + fbm(u, v, m, 3, 0.6, self.seed + 57) * bend[1] * 2.0);
                let f = fbm(x, y, m, 5, 0.55, self.seed) * 1.7;
                let e = (0.5 - self.amount) * 1.8;
                Hit { k: sm(e - 0.28, e + 0.28, f), h: f * 0.5, id: h01((f * 7.0) as i32, 3, 1, self.seed) }
            }
            "fiber" => {
                let (id, upright) = way.as_ref().filter(|_| !self.own).map_or((0.0, true), |w| (w.id, w.upright));
                let (x, y, i, j) = if upright { (u, v, 0, 1) } else { (v, u, 1, 0) };
                let (x, y) = (x + id * 3.713, y + id * 7.31);
                let wide = self.a.max(px * 2.2);
                let one = |w: f32, l: f32, s: u32| perlin(x, y, [n(w, i), n(l, j)], self.seed + s);
                let f = (one(wide * 1.6, self.b, 1) * 0.6 + one(wide * 0.8, self.b * 0.45, 2) * 0.7) * (self.a / wide).max(0.3);
                let e = (0.5 - self.amount) * 1.1;
                Hit { k: sm(e - 0.32, e + 0.32, f), h: f * 0.5, id }
            }
            "weave" => {
                let (over, lean) = (self.over.abs().max(1), if self.over < 0 { -1.0 } else { 1.0 });
                let (nx, ny) = (whole(t[0] / self.a / long, over * 2), whole(t[1] / self.a / long, over * 2));
                let (x, y) = (u * nx as f32, v * ny as f32);
                let (i, j) = (x.floor(), y.floor());
                let half = 1.0 - (self.gap / self.a).min(0.8);
                let across = |f: f32| (f * 2.0 - 1.0) / half;
                let swing = |t: f32| if over == 1 { 0.5 * fm::cosf(FULL * t) } else { 0.5 * leap(t.rem_euclid(over as f32 * 2.0), over as f32) };
                let round = |a: f32| if a.abs() < 1.0 { Some(fm::sqrtf(fm::sqrtf(1.0 - a * a * a * a))) } else { None };
                let up = round(across(x - i)).map(|r| r * 0.42 + swing(y - 0.5 - lean * i));
                let side = round(across(y - j)).map(|r| r * 0.42 - swing(j - lean * (x - 0.5)));
                let (h, upright) = match (up, side) {
                    (Some(a), Some(b)) => (a.max(b), a >= b),
                    (Some(a), None) => (a, true),
                    (None, Some(b)) => (b, false),
                    _ => (-0.62, true),
                };
                let id = if upright { h01((i as i32).rem_euclid(nx), 1, 0, self.seed) } else { h01((j as i32).rem_euclid(ny), 2, 0, self.seed) };
                *way = Some(Way { id, upright });
                let h = -0.05 + (h + 0.05) * see(self.a * 0.5);
                Hit { k: sm(0.28, -0.38, h), h, id }
            }
            "grid" => {
                let (edge, id) = self.brick(u, v, t, px);
                let k = if self.gap > 0.0 { 1.0 - sm(self.gap * 0.5 - px * 0.6, self.gap * 0.5 + self.bump.max(px), edge) } else { 0.0 };
                *way = Some(Way { id, upright: self.b >= self.a });
                Hit { k: k * see(self.gap * 1.5), h: -k * see(self.gap * 1.5), id }
            }
            "grain" => {
                let (lo, hi) = (self.a.min(self.b), self.a.max(self.b));
                let steps = if hi > lo * 1.3 { 3 } else { 1 };
                for s in 0..steps {
                    let size = hi * (lo / hi).powf(s as f32 / (steps - 1).max(1) as f32) * 1.3;
                    let wob = size * 0.16;
                    let (wx, wy) = (perlin(u, v, [n(size * 0.6, 0), n(size * 0.6, 1)], self.seed + 60 + s) * wob / t[0], perlin(u, v, [n(size * 0.6, 0), n(size * 0.6, 1)], self.seed + 70 + s) * wob / t[1]);
                    let c = cells(u + wx, v + wy, [n(size, 0), n(size, 1)], 0.95, self.seed + s * 131);
                    let chance = 1.0 - (1.0 - self.amount).powf(1.0 / steps as f32).powf(1.35);
                    if c.id >= chance {
                        continue;
                    }
                    let own = h01((c.id * 65_536.0) as i32, s as i32, 5, self.seed);
                    let pick = |k: i32| h01((c.id * 65_536.0) as i32, k, s as i32 + 20, self.seed);
                    let sides = 5 + (pick(0) * 3.0) as i32;
                    let girth = 0.36 + 0.12 * own;
                    let out = (0..sides).map(|j| {
                        let a = FULL * 2.0 * (pick(1) + (j as f32 + 0.5 * pick(30 + j)) / sides as f32);
                        c.dx * fm::cosf(a) + c.dy * fm::sinf(a) - girth * (0.62 + 0.5 * pick(50 + j))
                    }).fold(f32::MIN, f32::max);
                    let soft = (px / size).max(0.015);
                    let k = sm(soft, -soft, out) * sm(0.02, 0.05, c.f2 - c.f1) * see(size * 0.8);
                    if k > 0.02 {
                        return Hit { k, h: k, id: h01((c.id * 65_536.0) as i32, s as i32, 9, self.seed) };
                    }
                }
                Hit { k: 0.0, h: 0.0, id: 0.0 }
            }
            "hide" | "cement" | "ripple" => {
                let q = crate::surface_more::Patch { u, v, tile: t, px, size: self.a, amount: self.amount, seed: self.seed };
                let (k, h, id) = match self.named() { "hide" => q.hide(), "cement" => q.cement(), _ => q.ripple() };
                Hit { k, h, id }
            }
            _ => {
                let (wx, wy) = (fbm(u, v, [n(self.a * 0.5, 0), n(self.a * 0.5, 1)], 3, 0.5, self.seed + 1) * self.a * 0.35 / t[0], fbm(u, v, [n(self.a * 0.5, 0), n(self.a * 0.5, 1)], 3, 0.5, self.seed + 2) * self.a * 0.35 / t[1]);
                let c = cells(u + wx, v + wy, [n(self.a, 0), n(self.a, 1)], 1.0, self.seed + 3);
                let wide = self.gap / self.a * (0.4 + 1.2 * sm(-0.3, 0.4, perlin(u, v, [n(self.a, 0), n(self.a, 1)], self.seed + 4)));
                let some = sm((1.0 - self.amount) * 0.9 - 0.2, (1.0 - self.amount) * 0.9 + 0.1, h01((c.id * 65_536.0) as i32, 1, 7, self.seed));
                let k = (1.0 - sm(wide * 0.5, wide * 0.5 + (px / self.a).max(wide * 0.6), c.f2 - c.f1)) * see(self.gap * 1.4) * some;
                Hit { k, h: -k, id: c.id }
            }
        }
    }
}

fn spread(layers: &[Layer], asked: Option<f32>, reach: f32, most: f32, near: f32) -> [f32; 2] {
    let least = layers.iter().map(Layer::least).fold(f32::MAX, f32::min);
    let want = asked.unwrap_or_else(|| layers.iter().map(Layer::wants).fold(0f32, f32::max).max((reach * 600.0).min(most * least / 2.6)).clamp(30.0, 3000.0).min(if near > 0.0 { (most * near * 1.03).max(layers.iter().map(|l| l.a.max(l.b)).fold(0.0, f32::max) * 1.2) } else { f32::MAX }));
    let want = if asked.is_none() && reach > 0.0 && layers.iter().any(|l| l.named() == "cement") { want.min((reach * 1600.0).max(300.0)) } else { want };
    let Some(l) = layers.iter().find(|l| matches!(l.named(), "weave" | "grid")) else { return [want; 2] };
    let long = fm::sqrtf((l.turn[0] * l.turn[0] + l.turn[1] * l.turn[1]) as f32);
    let (x, y) = if l.named() == "weave" { (l.a * 2.0, l.a * 2.0) } else { (l.a, l.b * if l.shift > 0.0 { 2.0 } else { 1.0 }) };
    [x, y].map(|m| (want / m / long).round().max(1.0) * m * long)
}

fn bumps(st: &mut Stage, id: &str, own: &Tex, much: f32) {
    let Some(t) = st.texs.get(&format!("{id}.normal")).cloned() else { return };
    let (mut out, n) = (t.as_ref().clone(), t.w as usize);
    let slope = |p: [f32; 4]| { let z = (p[2] * 2.0 - 1.0).max(0.1); [(p[0] * 2.0 - 1.0) / z, (p[1] * 2.0 - 1.0) / z] };
    for i in 0..n * t.h as usize {
        let (u, v) = (((i % n) as f32 + 0.5) / n as f32, ((i / n) as f32 + 0.5) / t.h as f32);
        let (a, b) = (slope(crate::scene::sample(&t, [u, v])), slope(crate::scene::sample(own, [u, v])));
        let q = norm([a[0] + b[0] * much, a[1] + b[1] * much, 1.0]);
        (0..3).for_each(|k| out.px[i * 4 + k] = ((q[k] * 0.5 + 0.5) * 255.0 + 0.5) as u8);
    }
    st.texs.insert(format!("{id}.normal"), std::sync::Arc::new(out));
}

pub fn register(reg: &mut Registry) {
    reg.command("tex.surface", "用不带材料名的形状叠出一套无缝贴图(底色、法线、粗糙 / 金属 / 凹处、高度),挂成同名的材质。尺寸都是毫米;look({ on: […] }) 用的就是它", |ctx, a| {
        let id = args::s(a, "id", "").to_string();
        let seed = args::u(a, "seed", 1).wrapping_mul(1013);
        let base = args::color(a, "color", [0.5, 0.5, 0.5, 1.0])?;
        let (rough, metal) = (args::f(a, "rough", 0.6), args::f(a, "metal", 0.0));
        let layers = a["layers"].as_array().into_iter().flatten().enumerate().map(|(i, l)| layer(l, i, seed)).collect::<Result<Vec<_>, _>>()?;
        let most = args::u(a, "size", 2048).clamp(64, 4096) as usize;
        let under = match a["over"].as_str() {
            Some(o) => {
                let st = stage(ctx);
                let m = st.mat(o);
                let tex = |n: &Option<String>| n.as_ref().and_then(|n| st.texs.get(n)).cloned();
                Some((tex(&m.base_tex), tex(&m.data_tex), tex(&m.normal_tex), m, st.tiles.get(o).copied().unwrap_or([1.0; 2])))
            }
            None => None,
        };
        let t = spread(&layers, a["tile"].as_f64().filter(|x| *x > 0.0).map(|x| x as f32 * 1000.0), args::f(a, "reach", 0.0), most as f32, args::f(a, "near", 0.0));
        let t = under.as_ref().map_or(t, |x| x.4.map(|m| m * 1000.0));
        let least = layers.iter().map(Layer::least).fold(f32::MAX, f32::min);
        let need = (t[0].max(t[1]) / least.max(1e-4) * 2.6).max(if args::f(a, "near", 0.0) > 0.0 { t[0].max(t[1]) / args::f(a, "near", 0.0) / 1.03 } else { 0.0 }) as usize;
        let n = [512, 1024, 2048, 4096].into_iter().find(|s| *s >= need).unwrap_or(4096).max(under.as_ref().and_then(|x| x.0.as_ref()).map_or(0, |t| t.w as usize)).min(most);
        let px = t[0].max(t[1]) / n as f32;
        let faint: Vec<Value> = layers.iter().enumerate().filter(|(_, l)| l.fades() < px * 1.3).map(|(i, l)| {
            let big = layers.iter().enumerate().max_by(|x, y| x.1.wants().total_cmp(&y.1.wants())).map_or(0, |x| x.0);
            json!({"layer": i, "shape": l.named(), "finest_mm": px * 2.6, "tile_m": (l.least() * n as f32 / 2.6 / 1000.0 * 1000.0).round() / 1000.0, "because": big, "because_shape": layers[big].named()})
        }).collect();
        let (whole, quick) = (n, QUICK.load(std::sync::atomic::Ordering::Relaxed));
        let n = if quick > 0 && under.is_none() { n.min(quick) } else { n };
        let px = t[0].max(t[1]) / n as f32;
        let tinted = !a["color"].is_null();
        let lift = if args::b(a, "plain", false) { layers.iter().filter(|l| l.named() != "grain").map(|l| 1.0 + l.vary).product::<f32>() } else { 0.0 };
        let b0 = if lift > 0.0 { [1.0 / lift; 3] } else { [base[0], base[1], base[2]] };
        let strand = layers.iter().find(|l| l.named() == "weave").or(layers.iter().find(|l| l.named() == "fiber")).map(|l| { let [p, q] = l.turn.map(|x| x as f32); [fm::atan2f(q, p), fm::atan2f(p, -q)].map(|a| fm::cosf((a - FULL * 0.5 + 1e-5).rem_euclid(FULL)) * 0.5 + 0.5) });
        let rows = crate::par::rows_if(n > 200, n as u32, &|y| (0..n).map(|x| {
            let (u, v) = ((x as f32 + 0.5) / n as f32, (y as f32 + 0.5) / n as f32);
            let (mut h, mut c, mut r, mut m, mut way) = (0f32, b0, rough, metal, None);
            if let Some((base, data, _, mat, _)) = &under {
                let b = base.as_ref().map_or([1.0; 4], |t| crate::scene::sample(t, [u, v]));
                c = [b[0] * mat.base[0] * if tinted { b0[0] } else { 1.0 }, b[1] * mat.base[1] * if tinted { b0[1] } else { 1.0 }, b[2] * mat.base[2] * if tinted { b0[2] } else { 1.0 }];
                (r, m) = data.as_ref().map_or((mat.num("surf.rough"), mat.num("surf.metal")), |t| { let d = crate::scene::sample(t, [u, v]); (d[0], d[3] * mat.num("surf.metal")) });
            }
            for l in &layers {
                let q = l.at(u, v, t, px, &mut way);
                h += q.h * l.bump;
                if l.vary > 0.0 && !matches!(l.named(), "grain") {
                    c = mul(c, 1.0 + l.vary * (q.id * 2.0 - 1.0));
                }
                let col = match l.cols.len() {
                    0 => mul(c, if l.rough.is_some() || l.metal.is_some() { 1.0 } else { 0.4 }),
                    k => mul(l.cols[((q.id * k as f32) as usize).min(k - 1)], 1.0 + if l.named() == "grain" { l.vary * ((q.id * 97.0).fract() * 2.0 - 1.0) } else { 0.0 }),
                };
                let k = q.k * l.mix;
                c = lerp(c, col, k);
                r += (l.rough.unwrap_or(r) - r) * k;
                m += (l.metal.unwrap_or(m) - m) * k;
            }
            let to = strand.map_or(1.0, |w| w[way.as_ref().is_none_or(|w| w.upright) as usize]);
            (h, c, r, m, to)
        }).collect::<Vec<_>>());
        let (lo, hi) = crate::par::rows_if(n > 200, n as u32, &|y| rows[y as usize].iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.0), a.1.max(p.0)))).into_iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.0), a.1.max(p.1)));
        let deep = (hi - lo).max(1e-6);
        let mut k = Maps { n, m: n, h: Vec::new(), c: Vec::new(), r: Vec::new(), metal: Vec::new(), way: Vec::new() };
        let all = || rows.iter().flatten();
        crate::team::scope(|s| {
            s.spawn(|| k.h = all().map(|p| (p.0 - lo) / deep).collect());
            s.spawn(|| k.c = all().map(|p| p.1.map(|x| x.clamp(0.0, 1.0))).collect());
            s.spawn(|| k.r = all().map(|p| p.2.clamp(0.02, 1.0)).collect());
            s.spawn(|| k.metal = all().map(|p| p.3.clamp(0.0, 1.0)).collect());
            s.spawn(|| k.way = all().map(|p| p.4).collect());
        });
        drop(rows);
        let tile = t.map(|x| x / 1000.0);
        store(stage(ctx), &id, &k, tile, deep / 1000.0, (deep / 1000.0 / tile[0] * 60.0).clamp(0.0, 1.0));
        if !layers.is_empty() && layers.iter().all(|l| l.named() == "ripple") && let Some(m) = stage(ctx).mats.get_mut(&id) {
            (m.base, m.base_tex, m.data_tex) = ([base[0], base[1], base[2], 1.0], None, None);
            m.put("surf.rough_map", 0.0);
            m.put("surf.rough", rough);
            m.put("surf.metal", metal);
            [".base", ".data", ".height"].iter().for_each(|k| drop(stage(ctx).texs.remove(&format!("{id}{k}"))));
        }
        if let Some((_, _, Some(own), mat, _)) = under {
            bumps(stage(ctx), &id, &own, mat.num("surf.normal"));
        }
        if let Some(l) = layers.iter().find(|l| l.named() == "grid" && !l.own).filter(|_| args::b(a, "bricks", false)) {
            let px4 = crate::par::rows_if(n > 200, n as u32, &|y| (0..n).flat_map(|x| {
                let (d, id) = l.brick((x as f32 + 0.5) / n as f32, (y as f32 + 0.5) / n as f32, t, px);
                [(((d - l.gap * 0.5) / 32.0).clamp(0.0, 1.0) * 255.0) as u8, (id * 255.0) as u8, if d < l.gap * 0.5 { 0 } else { 255 }, 255]
            }).collect::<Vec<u8>>()).concat();
            let mut b = Tex::new(n as u32, n as u32, false);
            b.px = px4;
            stage(ctx).texs.insert(format!("{id}.brick"), std::sync::Arc::new(b));
        }
        let mut own = a.clone();
        own.as_object_mut().map(|m| m.remove("id"));
        if let Some(m) = stage(ctx).mats.get_mut(&id) {
            m.recipe = Some(own.to_string());
        }
        Ok(json!({"id": id, "tile": tile, "size": [n, n], "faint": faint, "lift": lift, "rough": n < whole}))
    })
    .arg("id", "string", "材质名(也是四张贴图名的开头)")
    .arg("layers", "{shape: string, size: number | number[], color?: string | string[], mix?: number, bump?: number, rough?: number, metal?: number, amount?: number, gap?: number, shift?: number, twill?: number, vary?: number, turn?: number, seed?: number}[]", "从下往上叠:noise 云状(给 [宽, 高] 就拉长)、fiber [宽, 长] 拉长的丝、weave 一股多宽(twill 2 = 2×2 斜纹,负的反向)、grid [宽, 高] 格子、grain [小, 大] 颗粒、crack 裂块多大;color 盖上去的颜色(几种 = 随机挑),mix 盖多少,bump 鼓多高,amount 占几成,gap 缝多宽,shift 隔行错几成,vary 块与块深浅差多少,turn 转几度")
    .opt("over", "string", "无", "叠在这种材质上面(真贴图也行;铺多大照它的)")
    .opt("color", "string | [number, number, number]", "中灰", "底色;给了 over 就是给它染色")
    .opt("plain", "boolean", "false", "底色留白:贴图只记明暗,颜色之后用 mat.tint 给,几种颜色共用一套图")
    .opt("bricks", "boolean", "false", "另存一张图记下离砖边多远(磨棱用)")
    .opt("rough", "number", "0.6", "底子的粗糙")
    .opt("metal", "number", "0", "底子是不是金属")
    .opt("tile", "number", "按最大的形状定", "一张图铺多少米")
    .opt("near", "number", "0", "最近离多少米看:贴图按这个距离够清楚来铺;0 = 不管")
    .opt("reach", "number", "0", "用它的东西最长多少米:大面积的图铺大些,不容易看出重复")
    .opt("size", "number", "2048", "贴图边长至多多少像素(够细就用小的)")
    .opt("seed", "number", "1", "随机种子")
    .ret("{id: string, tile: [number, number], size: [number, number], faint: {layer: number, shape: string, finest_mm: number, tile_m: number, because: number, because_shape: string}[], lift: number, rough: boolean}")
    .example(r##"{"id": "mat", "color": "#c9a56a", "layers": [{"shape": "weave", "size": 9, "bump": 1.6, "color": "#7c5a2c"}]}"##);

    reg.command("mat.tint", "照材质 from 另做一份:贴图共用,只换底色或者不透明度", |ctx, a| {
        let st = stage(ctx);
        let (name, from) = (args::s(a, "name", ""), args::s(a, "from", ""));
        let (c, lift) = (args::color(a, "color", [0.5, 0.5, 0.5, 1.0])?, args::f(a, "lift", 1.0));
        let mut m = st.mat(from);
        if let [r, g, b] = args::floats(a, "times")[..] {
            m.base = [m.base[0] * r, m.base[1] * g, m.base[2] * b, m.base[3]].map(|x| x.min(1.0));
            let rough = m.num("surf.rough");
            m.put("surf.rough", (rough + args::f(a, "rough", 0.0)).clamp(0.03, 1.0));
            m.recipe = m.recipe.map(|r| format!("{r}{}{}", a["times"], a["rough"]));
        } else if a["alpha"].is_null() {
            m.base = [c[0] * lift, c[1] * lift, c[2] * lift, 1.0].map(|x| x.min(1.0));
            m.recipe = m.recipe.map(|r| format!("{r}{}", a["color"]));
        } else {
            (m.base[3], m.alpha) = (args::f(a, "alpha", 1.0).clamp(0.0, 1.0), crate::stage::Alpha::Blend);
        }
        let tile = st.tiles.get(from).copied();
        st.mats.insert(name.to_string(), m);
        if let Some(t) = tile {
            st.tiles.insert(name.to_string(), t);
        }
        Ok(json!({"name": name}))
    })
    .open()
    .inner();
}
