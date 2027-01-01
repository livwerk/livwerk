mod back;
mod brush;
mod cel;
mod edge;
mod gbuf;
mod paint;
pub mod post;
mod tone;

use crate::args;
use crate::stage::Tex;
use engine_api::{Value, json};
use engine_core_mesh::v::*;
use engine_core_trace::{Scene, Setup};

pub struct View<'a> {
    pub sc: &'a Scene,
    pub set: &'a Setup,
    pub floor: u32,
    pub size: (u32, u32),
    pub seed: u32,
}

pub fn flat(style: &Value) -> bool {
    matches!(args::s(&style["shade"], "model", "trace"), "cel" | "paint")
}

pub fn draw(v: &View, style: &Value) -> (Vec<V3>, Value) {
    let (w, h) = v.size;
    let paint = args::s(&style["shade"], "model", "cel") == "paint";
    let wide = dist(v.sc.lo, v.sc.hi) * 0.5;
    let shadow = &style["shadow"];
    let most = w as u64 * h as u64 * 9 * size_of::<gbuf::Dot>() as u64;
    let aa = args::u(&style["shade"], "aa", if !paint && most < 900 << 20 { 3 } else { 2 }).clamp(1, 4);
    let want = gbuf::Want {
        aa,
        tones: args::u(&style["shade"], "tones", if paint { 5 } else { 3 }).min(8) as usize,
        wide: args::f(&style["shade"], "simplify", if paint { 3.0 } else { 5.0 }).max(0.5),
        soft: args::f(shadow, "spread", if paint { 0.09 } else { 0.0 }).clamp(0.0, 1.0),
        rays: args::u(shadow, "rays", 16).min(256),
        reach: wide * args::f(shadow, "reach", if paint { 0.3 } else { 0.1 }),
        floor: v.floor,
        seed: v.seed,
    };
    let film = gbuf::shoot(v.sc, v.set, w, h, &want);
    crate::voice::lap("style: scene");
    let mid = mul(add(v.sc.lo, v.sc.hi), 0.5);
    let mut c = if paint {
        paint::draw(&film, style, v.floor, v.seed)
    } else {
        let fine = cel::draw(&film, style, &back::Back::of(style, &film, (mid, wide), v.seed), v.floor, v.seed);
        shrink(&fine, film.w, film.h, film.aa)
    };
    crate::voice::lap("style: shading");
    let told = after(&mut c, w as usize, style, v.seed);
    (c, told)
}

pub fn after(c: &mut [V3], w: usize, style: &Value, seed: u32) -> Value {
    for p in style["post"].as_array().into_iter().flatten() {
        post::run(c, w, p, seed);
    }
    json!([])
}

fn shrink(fine: &[V3], w: usize, h: usize, aa: usize) -> Vec<V3> {
    crate::par::rows(h as u32, &|y| (0..w).map(|x| {
        let s = (0..aa * aa).fold([0f32; 3], |s, k| add(s, fine[(y as usize * aa + k / aa) * w * aa + x * aa + k % aa].map(|v| v.clamp(0.0, 1.0))));
        mul(s, 1.0 / (aa * aa) as f32)
    }).collect::<Vec<V3>>()).concat()
}

pub fn picture(c: &[V3], w: u32, h: u32) -> Tex {
    let mut img = Tex::new(w, h, true);
    for (px, c) in img.px.chunks_exact_mut(4).zip(c) {
        px.copy_from_slice(&[crate::color::to_byte(c[0]), crate::color::to_byte(c[1]), crate::color::to_byte(c[2]), 255]);
    }
    img
}
