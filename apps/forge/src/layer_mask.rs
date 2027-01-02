use crate::args;
use crate::rims::Rims;
use crate::stage::{Stage, Tex};
use crate::tnoise::sm;
use engine_api::{ApiError, Value};
use engine_core_mesh::noise;
use engine_core_mesh::v::*;
use std::sync::Arc;

pub struct Mask {
    pub kind: u8,
    pub lo: f32,
    pub hi: f32,
    pub scale: V3,
    pub seed: u32,
    pub tex: Option<Arc<Tex>>,
    pub invert: bool,
    pub amount: f32,
    pub grid: Option<crate::stone::Joints>,
    pub step: f32,
}

#[derive(Clone, Copy)]
pub struct At<'a> {
    pub p: V3,
    pub n: V3,
    pub uv: V2,
    pub cav: f32,
    pub edge: f32,
    pub ao: f32,
    pub rims: [Option<&'a Rims>; 2],
    pub low: f32,
    pub way: Option<(V3, V3)>,
    pub wet: crate::drip::Wet,
    pub spot: V3,
    pub h: Option<f32>,
    pub brick: Option<[f32; 3]>,
}

impl At<'_> {
    fn close(&self, k: usize) -> f32 {
        self.rims[k].map_or(1e9, |r| r.near(self.p))
    }
}

const MASKS: &[&str] = &["noise", "cells", "up", "height", "cavity", "edge", "ao", "streaks", "tex", "down", "seams", "plates", "rim", "crease", "low", "trail", "foot", "hole", "chip"];

pub fn masks(st: &Stage, v: &Value) -> Result<Vec<Mask>, ApiError> {
    let one = [v.clone()];
    let list: &[Value] = match v { Value::Null => &[], Value::Array(l) => l, _ => &one };
    list.iter().map(|x| {
        let name = args::s(x, "kind", "noise");
        let kind = MASKS.iter().position(|k| *k == name).ok_or_else(|| args::bad("mask", format!("kind must be {}", MASKS.join("、")), x))? as u8;
        let d = match name { "up" => (0.4, 0.8), "down" => (0.2, 0.7), "cavity" => (0.08, 0.4), "edge" => (0.08, 0.4), "ao" => (0.75, 0.35), "height" => (0.0, 1.0), "tex" | "seams" => (0.0, 1.0), "plates" => (0.3, 0.9), _ => (0.45, 0.6) };
        let s = args::v3(x, "scale", [if name == "streaks" { 3.0 } else { 1.0 }; 3])?;
        let grid = if name == "seams" || name == "plates" {
            let course = args::pos(x, "course", 1.0)?;
            let c = args::floats(x, "around");
            Some(crate::stone::Joints { course, block: args::pos(x, "block", course * 1.4)?, vary: args::f(x, "vary", 0.35).clamp(0.0, 0.9), width: args::pos(x, "width", course * 0.02)?, depth: 0.0, uneven: 0.0, detail: 1.0, base: args::f(x, "base", 0.0), around: (c.len() == 2).then(|| [c[0], c[1]]), seed: args::u(x, "seed", 1), limit: 0, tint: 0.0 })
        } else { None };
        Ok(Mask { grid, step: 0.0, kind, lo: args::f(x, "lo", d.0), hi: args::f(x, "hi", d.1), scale: if name == "streaks" && x["scale"].is_number() | x["scale"].is_null() { [s[0], s[1] * 0.06, s[2]] } else { s }, seed: args::u(x, "seed", 1), tex: if name == "tex" { Some(st.texs.get(args::s(x, "tex", "")).cloned().ok_or_else(|| args::bad("mask", "tex must be the name of a texture", x))?) } else { None }, invert: args::b(x, "invert", false), amount: args::f(x, "amount", 1.0).clamp(0.0, 1.0) })
    }).collect()
}

impl Mask {
    fn cloud(&self, q: V3, wide: f32, most: u32, seed: u32) -> f32 {
        let many = if self.step > 0.0 { ((wide / self.step).max(1.0).log2().ceil() as u32 + 1).clamp(2, most) } else { most };
        noise::fbm(q, many, 2.0, 0.55, seed)
    }

    pub fn at(&self, a: &At) -> f32 {
        let q = [a.spot[0] * self.scale[0], a.spot[1] * self.scale[1], a.spot[2] * self.scale[2]];
        let x = match self.kind {
            0 | 7 => 0.5 + 0.7 * self.cloud(q, 1.0 / self.scale[0].max(self.scale[1]).max(1e-6), 6, self.seed),
            1 => noise::cells(q, self.seed).2,
            2 => a.n[1],
            9 => -a.n[1],
            3 => a.p[1],
            4 => a.cav,
            5 => a.edge,
            6 => a.ao,
            10 => self.grid.as_ref().map_or(0.0, |g| 1.0 - (crate::stone::joint(a.p, a.n, g).0.max(0.0) / g.width).min(1.0)),
            12 => a.close(0),
            13 => a.close(1),
            14 => a.low,
            15 => return a.wet.k,
            16 if a.spot[1] > self.hi * 1.5 => a.spot[1],
            16 => a.spot[1] + self.hi * 0.55 * self.cloud(mul(a.spot, 1.8 / self.hi), self.hi / 1.8, 5, self.seed),
            18 => return self.chip(a),
            17 => return match a.h.map_or(0.0, |h| sm(0.42, 0.12, h)) { k if k > 0.99 => 1.0, k => k.max(sm(self.lo, self.hi, a.close(1))) },
            11 => self.grid.as_ref().map_or(0.0, |g| crate::stone::joint(a.p, a.n, g).1),
            _ => self.tex.as_ref().map_or(0.0, |t| crate::scene::sample(t, a.uv)[0]),
        };
        let mut k = if self.kind == 16 { sm(self.hi, self.hi * 0.35, x) } else if (self.hi - self.lo).abs() < 1e-6 { (x > self.lo) as u8 as f32 } else { sm(self.lo, self.hi, x) };
        if self.kind == 7 {
            k *= sm(0.75, 0.3, a.n[1].abs());
        }
        if self.invert {
            k = 1.0 - k;
        }
        1.0 - self.amount * (1.0 - k)
    }
}

impl Mask {
    fn chip(&self, a: &At) -> f32 {
        let (w, some) = (self.hi, self.lo);
        if some >= 0.999 && a.brick.is_none() {
            return sm(w, w * 0.6, a.close(0));
        }
        let cloud = |s: f32, seed: u32| 0.5 + 0.7 * self.cloud(mul(a.spot, 1.0 / (w * s)), w * s, 4, self.seed + seed);
        let far = a.brick.map_or_else(|| a.close(0), |b| if b[2] < 0.5 { 1e9 } else { b[0] * 0.032 });
        if far > w * 1.5 {
            return 0.0;
        }
        let much = some * a.brick.map_or(1.0, |_| 0.35 + 0.85 * engine_core_base::fm::expf(-(a.rims[0].map_or(1e9, |r| r.soft(a.p)) / 0.2).powi(2)));
        let luck = a.brick.map_or_else(|| cloud(9.0, 0), |b| 0.5 * b[1] + 0.5 * cloud(9.0, 0));
        let on = sm(1.0 - much - 0.12, 1.0 - much + 0.16, luck);
        if on < 0.01 {
            return 0.0;
        }
        let bite = ((0.68 * cloud(3.2, 40) + 0.32 * cloud(0.8, 41) - 0.44) / 0.34).clamp(0.0, 1.0);
        let wide = w * 1.9 * on * bite;
        if wide < w * 0.05 { 0.0 } else { sm(wide, wide * 0.5, far) }
    }
}
