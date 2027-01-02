mod back;
mod brush;
mod cel;
mod edge;
mod gbuf;
mod paint;
pub mod post;
pub mod reel;
mod shader;
mod tone;

use crate::args;
use crate::stage::Tex;
use engine_api::{Value, json};
use engine_core_mesh::v::*;
use engine_core_trace::reel::{Flat, Look};
use engine_core_trace::{Scene, Setup};

pub struct View<'a> {
    pub sc: &'a Scene,
    pub set: &'a Setup,
    pub floor: u32,
    pub size: (u32, u32),
    pub seed: u32,
    pub time: f32,
    pub at: Option<&'a [Xf]>,
    pub card: Option<&'a crate::gpu::Live>,
}

#[derive(Default)]
pub struct Hand {
    flats: Option<Vec<Option<Flat>>>,
    dots: Vec<gbuf::Dot>,
    drawn: paint::Grip,
}

pub fn flat(style: &Value) -> bool {
    matches!(args::s(&style["shade"], "model", "trace"), "cel" | "paint")
}

pub struct Drawn {
    pub rgb: Vec<V3>,
    pub id: Vec<u32>,
    pub depth: Vec<f32>,
    pub told: Value,
}

pub fn draw(v: &View, style: &Value, hand: &mut Hand) -> Drawn {
    let (w, h) = v.size;
    let paint = args::s(&style["shade"], "model", "cel") == "paint";
    let wide = dist(v.sc.lo, v.sc.hi) * 0.5;
    let shadow = &style["shadow"];
    let most = w as u64 * h as u64 * 9 * size_of::<gbuf::Dot>() as u64;
    let aa = args::u(&style["shade"], "aa", if !paint && most < 900 << 20 { 3 } else { 2 }).clamp(1, 4);
    let tones = args::u(&style["shade"], "tones", if paint { 5 } else { 3 }).min(8) as usize;
    let look = Look {
        aa,
        wide: args::f(&style["shade"], "simplify", if paint { 3.0 } else { 5.0 }).max(0.5),
        soft: args::f(shadow, "spread", if paint { 0.09 } else { 0.0 }).clamp(0.0, 1.0),
        rays: args::u(shadow, "rays", 16).min(256),
        reach: wide * args::f(shadow, "reach", if paint { 0.3 } else { 0.1 }),
        glass: args::f(&style["shade"], "glass", 0.75).clamp(0.0, 1.0),
        seed: v.seed,
        key: gbuf::key(v.set),
        grain: 2.0 * v.set.cam.ortho.unwrap_or(v.set.cam.tan_half) / h as f32,
    };
    let film = gbuf::shoot(v, &gbuf::Want { look, floor: v.floor }, hand.flats.get_or_insert_with(|| gbuf::flats(v.sc, tones)), std::mem::take(&mut hand.dots));
    crate::voice::lap("style: scene");
    let mid = mul(add(v.sc.lo, v.sc.hi), 0.5);
    let mut c = if paint {
        paint::draw(&film, style, v.floor, v.seed, v.at, &mut hand.drawn)
    } else {
        let fine = cel::draw(&film, style, &back::Back::of(style, &film, (mid, wide), v.seed), v.floor, v.seed);
        shrink(&fine, film.w, film.h, film.aa)
    };
    crate::voice::lap("style: shading");
    let told = after(&mut c, w as usize, style, (v.seed, v.time), Some(&film));
    let (id, depth) = (0..film.w * film.h).map(|i| { let d = &film.dots[(i / film.w * film.aa) * film.w * film.aa + i % film.w * film.aa]; (d.id, d.z) }).unzip();
    hand.dots = film.dots;
    Drawn { rgb: c, id, depth, told }
}

pub fn after(c: &mut [V3], w: usize, style: &Value, (seed, time): (u32, f32), film: Option<&gbuf::Film>) -> Value {
    let h = c.len() / w.max(1);
    let mut bench = shader::Bench::new(shader::Sheets { w, h, film, time, seed }, &style["shaders"]);
    for p in style["post"].as_array().into_iter().flatten() {
        if p["shader"].is_string() { bench.run(c, p) } else { post::run(c, w, p, seed) }
    }
    json!(bench.told)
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
