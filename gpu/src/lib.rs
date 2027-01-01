#![cfg(not(target_arch = "wasm32"))]
mod clean;
mod coat;
mod live;
mod net;
mod pack;
mod pipecache;
mod run;

pub use clean::{Filter, Near, SLOTS, Whole};
pub use coat::bytes as coat_bytes;
pub use live::Live;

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
    pub lo: V3,
    pub hi: V3,
}

#[derive(Clone, Copy)]
pub struct Tri {
    pub at: u32,
    pub p: [[f32; 4]; 3],
    pub n: [[f32; 4]; 3],
}

const SOURCES: [&str; 16] = [include_str!("rng.wgsl"), include_str!("pattern.wgsl"), include_str!("noise.wgsl"), include_str!("surf.wgsl"), include_str!("env.wgsl"), include_str!("trace.wgsl"), include_str!("sheen.wgsl"), include_str!("light.wgsl"), include_str!("seen.wgsl"), "", include_str!("floor.wgsl"), include_str!("fog.wgsl"), include_str!("sea.wgsl"), include_str!("sea_hit.wgsl"), include_str!("path.wgsl"), include_str!("main.wgsl")];

pub fn shader_source(fur: bool) -> String {
    let mut s = String::from("enable wgpu_ray_query;\n");
    for part in SOURCES {
        s.push_str(if part.is_empty() { if fur { include_str!("fur.wgsl") } else { include_str!("fur_off.wgsl") } } else { part });
        s.push('\n');
    }
    s
}

pub fn render(shot: &Shot, soup: &Soup, sc: &Scene, w: u32, h: u32, spp: u32) -> Result<(Frame, u64), String> {
    run::render(shot, soup, sc, w, h, spp)
}

pub fn keep(dir: std::path::PathBuf) {
    run::keep(dir);
}

pub fn describe() -> Result<String, String> {
    run::describe()
}

struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    info: wgpu::AdapterInfo,
}

impl Gpu {
    async fn headless() -> Result<Self,String> {
        let mut desc=wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends=wgpu::Backends::VULKAN;
        let instance=wgpu::Instance::new(desc);
        let adapter=instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference:wgpu::PowerPreference::HighPerformance, ..Default::default() }).await.map_err(|e|e.to_string())?;
        let info=adapter.get_info();
        let required_features=wgpu::Features::EXPERIMENTAL_RAY_QUERY;
        if !adapter.features().contains(required_features) || info.device_type==wgpu::DeviceType::Cpu {
            return Err(format!("Vulkan ray queries unavailable on {}",info.name));
        }
        let descriptor=wgpu::DeviceDescriptor {
            label:Some("Livwerk"),required_features:required_features | adapter.features() & wgpu::Features::PIPELINE_CACHE,required_limits:adapter.limits(),
            experimental_features:unsafe { wgpu::ExperimentalFeatures::enabled() },
            memory_hints:wgpu::MemoryHints::Manual { suballocated_device_memory_block_size:8 << 20..16 << 20 },
            ..Default::default()
        };
        let (device,queue)=adapter.request_device(&descriptor).await.map_err(|e|e.to_string())?;
        Ok(Self {device,queue,info})
    }
}
