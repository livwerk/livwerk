use crate::args;
use crate::stage::{Stage, Tex};
use crate::stock_slab::Rock as Slab;
use crate::tnoise::sm;
use engine_api::{ApiError, Value, json};
use engine_core_base::fm;
use engine_core_mesh::noise::{hash3, perlin};
use engine_core_mesh::v::*;
use std::sync::Arc;

pub struct Spec {
    pub seed: u32,
    pub color: V3,
    pub dark: V3,
    pub pale: V3,
    pub rust: V3,
    pub lie: V3,
    pub grain: f32,
    pub black: f32,
    pub white: f32,
    pub spot: f32,
    pub spots: f32,
    pub flow: f32,
    pub band: f32,
    pub layer: f32,
    pub cloud: f32,
    pub stain: f32,
    pub split: f32,
    pub worn: f32,
}

pub struct Rock {
    pub spec: Spec,
    axes: [V3; 3],
}

struct Near {
    id: u32,
    d: f32,
    to: V3,
}

fn roll(id: u32, k: u32) -> f32 {
    let x = (id ^ k.wrapping_mul(0x9e37_79b9)).wrapping_mul(0x85eb_ca6b);
    let x = (x ^ (x >> 13)).wrapping_mul(0xc2b2_ae35);
    ((x ^ (x >> 16)) >> 8) as f32 / 16_777_216.0
}

fn near(q: V3, seed: u32) -> Near {
    let g = q.map(|x| x.floor() as i32);
    let mut best = Near { id: 0, d: f32::MAX, to: [0.0; 3] };
    for k in 0..27 {
        let j = [g[0] + k % 3 - 1, g[1] + k / 3 % 3 - 1, g[2] + k / 9 - 1];
        let h = hash3(j[0], j[1], j[2], seed);
        let to = [0, 1, 2].map(|i| q[i] - j[i] as f32 - 0.08 - 0.84 * ((h >> (10 * i)) & 1023) as f32 / 1023.0);
        let d = dot(to, to);
        if d < best.d {
            best = Near { id: h, d, to };
        }
    }
    best
}

fn scoop(q: V3, seed: u32) -> f32 {
    let g = q.map(|x| x.floor() as i32);
    let mut low = f32::MAX;
    for k in 0..27 {
        let j = [g[0] + k % 3 - 1, g[1] + k / 3 % 3 - 1, g[2] + k / 9 - 1];
        let h = hash3(j[0], j[1], j[2], seed);
        let d = [0, 1, 2].map(|i| q[i] - j[i] as f32 - 0.08 - 0.84 * ((h >> (10 * i)) & 1023) as f32 / 1023.0);
        let tip = [roll(h, 1) - 0.5, roll(h, 2) - 0.5, roll(h, 3) - 0.5];
        low = low.min(0.5 * roll(h, 4) + 1.2 * dot(tip, d) + 0.85 * dot(d, d));
    }
    low
}

pub fn read(a: &Value) -> Result<Spec, ApiError> {
    let c = |k: &str, d: V3| args::color(a, k, [d[0], d[1], d[2], 1.0]).map(|c| [c[0], c[1], c[2]]);
    let f = |k: &str, d: f32| args::f(a, k, d);
    Ok(Spec { seed: args::u(a, "seed", 1), color: c("color", [0.3; 3])?, dark: c("dark", [0.04; 3])?, pale: c("pale", [0.6; 3])?, rust: c("rust", [0.3, 0.15, 0.06])?, lie: args::v3(a, "lie", Y)?, grain: f("grain", 2.0).max(0.05), black: f("black", 0.15), white: f("white", 0.2), spot: f("spot", 6.0).max(0.3), spots: f("spots", 0.0), flow: f("flow", 0.0).max(0.0), band: f("band", 20.0).max(0.5), layer: f("layer", 0.0), cloud: f("cloud", 0.4), stain: f("stain", 0.0), split: f("split", 0.0).max(0.0), worn: f("worn", 0.0).clamp(0.0, 1.0) })
}

