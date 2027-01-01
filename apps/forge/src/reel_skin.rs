use crate::args;
use crate::scene::RScene;
use engine_api::Value;
use engine_core_base::fm;
use engine_core_mesh::v::*;
use engine_core_trace::{Backdrop, Lamp, Mat, Setup};
use std::collections::BTreeMap;
use std::sync::Arc;

pub struct Rows {
    pub from: f32,
    pub fps: f32,
    pub set: BTreeMap<String, Vec<Vec<f32>>>,
}

impl Rows {
    pub fn read(x: &Value) -> Rows {
        let row = |r: &Value| r.as_array().into_iter().flatten().filter_map(|v| v.as_f64().map(|v| v as f32)).collect();
        Rows { from: args::f(x, "from", 0.0), fps: args::f(x, "fps", 24.0).max(1.0), set: x["set"].as_object().into_iter().flatten().map(|(k, l)| (k.clone(), l.as_array().into_iter().flatten().map(row).collect())).collect() }
    }

    pub fn at(&self, k: &str, t: f32) -> Option<Vec<f32>> {
        let l = self.set.get(k).filter(|l| !l.is_empty())?;
        let q = ((t - self.from) * self.fps).clamp(0.0, (l.len() - 1) as f32);
        let i = q as usize;
        let (a, b) = (&l[i], &l[(i + 1).min(l.len() - 1)]);
        Some(a.iter().zip(b).map(|(a, b)| a + (b - a) * (q - i as f32)).collect())
    }

    pub fn one(&self, k: &str, t: f32) -> Option<f32> {
        self.at(k, t)?.first().copied()
    }

    pub fn rgb(&self, k: &str, t: f32) -> Option<V3> {
        self.at(k, t).filter(|v| v.len() == 3).map(|v| [v[0], v[1], v[2]])
    }
}

pub struct Skins(Vec<(Rows, Vec<usize>)>);

impl Skins {
    pub fn new(sc: &mut RScene, ids: &[String], a: &Value) -> Skins {
        let list = a.as_array().into_iter().flatten().map(|x| {
            let who = args::strs(x, "ids");
            let mut own: BTreeMap<u32, u32> = BTreeMap::new();
            for (first, n) in ids.iter().enumerate().filter(|(_, k)| who.contains(k)).map(|(i, _)| sc.spans[i]).collect::<Vec<_>>() {
                for m in &mut Arc::make_mut(&mut sc.soup).mat[first as usize..(first + n) as usize] {
                    let mats = &mut sc.sc.mats;
                    *m = *own.entry(*m).or_insert_with(|| { mats.push(mats[*m as usize].clone()); mats.len() as u32 - 1 });
                }
            }
            (Rows::read(x), own.into_values().map(|m| m as usize).collect())
        }).collect::<Vec<_>>();
        if let Some(b) = sc.sc.blas.first_mut().filter(|_| !list.is_empty()) {
            b.geo = sc.soup.clone();
        }
        Skins(list)
    }

    pub fn idle(&self) -> bool {
        self.0.is_empty()
    }

    pub fn paint(&self, mats: &mut [Mat], t: f32) {
        for (r, own) in &self.0 {
            for m in own.iter().copied() {
                let m = &mut mats[m];
                if let Some(c) = r.rgb("color", t) { m.base = [c[0], c[1], c[2], m.base[3]] }
                if let Some(v) = r.one("rough", t) { m.rough = v }
                if let Some(v) = r.one("metal", t) { m.metal = v }
                if let Some(c) = r.rgb("glow", t) { m.emit_rgb = c }
            }
        }
    }
}

pub struct Lit {
    rows: Vec<(i64, Rows)>,
    was: (Vec<Lamp>, engine_core_trace::Sky, Backdrop),
}

fn turned(to: V3, r: &Rows, t: f32) -> V3 {
    let (yaw, pitch) = (r.one("yaw", t), r.one("pitch", t));
    if yaw.is_none() && pitch.is_none() {
        return to;
    }
    let y = yaw.map_or_else(|| fm::atan2f(to[0], to[2]), f32::to_radians);
    let p = pitch.map_or_else(|| fm::asinf(to[1].clamp(-1.0, 1.0)), f32::to_radians);
    [fm::sinf(y) * fm::cosf(p), fm::sinf(p), fm::cosf(y) * fm::cosf(p)]
}

impl Lit {
    pub fn new(set: &Setup, a: &Value) -> Lit {
        Lit { rows: a.as_array().into_iter().flatten().map(|x| (x["who"].as_i64().unwrap_or(0), Rows::read(x))).collect(), was: (set.lamps.clone(), set.sky.clone(), set.backdrop.clone()) }
    }

    pub fn idle(&self) -> bool {
        self.rows.is_empty()
    }

    pub fn shine(&self, set: &mut Setup, t: f32) {
        for (who, r) in &self.rows {
            let power = r.one("power", t).unwrap_or(1.0).max(0.0);
            let tint = |rgb: V3| {
                let c = match r.rgb("color", t) { Some(c) => mul(c, rgb[0].max(rgb[1]).max(rgb[2])), None => rgb };
                mul(c, power)
            };
            if *who < 0 {
                set.sky.env = self.was.1.env.map(|c| tint(c));
                if let Backdrop::Gradient(a, b) = self.was.2 {
                    set.backdrop = Backdrop::Gradient(tint(a), tint(b));
                }
                if let (Some(e), Some(w)) = (&mut set.sky.map, &self.was.1.map) {
                    Arc::make_mut(e).power = w.power * power;
                }
                continue;
            }
            let (Some(l), Some(now)) = (self.was.0.get(*who as usize), set.lamps.get_mut(*who as usize)) else { continue };
            *now = l.clone();
            match now {
                Lamp::Dir { to, rgb, .. } => (*to, *rgb) = (turned(*to, r, t), tint(*rgb)),
                Lamp::Local { pos, rgb, axis, .. } => {
                    (*axis, *rgb) = (turned(*axis, r, t), tint(*rgb));
                    if let Some(p) = r.rgb("at", t) { *pos = p }
                }
            }
        }
    }
}
