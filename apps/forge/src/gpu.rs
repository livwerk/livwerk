use crate::scene::RScene;
use engine_core_trace::{Frame, Shot};

#[cfg(not(all(feature = "gpu", not(target_arch = "wasm32"))))]
const NOT_BUILT: &str = "This livwerk build has no GPU rendering";

#[cfg(all(feature = "gpu", not(target_arch = "wasm32")))]
fn ready() {
    if let Some(d) = crate::keep::dir_default() {
        livwerk_gpu::keep(d.join("pipes"));
    }
    if crate::setting("DEVICE").is_some_and(|v| v == "soft") {
        livwerk_gpu::software();
    }
    livwerk_gpu::notify(|s| crate::voice::err(s));
}

pub fn render(shot: &Shot, sc: &RScene, w: u32, h: u32, spp: u32) -> Result<(Frame, u64), String> {
    #[cfg(all(feature = "gpu", not(target_arch = "wasm32")))]
    {
        ready();
        let s = &sc.soup;
        let (kinds, copies) = crowds(sc);
        let soup = livwerk_gpu::Soup { pos: &s.pos, nrm: &s.nrm, uv: &s.uv, col: &s.col, mat: &s.mat, obj: &s.obj, live: &[], kinds, copies, coats: &sc.coats, hair: &[], parts: &[], lo: sc.lo, hi: sc.hi };
        livwerk_gpu::render(shot, &soup, &sc.sc, w, h, spp)
    }
    #[cfg(not(all(feature = "gpu", not(target_arch = "wasm32"))))]
    {
        let _ = (shot, sc, w, h, spp);
        Err(NOT_BUILT.into())
    }
}

#[cfg(all(feature = "gpu", not(target_arch = "wasm32")))]
fn crowds(sc: &RScene) -> (Vec<livwerk_gpu::Kind<'_>>, Vec<livwerk_gpu::Copied>) {
    let kinds = sc.bvh.protos.iter().map(|p| livwerk_gpu::Kind { pos: &p.soup.pos, nrm: &p.soup.nrm, uv: &p.soup.uv, col: &p.soup.col, mat: &p.soup.mat }).collect();
    (kinds, sc.bvh.list.iter().map(|x| livwerk_gpu::Copied { kind: x.proto, xf: x.xf, mat: x.mat, obj: x.obj }).collect())
}

#[cfg(all(feature = "gpu", not(target_arch = "wasm32")))]
pub use livwerk_gpu::{Film, Live};

#[cfg(not(all(feature = "gpu", not(target_arch = "wasm32"))))]
pub struct Live;

#[cfg(not(all(feature = "gpu", not(target_arch = "wasm32"))))]
pub struct Film;

#[cfg(not(all(feature = "gpu", not(target_arch = "wasm32"))))]
impl Film {
    pub fn smart(&self) -> bool {
        false
    }
    pub fn new(_: u32, _: u32, _: bool) -> Result<Film, String> {
        Err(NOT_BUILT.into())
    }
    pub fn mark(&mut self, _: &Live, _: usize) -> Result<(), String> {
        Err(NOT_BUILT.into())
    }
    pub fn take(&mut self, _: &Live, _: usize, _: &engine_core_trace::Setup, _: engine_core_trace::reel::Step, _: Option<&[engine_core_mesh::v::V3]>) -> Result<(), String> {
        Err(NOT_BUILT.into())
    }
    pub fn clean(&mut self, _: usize, _: &[(usize, f32)], _: f32, _: f32, _: bool) -> Result<(), String> {
        Err(NOT_BUILT.into())
    }
    pub fn settle(&mut self, _: usize, _: Option<usize>, _: f32) -> Result<(), String> {
        Err(NOT_BUILT.into())
    }
    pub fn frame(&self, _: usize) -> Result<Frame, String> {
        Err(NOT_BUILT.into())
    }
    pub fn show(&self, _: usize, _: &engine_core_trace::Display, _: &engine_core_trace::Camera, _: f32) -> Result<engine_core_trace::reel::Shown, String> {
        Err(NOT_BUILT.into())
    }
}

#[cfg(not(all(feature = "gpu", not(target_arch = "wasm32"))))]
impl Live {
    pub fn moved(&self, _: &[engine_core_mesh::v::Xf], _: &[engine_core_trace::reel::Tri], _: engine_core_trace::reel::Blend) -> Result<(), String> {
        Err(NOT_BUILT.into())
    }
    pub fn aim(&self, _: &Shot) -> Result<(), String> {
        Err(NOT_BUILT.into())
    }
    pub fn repaint(&self, _: &[engine_core_trace::Mat]) -> Result<(), String> {
        Err(NOT_BUILT.into())
    }
    pub fn keys(&mut self, _: &engine_core_trace::reel::Keys) -> Result<(), String> {
        Err(NOT_BUILT.into())
    }
    pub fn pour(&mut self, _: u32, _: u32, _: engine_core_mesh::v::V3, _: &engine_core_trace::reel::Fluid) -> Result<(), String> {
        Err(NOT_BUILT.into())
    }
    pub fn sight(&self, _: &engine_core_trace::reel::Look, _: &engine_core_trace::Camera, _: &[Option<engine_core_trace::reel::Flat>], _: &mut [engine_core_trace::reel::Dot]) -> Result<(), String> {
        Err(NOT_BUILT.into())
    }
    pub fn light(&self) -> Result<Vec<[f32; 4]>, String> {
        Err(NOT_BUILT.into())
    }
    pub fn clear(&mut self) -> Result<(), String> {
        Err(NOT_BUILT.into())
    }
    pub fn gather(&mut self, _: u32) -> Result<(), String> {
        Err(NOT_BUILT.into())
    }
    pub fn finish(&self) -> Result<Frame, String> {
        Err(NOT_BUILT.into())
    }
}