impl Rock {
    pub fn new(spec: Spec) -> Rock {
        let n = norm_or(spec.lie, Y);
        let u = norm_or(sub(X, mul(n, dot(X, n))), Z);
        Rock { axes: [u, cross(n, u), n], spec }
    }

    fn crystal(&self, q: V3) -> (V3, f32) {
        let sp = &self.spec;
        let s = sp.seed;
        let p = [q[0] / sp.grain, q[1] / sp.grain, q[2] * (1.0 + sp.flow) / sp.grain];
        let bend = [0, 1, 2].map(|k| 0.62 * perlin(add(mul(p, 0.8), [k as f32 * 17.3, 3.1, 0.0]), s + k) + 0.3 * perlin(add(mul(p, 2.3), [k as f32 * 9.7, 1.7, 0.0]), s + 3 + k));
        let w = add(p, bend);
        let clump = perlin(mul(p, 0.17), s + 6) + 0.6 * perlin(mul(p, 0.43), s + 7);
        let mut c = near(w, s + 10);
        if roll(c.id, 1) < 0.55 {
            c = near(mul(w, 2.2), s + 11);
        }
        let (kind, own) = (roll(c.id, 2), roll(c.id, 3));
        let black = sp.black * (1.0 + 1.9 * clump).max(0.05);
        let white = sp.white * (1.0 - 1.1 * clump).max(0.1);
        if kind < black {
            (mul(sp.dark, 0.6 + 0.9 * own), -0.5)
        } else if kind > 1.0 - white {
            (mul(sp.pale, 0.72 + 0.4 * own), 0.35)
        } else {
            (mul(sp.color, fm::expf(0.62 * (own - 0.5))), 0.5 * (own - 0.5))
        }
    }

    fn big(&self, q: V3) -> Option<(V3, f32)> {
        let sp = &self.spec;
        let cell = sp.spot * 2.1;
        let c = near(mul(q, 1.0 / cell), sp.seed + 20);
        if roll(c.id, 1) > sp.spots {
            return None;
        }
        let e = norm_or([roll(c.id, 2) - 0.5, roll(c.id, 3) - 0.5, roll(c.id, 4) - 0.5], X);
        let f = norm_or(cross(e, [0.3, 0.8, 0.5]), Y);
        let (d, long) = (mul(c.to, cell), sp.spot * (0.18 + 0.42 * roll(c.id, 5)));
        let d = add(d, [0, 1, 2].map(|k| 0.16 * long * perlin(add(mul(q, 1.6 / long), [k as f32 * 7.0, 0.0, 0.0]), sp.seed + 21)));
        let x = [dot(d, e) / long, dot(d, f) / (long * 0.62), dot(d, cross(e, f)) / (long * 0.5)];
        let far = x.iter().fold(0f32, |m, v| m.max(v.abs())) * 0.6 + 0.4 * len(x);
        (far < 1.0).then(|| (mul(sp.pale, (0.86 + 0.28 * roll(c.id, 6)) * (1.0 - 0.18 * sm(0.72, 1.0, far)) * (1.0 + 0.1 * perlin(mul(q, 3.0 / long), sp.seed + 22))), 0.6))
    }

    fn grains(&self, q: V3) -> (V3, f32) {
        if self.spec.spots > 0.0 && let Some(x) = self.big(q) {
            return x;
        }
        self.crystal(q)
    }

