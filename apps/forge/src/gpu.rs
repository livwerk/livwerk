use crate::scene::RScene;
use engine_core_trace::{Frame, Shot};

#[cfg(not(all(feature = "gpu", not(target_arch = "wasm32"))))]
const NOT_BUILT: &str = "This livwerk build has no GPU rendering";

#[cfg(all(feature = "gpu", not(target_arch = "wasm32")))]
fn ready() {
    if let Some(d) = crate::keep::dir_default() {
        livwerk_gpu::keep(d.join("pipes"));
    }
    livwerk_gpu::notify(|s| crate::voice::err(s));
}

pub fn render(shot: &Shot, sc: &RScene, w: u32, h: u32, spp: u32) -> Result<(Frame, u64), String> {
    #[cfg(all(feature = "gpu", not(target_arch = "wasm32")))]
    {
        ready();
        let s = &sc.soup;
        let (kinds, copies) = crowds(sc);
        let soup = livwerk_gpu::Soup { pos: &s.pos, nrm: &s.nrm, uv: &s.uv, col: &s.col, mat: &s.mat, obj: &s.obj, live: &[], kinds, copies, coats: &sc.coats, lo: sc.lo, hi: sc.hi };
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
pub use livwerk_gpu::{Filter, Live, Near, Tri, Whole};

#[cfg(not(all(feature = "gpu", not(target_arch = "wasm32"))))]
#[derive(Clone, Copy)]
pub struct Tri {
    pub at: u32,
    pub p: [[f32; 4]; 3],
    pub n: [[f32; 4]; 3],
}

#[cfg(not(all(feature = "gpu", not(target_arch = "wasm32"))))]
pub struct Live;

#[cfg(not(all(feature = "gpu", not(target_arch = "wasm32"))))]
pub struct Filter;

#[cfg(not(all(feature = "gpu", not(target_arch = "wasm32"))))]
pub struct Near<'a> {
    pub slot: usize,
    pub cam: &'a engine_core_trace::Camera,
    pub weight: f32,
    pub rel: Vec<Option<engine_core_mesh::v::Xf>>,
    pub aim: Option<Vec<[f32; 4]>>,
}

#[cfg(not(all(feature = "gpu", not(target_arch = "wasm32"))))]
pub struct Whole<'a> {
    pub albedo: &'a [engine_core_mesh::v::V3],
    pub behind: &'a [engine_core_mesh::v::V3],
    pub cover: &'a [f32],
    pub whole: &'a [bool],
    pub scale: f32,
}

#[cfg(not(all(feature = "gpu", not(target_arch = "wasm32"))))]
impl Filter {
    pub fn smart(&self) -> bool {
        false
    }
    pub fn new(_: u32, _: u32, _: bool) -> Result<Filter, String> {
        Err(NOT_BUILT.into())
    }
    pub fn put(&self, _: usize, _: &[engine_core_mesh::v::V3], _: &[f32], _: &[engine_core_mesh::v::V3], _: &[u32], _: &[engine_core_mesh::v::V3], _: &[bool]) -> Result<(), String> {
        Err(NOT_BUILT.into())
    }
    pub fn run(&self, _: usize, _: &engine_core_trace::Camera, _: &[Near], _: f32, _: Option<Whole>) -> Result<Vec<engine_core_mesh::v::V3>, String> {
        Err(NOT_BUILT.into())
    }
}

#[cfg(not(all(feature = "gpu", not(target_arch = "wasm32"))))]
impl Live {
    pub fn moved(&self, _: &[engine_core_mesh::v::Xf], _: &[crate::reel_cast::Tri], _: &[std::sync::Arc<engine_core_trace::Coat>]) -> Result<(), String> {
        Err(NOT_BUILT.into())
    }
    pub fn aim(&self, _: &Shot) -> Result<(), String> {
        Err(NOT_BUILT.into())
    }
    pub fn repaint(&self, _: &[engine_core_trace::Mat]) -> Result<(), String> {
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

pub fn live(shot: &Shot, sc: &RScene, moves: &[bool], w: u32, h: u32) -> Result<Live, String> {
    #[cfg(all(feature = "gpu", not(target_arch = "wasm32")))]
    {
        let own = if sc.bvh.list.iter().any(|x| moves.get(x.obj as usize) == Some(&true)) { sc.flat(shot.setup.cam.pos) } else { None };
        let (kinds, copies) = if own.is_some() { Default::default() } else { crowds(sc) };
        let s = own.as_ref().unwrap_or(&sc.soup);
        ready();
        Live::new(shot, &livwerk_gpu::Soup { pos: &s.pos, nrm: &s.nrm, uv: &s.uv, col: &s.col, mat: &s.mat, obj: &s.obj, live: moves, kinds, copies, coats: &sc.coats, lo: sc.lo, hi: sc.hi }, &sc.sc, w, h)
    }
    #[cfg(not(all(feature = "gpu", not(target_arch = "wasm32"))))]
    {
        let _ = (shot, sc, moves, w, h);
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

pub fn bench(src: &str) -> Result<[f64; 2], String> {
    #[cfg(all(feature = "gpu", not(target_arch = "wasm32")))]
    return livwerk_gpu::bench(src);
    #[cfg(not(all(feature = "gpu", not(target_arch = "wasm32"))))]
    Err(src.into())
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