pub fn live(shot: &Shot, sc: &RScene, hair: &[engine_core_trace::reel::Hair], parts: &[engine_core_trace::reel::Part], moves: &[bool], w: u32, h: u32) -> Result<Live, String> {
    #[cfg(all(feature = "gpu", not(target_arch = "wasm32")))]
    {
        let own = if sc.bvh.list.iter().any(|x| moves.get(x.obj as usize) == Some(&true)) { sc.flat(shot.setup.cam.pos) } else { None };
        let (kinds, copies) = if own.is_some() { Default::default() } else { crowds(sc) };
        let s = own.as_ref().unwrap_or(&sc.soup);
        ready();
        Live::new(shot, &livwerk_gpu::Soup { pos: &s.pos, nrm: &s.nrm, uv: &s.uv, col: &s.col, mat: &s.mat, obj: &s.obj, live: moves, kinds, copies, coats: &sc.coats, hair, parts, lo: sc.lo, hi: sc.hi }, &sc.sc, w, h)
    }
    #[cfg(not(all(feature = "gpu", not(target_arch = "wasm32"))))]
    {
        let _ = (shot, sc, hair, parts, moves, w, h);
        Err(NOT_BUILT.into())
    }
}

pub fn sky(air: &crate::air::Air, w: usize, h: usize) -> Result<Vec<engine_core_mesh::v::V3>, String> {
    #[cfg(all(feature = "gpu", not(target_arch = "wasm32")))]
    {
        ready();
        let (s, t) = (air.sun, air.tint);
        let night = air.stars.max(crate::air::smooth(0.02, -0.16, s[1])) * 0.5;
        let a = livwerk_gpu::Sky { sun: [s[0], s[1], s[2], air.power], air: [air.haze, air.ozone, air.ground, 0.0], cloud: [air.cover, air.base, air.height, air.size], form: [air.density, 0.0, air.veil, air.fray], wind: [air.seed * 7013.0, -air.seed * 3301.0, 0.0, 0.0], hue: [t[0], t[1], t[2], 0.0], beam: air.beam(), night };
        guard(|| livwerk_gpu::sky(&a, (w as u32, h as u32)))
    }
    #[cfg(not(all(feature = "gpu", not(target_arch = "wasm32"))))]
    {
        let _ = (air, w, h);
        Err(NOT_BUILT.into())
    }
}

pub fn still(size: (u32, u32), irr: &[engine_core_mesh::v::V3], normal: &[engine_core_mesh::v::V3], albedo: &[engine_core_mesh::v::V3], behind: &[engine_core_mesh::v::V3], scale: f32) -> Result<Vec<engine_core_mesh::v::V3>, String> {
    #[cfg(all(feature = "gpu", not(target_arch = "wasm32")))]
    {
        guard(|| livwerk_gpu::still(&livwerk_gpu::Still { size, irr, normal, albedo, behind, scale }))
    }
    #[cfg(not(all(feature = "gpu", not(target_arch = "wasm32"))))]
    {
        let _ = (size, irr, normal, albedo, behind, scale);
        Err(NOT_BUILT.into())
    }
}

pub fn custom(code: &str, size: (u32, u32), steps: u32, frame: [[f32; 4]; 4], params: &[[f32; 4]], inputs: &[&[[f32; 4]]], again: bool) -> Result<Vec<[f32; 4]>, String> {
    #[cfg(all(feature = "gpu", not(target_arch = "wasm32")))]
    {
        guard(|| livwerk_gpu::pass(&livwerk_gpu::Ask { code, size, steps, frame, params, inputs, again })).map_err(|e| if e.starts_with("GPU rendering failed") { format!("stopped the graphics card ({e})") } else { e })
    }
    #[cfg(not(all(feature = "gpu", not(target_arch = "wasm32"))))]
    {
        let _ = (code, size, steps, frame, params, inputs, again);
        Err("needs a graphics card, which this build does not use".into())
    }
}

static DEAD: std::sync::OnceLock<String> = std::sync::OnceLock::new();

pub fn guard<T>(f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    if crate::setting("DEVICE").is_some_and(|v| v == "cpu") {
        return Err("LIVWERK_DEVICE=cpu".into());
    }
    if let Some(e) = DEAD.get() {
        return Err(e.clone());
    }
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
    std::panic::set_hook(hook);
    r.unwrap_or_else(|p| {
        let why = p.downcast_ref::<String>().map(String::as_str).or(p.downcast_ref::<&str>().copied()).unwrap_or("no details");
        let e = format!("GPU rendering failed (out of memory or driver reset). The rest of this run uses the CPU: {}", why.lines().next().unwrap_or_default());
        let _ = DEAD.set(e.clone());
        Err(e)
    })
}

pub fn spent() -> u64 {
    #[cfg(all(feature = "gpu", not(target_arch = "wasm32")))]
    return livwerk_gpu::spent();
    #[cfg(not(all(feature = "gpu", not(target_arch = "wasm32"))))]
    0
}

pub fn describe() -> Result<String, String> {
    #[cfg(all(feature = "gpu", not(target_arch = "wasm32")))]
    {
        ready();
        livwerk_gpu::describe()
    }
    #[cfg(not(all(feature = "gpu", not(target_arch = "wasm32"))))]
    {
        Err(NOT_BUILT.into())
    }
}