    fn face(&self, p: V3, mm: f32) -> (f32, f32) {
        let sp = &self.spec;
        let (s, size) = (sp.seed + 40, 26.0 + 3.0 * sp.split);
        let q = [p[0] / size, p[1] / size, p[2] * (1.0 + 1.1 * sp.layer.min(1.0)) / size];
        let q = add(q, [0, 1, 2].map(|k| 0.16 * perlin(add(mul(q, 1.1), [k as f32 * 5.0, 0.0, 0.0]), s + k as u32) + 0.05 * perlin(add(mul(q, 5.0), [k as f32 * 5.0, 2.0, 0.0]), s + 3 + k as u32)));
        let seen = |f: f32| (size / f / (4.0 * mm)).min(1.0);
        let calm = 1.0 - 0.6 * sp.worn;
        let torn = 0.3 + 0.9 * sm(-0.22, 0.3, perlin(mul(q, 0.8), s + 6) + 0.5 * perlin(mul(q, 2.1), s + 7));
        let mid = scoop(mul(q, 2.6), s + 9) - 0.42;
        let small = (scoop(mul(q, 7.0), s + 10) - 0.42) * seen(7.0);
        let tiny = (scoop(mul(q, 17.0), s + 11) - 0.42) * seen(17.0);
        let fine = 0.4 * mid + 0.17 * small + 0.07 * calm * tiny;
        (0.7 * perlin(mul(q, 0.5), s + 4) + 1.05 * scoop(mul(q, 0.9), s + 8) + fine * torn + calm * 0.05 * perlin(mul(q, 40.0), s + 12) * seen(40.0), fine * torn)
    }

    pub fn at(&self, q: V3, face: V3, px: f32) -> (V3, f32, f32) {
        let (c, tone, lift, rough) = self.bare(q, face, px);
        (mul(c, fm::expf(tone)).map(|x| x.clamp(0.0, 1.0)), lift, rough)
    }

    fn bare(&self, q: V3, face: V3, px: f32) -> (V3, f32, f32, f32) {
        let sp = &self.spec;
        let (s, mm) = (sp.seed + 60, px * 1000.0);
        let at = |q: V3| self.axes.map(|a| dot(q, a) * 1000.0);
        let p = at(q);
        let small = if sp.spots > 0.0 { sp.grain.min(sp.spot * 0.4) } else { sp.grain };
        let n = ((2.4 * mm / small).ceil() as usize).clamp(1, 4);
        let u = norm_or(cross(face, if face[1].abs() > 0.9 { X } else { Y }), X);
        let v = cross(face, u);
        let (mut c, mut lift) = ([0f32; 3], 0f32);
        for k in 0..n * n {
            let g = [(k % n) as f32 + 0.5, (k / n) as f32 + 0.5].map(|x| (x / n as f32 - 0.5) * px);
            let (a, b) = self.grains(at(madd(madd(q, u, g[0]), v, g[1])));
            c = add(c, a);
            lift += b;
        }
        let share = 1.0 / (n * n) as f32;
        c = mul(c, share);
        let mut lift = lift * share * sp.grain.min(4.0) * 0.00007 * (1.0 - 0.6 * sp.worn);
        let cloud = 0.62 * perlin(mul(p, 1.0 / 130.0), s) + 0.4 * perlin(mul(p, 1.0 / 42.0), s + 1) + 0.26 * perlin(mul(p, 1.0 / 13.0), s + 2);
        let blot = |a: f32, k: u32| perlin(mul(p, 1.0 / a), s + k) + 0.55 * perlin(mul(p, 3.6 / a), s + k + 1) + 0.35 * perlin(mul(p, 12.0 / a), s + k + 2);
        let mut tone = sp.cloud * (1.1 * cloud - 0.5 * sm(0.3, 0.8, blot(64.0, 3)) + 0.6 * sm(0.3, 0.7, blot(38.0, 6)));
        if sp.layer > 0.0 {
            let h = p[2] / sp.band + 0.9 * perlin([p[0] / sp.band / 9.0, p[1] / sp.band / 9.0, p[2] / sp.band / 4.0], s + 10);
            let run = |f: f32, k: u32| perlin([p[0] * f / sp.band / 24.0, p[1] * f / sp.band / 24.0, h * f], s + k);
            tone += sp.layer * (0.95 * run(1.0, 11) + 0.6 * run(2.7, 12) + 0.4 * run(7.0, 13) * (sp.band / 7.0 / mm.max(sp.band / 7.0)));
            lift += 0.00025 * sp.layer * run(2.7, 12) * (1.0 - sp.worn);
        }
        if sp.stain > 0.0 {
            let k = sp.stain * sm(-0.15, 0.55, 0.9 * perlin(mul(p, 1.0 / 150.0), s + 15) + 0.6 * blot(46.0, 16));
            let light = |c: V3| 0.3 * c[0] + 0.6 * c[1] + 0.1 * c[2];
            c = lerp(c, mul(sp.rust, (light(c) / light(sp.rust).max(1e-3)).min(2.5)), k.clamp(0.0, 0.9));
            tone -= 0.18 * k;
        }
        let mut rough = 0.05 * cloud;
        if sp.split > 0.0 {
            let (tall, fine) = self.face(p, mm);
            lift += sp.split * 0.001 * tall * 0.5;
            tone += (0.9 * fine).clamp(-0.22, 0.2) * (sp.split / 6.0).min(1.0);
        }
        if sp.worn > 0.0 {
            let hit = sm(0.35, 0.75, blot(9.0, 20)) * sp.worn;
            tone += 0.1 * hit;
            rough -= 0.12 * sp.worn;
        }
        (c, tone, lift, rough)
    }

