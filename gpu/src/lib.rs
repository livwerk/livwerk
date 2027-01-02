#![cfg(not(target_arch = "wasm32"))]
mod coat;
mod film;
mod film_kit;
mod hair;
mod live;
mod live_feed;
mod net;
mod pack;
mod pass;
mod pipecache;
mod run;
mod scan;
mod sight;
mod skin;
mod sky;

pub use engine_core_trace::reel::{Hair, Tri};
pub use film::Film;
pub use net::{Still, still};
pub use sky::{Sky, sky};
pub use coat::bytes as coat_bytes;
pub use live::Live;
pub use pipecache::{notify, spent};
pub use pass::{Ask, pass};

use engine_core_mesh::v::*;
use engine_core_trace::{Coat, Frame, Scene, Shot};

pub struct Kind<'a> {
    pub pos: &'a [[V3; 3]],
    pub nrm: &'a [[V3; 3]],
    pub uv: &'a [[V2; 3]],
    pub col: &'a [[[u8; 4]; 3]],
    pub mat: &'a [u32],
}

#[derive(Clone, Copy)]
pub struct Copied {
    pub kind: u32,
    pub xf: Xf,
    pub mat: u32,
    pub obj: u32,
}

pub struct Soup<'a> {
    pub pos: &'a [[V3; 3]],
    pub nrm: &'a [[V3; 3]],
    pub uv: &'a [[V2; 3]],
    pub col: &'a [[[u8; 4]; 3]],
    pub mat: &'a [u32],
    pub obj: &'a [u32],
    pub live: &'a [bool],
    pub kinds: Vec<Kind<'a>>,
    pub copies: Vec<Copied>,
    pub coats: &'a [std::sync::Arc<Coat>],
    pub hair: &'a [Hair],
    pub parts: &'a [engine_core_trace::reel::Part],
    pub lo: V3,
    pub hi: V3,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Needs {
    pub fur: bool,
    pub sea: bool,
    pub fog: bool,
    pub floor: bool,
}

impl Needs {
    pub fn of(shot: &Shot, soup: &Soup, sc: &Scene) -> Needs {
        Needs { fur: !soup.coats.is_empty() || !soup.hair.is_empty(), sea: sc.mats.iter().any(|m| m.pool.is_some()), fog: shot.setup.fog.on(), floor: shot.catcher.is_some() }
    }

    pub fn at(&self) -> usize {
        self.fur as usize | (self.sea as usize) << 1 | (self.fog as usize) << 2 | (self.floor as usize) << 3
    }
}

pub fn shader_source(n: Needs) -> String {
    shader_parts(n) + include_str!("main.wgsl")
}

fn shader_parts(n: Needs) -> String {
    let pick = |on: bool, a: &[&'static str], b: &'static str| if on { a.concat() } else { b.to_string() };
    [
        "enable wgpu_ray_query;\n",
        include_str!("rng.wgsl"),
        include_str!("pattern.wgsl"),
        include_str!("noise.wgsl"),
        include_str!("surf.wgsl"),
        include_str!("env.wgsl"),
        include_str!("trace.wgsl"),
        include_str!("sheen.wgsl"),
        include_str!("light.wgsl"),
        include_str!("seen.wgsl"),
        include_str!("direct.wgsl"),
        &pick(n.fur, &[include_str!("fur.wgsl")], include_str!("fur_off.wgsl")),
        &pick(n.floor, &[include_str!("floor.wgsl")], include_str!("floor_off.wgsl")),
        &pick(n.fog, &[include_str!("fog.wgsl")], include_str!("fog_off.wgsl")),
        &pick(n.sea, &[include_str!("sea.wgsl"), include_str!("sea_hit.wgsl")], include_str!("sea_off.wgsl")),
        include_str!("eye.wgsl"),
        include_str!("path.wgsl"),
        "",
    ]
    .join("\n")
}

pub fn render(shot: &Shot, soup: &Soup, sc: &Scene, w: u32, h: u32, spp: u32) -> Result<(Frame, u64), String> {
    run::render(shot, soup, sc, w, h, spp)
}

pub fn keep(dir: std::path::PathBuf) {
    run::keep(dir);
}

pub fn software() {
    run::software();
}

pub fn describe() -> Result<String, String> {
    run::describe()
}

struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    info: wgpu::AdapterInfo,
    rays: bool,
}

impl Gpu {
    async fn open(soft: bool) -> Result<Self, String> {
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = wgpu::Backends::VULKAN;
        let instance = wgpu::Instance::new(desc);
        let adapter = instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, force_fallback_adapter: soft, ..Default::default() }).await.map_err(|e| e.to_string())?;
        let info = adapter.get_info();
        if (info.device_type == wgpu::DeviceType::Cpu) != soft {
            return Err(format!("{} is not the kind of device asked for", info.name));
        }
        let rays = adapter.features().contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY);
        let wanted = wgpu::Features::EXPERIMENTAL_RAY_QUERY | wgpu::Features::PIPELINE_CACHE;
        let (device, queue) = adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("Livwerk"),
            required_features: adapter.features() & wanted,
            required_limits: adapter.limits(),
            experimental_features: unsafe { wgpu::ExperimentalFeatures::enabled() },
            memory_hints: wgpu::MemoryHints::Manual { suballocated_device_memory_block_size: 8 << 20..16 << 20 },
            ..Default::default()
        }).await.map_err(|e| e.to_string())?;
        Ok(Self { device, queue, info, rays })
    }
}