    fn round(&self, m: V2, size: V2, px: f32, at: &dyn Fn(V2) -> V3) -> (V3, f32, f32) {
        let band = size.map(|x| x * 0.3);
        let over = [0, 1].map(|k| ((m[k] - size[k] + band[k]) / band[k]).max(0.0));
        let ways = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)];
        let part = |k: usize, back: f32, t: f32| (if back > 0.5 { t } else { 1.0 - t }) * (if back > 0.5 && over[k] <= 0.0 { 0.0 } else { 1.0 });
        let torn = [0, 1].map(|k| over[k] + if over[k] > 0.0 { 0.4 * over[k].min(1.0 - over[k]) * perlin([m[0] * 160.0, m[1] * 160.0, k as f32 * 9.0], self.spec.seed + 90) * 2.0 } else { 0.0 });
        let (mut c, mut tone, mut lift, mut rough) = (self.spec.color, 0.0, 0.0, 0.0);
        for (a, b) in ways {
            let w = part(0, a, sm(0.0, 1.0, over[0])) * part(1, b, sm(0.0, 1.0, over[1]));
            if w <= 0.0 {
                continue;
            }
            let r = self.bare(at([m[0] - a * size[0], m[1] - b * size[1]]), Z, px);
            if (torn[0] > 0.5) == (a > 0.5) && (torn[1] > 0.5) == (b > 0.5) {
                c = r.0;
            }
            (tone, lift, rough) = (tone + r.1 * w, lift + r.2 * w, rough + r.3 * w);
        }
        (mul(c, fm::expf(tone)).map(|x| x.clamp(0.0, 1.0)), lift, rough)
    }
}

fn seamless(rock: &Slab, m: V2, size: V2, px: f32, at: &dyn Fn(V2) -> V3) -> (V3, f32, f32) {
    if let Slab::Grain(r) = rock {
        return r.round(m, size, px, at);
    }
    let over = [0, 1].map(|k| sm(0.7 * size[k], size[k], m[k]));
    (0..4).map(|n| ((n & 1) as f32, (n >> 1) as f32)).fold(([0.0; 3], 0.0, 0.0), |s, (a, b)| {
        let w = (a * over[0] + (1.0 - a) * (1.0 - over[0])) * (b * over[1] + (1.0 - b) * (1.0 - over[1]));
        if w <= 0.0 {
            return s;
        }
        let r = rock.at(at([m[0] - a * size[0], m[1] - b * size[1]]), Z, px);
        (madd(s.0, r.0, w), s.1 + r.1 * w, s.2 + r.2 * w)
    })
}

struct Cell {
    at: V2,
    size: V2,
    of: usize,
    from: V3,
    turn: f32,
    edge: f32,
}

fn blur(src: &[f32], size: [usize; 2], r: usize, wrap: bool) -> Vec<f32> {
    let [w, h] = size;
    let mut mid = vec![0f32; src.len()];
    let mut out = vec![0f32; src.len()];
    let sweep = |src: &[f32], out: &mut [f32], n: usize, many: usize, step: usize, line: usize| {
        for q in 0..many {
            let at = |i: i64| src[q * line + (if wrap { i.rem_euclid(n as i64) } else { i.clamp(0, n as i64 - 1) } as usize) * step];
            let r = r as i64;
            let mut sum: f32 = (-r..=r).map(at).sum();
            for i in 0..n as i64 {
                out[q * line + i as usize * step] = sum / (2 * r + 1) as f32;
                sum += at(i + r + 1) - at(i - r);
            }
        }
    };
    sweep(src, &mut mid, w, h, 1, w);
    sweep(&mid, &mut out, h, w, w, 1);
    out
}

fn dents(lift: &[f32], size: [usize; 2], px: f32, deep: f32, wrap: bool) -> Vec<f32> {
    let mut sum = vec![0f32; lift.len()];
    let grow = (deep / 0.02).max(1.0);
    for (reach, share) in [(0.0022f32, 0.9f32), (0.007, 0.9), (0.022, 0.4)] {
        let r = ((reach * grow / px).round() as usize).max(1);
        let soft = blur(&blur(lift, size, r, wrap), size, r, wrap);
        let scale = share / (deep * 0.42 * (reach / 0.022).powf(0.6));
        sum.iter_mut().zip(lift.iter().zip(&soft)).for_each(|(s, (a, b))| *s += ((a - b) * scale).clamp(-0.6, 0.0));
    }
    sum.into_iter().map(|x| fm::expf(0.55 * x.clamp(-1.2, 0.0) + 0.12)).collect()
}

pub fn faces(st: &mut Stage, a: &Value) -> Result<Value, ApiError> {
    let id = args::s(a, "id", "").to_string();
    let rocks = a["rocks"].as_array().into_iter().flatten().map(crate::stock_slab::stone).collect::<Result<Vec<_>, _>>()?;
    let two = |a: &Value, k: &str| { let v = args::floats(a, k); [0, 1].map(|i| v.get(i).copied().unwrap_or(0.0)) };
    let (size, smooth, tiled) = (two(a, "size"), args::f(a, "rough", 0.8), args::b(a, "tiled", false));
    let cells = a["cells"].as_array().into_iter().flatten().map(|c| Ok(Cell { at: two(c, "at"), size: two(c, "size"), of: args::u(c, "of", 0) as usize, from: args::v3(c, "from", [0.0; 3])?, turn: args::f(c, "turn", 0.0).to_radians(), edge: args::f(c, "edge", 0.0) * 0.001 })).collect::<Result<Vec<_>, ApiError>>()?;
    if rocks.is_empty() || cells.iter().any(|c| c.of >= rocks.len()) {
        return Err(ApiError::bad_args("faces must name a stone for every face"));
    }
    let wide = args::u(a, "wide", 2048).clamp(64, 8192);
    let px = size[0] / wide as f32;
    let high = ((size[1] / px).round() as u32).clamp(4, 8192).next_multiple_of(4 * (wide / 256).next_power_of_two().max(1));
    let py = size[1] / high as f32;
    let mut out = [Tex::new(wide, high, true), Tex::new(wide, high, false), Tex::new(wide, high, false)];
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    let fill = rocks[0].color().map(crate::color::to_byte);
    out[0].px.chunks_exact_mut(4).for_each(|p| p.copy_from_slice(&[fill[0], fill[1], fill[2], 255]));
    out[1].px.chunks_exact_mut(4).for_each(|p| p.copy_from_slice(&[128, 128, 255, 255]));
    out[2].px.chunks_exact_mut(4).for_each(|p| p.copy_from_slice(&[b(smooth), 128, 255, 0]));
    for (nth, c) in cells.iter().enumerate() {
        let lo = [(c.at[0] / px).round() as u32, (c.at[1] / py).round() as u32];
        let hi = [(((c.at[0] + c.size[0]) / px).round() as u32).min(wide), (((c.at[1] + c.size[1]) / py).round() as u32).min(high)];
        if hi[0] <= lo[0] || hi[1] <= lo[1] {
            continue;
        }
        let ([w, h], (sn, cs), k) = ([hi[0] - lo[0], hi[1] - lo[1]], (fm::sinf(c.turn), fm::cosf(c.turn)), nth as f32 * 3.7);
        let rows = crate::par::rows(h, &|y| (0..w).map(|x| {
            let m = [(x as f32 + 0.5) * px, c.size[1] - (y as f32 + 0.5) * py];
            let at = |m: V2| { let d = [m[0] - c.size[0] * 0.5, m[1] - c.size[1] * 0.5]; add(c.from, [d[0] * cs - d[1] * sn, d[0] * sn + d[1] * cs, 0.0]) };
            let (col, mut lift, rough) = if tiled { seamless(&rocks[c.of], m, c.size, px, &at) } else { rocks[c.of].at(at(m), Z, px) };
            let mut tone = 1.0;
            if c.edge > 0.0 && !tiled {
                let sides = [(m[0], m[1], 0.0f32), (c.size[0] - m[0], m[1], 1.0), (m[1], m[0], 2.0), (c.size[1] - m[1], m[0], 3.0)];
                for (d, along, side) in sides {
                    let n = |f: f32, z: f32| perlin([along * f, side * 7.3 + k + d * f * 0.7, z + d * f * 0.4], 400);
                    let reach = c.edge * (0.7 + 1.4 * n(9.0, 0.0) + 0.8 * n(40.0, 1.0) + 1.5 * sm(0.3, 0.5, n(17.0, 2.0))).max(0.25);
                    let t = (1.0 - d / reach).max(0.0);
                    lift -= c.edge * 0.55 * t * t * (1.0 + 0.5 * n(130.0, 3.0));
                    tone *= 1.0 + 0.1 * sm(0.0, 0.3, t) - 0.13 * sm(0.5, 1.0, t);
                }
            }
            (mul(col, tone), lift, rough)
        }).collect::<Vec<_>>());
        let sky = if c.edge > 0.0 && (!tiled || c.edge > 0.05) { 0.85 * match &*rocks[c.of] { Slab::Grain(r) => 1.0 - r.spec.worn, _ => 0.0 } } else { 0.0 };
        let hollow = if c.edge > 0.0 { dents(&rows.iter().flatten().map(|r| r.1).collect::<Vec<_>>(), [w as usize, h as usize], px, c.edge, tiled) } else { Vec::new() };
        let get = |x: u32, y: u32| if tiled { rows[(y % h) as usize][(x % w) as usize].1 } else { rows[y.min(h - 1) as usize][x.min(w - 1) as usize].1 };
        let before = |x: u32, n: u32| if tiled { (x + n - 1) % n } else { x.saturating_sub(1) };
        for y in 0..h {
            for x in 0..w {
                let (col, lift, rough) = rows[y as usize][x as usize];
                let e = norm([(-(get(x + 1, y) - get(before(x, w), y)) / (2.0 * px)).clamp(-1.8, 1.8), ((get(x, y + 1) - get(x, before(y, h))) / (2.0 * py)).clamp(-1.8, 1.8), 1.0]);
                let shade = hollow.get((y * w + x) as usize).copied().unwrap_or(1.0) * fm::expf(sky * e[1]);
                let (i, j, col) = (lo[0] + x, lo[1] + y, col.map(|c| crate::color::to_byte((c * shade).min(1.0))));
                out[0].put(i, j, [col[0], col[1], col[2], 255]);
                out[1].put(i, j, [b(e[0] * 0.5 + 0.5), b(e[1] * 0.5 + 0.5), b(e[2] * 0.5 + 0.5), 255]);
                out[2].put(i, j, [b(smooth + rough), 128, b(1.0 + (lift / 0.01).clamp(-0.5, 0.0)), 0]);
            }
        }
    }
    let mean = [0, 1, 2].map(|k| out[0].px.chunks_exact(4).map(|p| crate::color::lut()[p[k] as usize] as f64).sum::<f64>() / (wide as f64 * high as f64));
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
