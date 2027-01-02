use engine_core_mesh::v::*;
use engine_core_trace::Camera;
use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock};
use wgpu::util::DeviceExt;

#[derive(Default)]
pub struct Pipes;

impl Pipes {
    pub fn get(&self, dev: &wgpu::Device, name: &'static str) -> &'static wgpu::ComputePipeline {
        static MADE: OnceLock<Mutex<BTreeMap<&'static str, &'static wgpu::ComputePipeline>>> = OnceLock::new();
        let mut l = MADE.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
        if let Some(p) = l.get(name) {
            return p;
        }
        let source = match name {
            "take" => include_str!("film_take.wgsl"),
            "aim" => include_str!("film_aim.wgsl"),
            "calm" => include_str!("film_calm.wgsl"),
            "blend" | "smooth_" => include_str!("clean.wgsl"),
            "settle" => include_str!("film_settle.wgsl"),
            "show" => include_str!("film_show.wgsl"),
            "whole" => include_str!("film_whole.wgsl"),
            _ => include_str!("film_glow.wgsl"),
        };
        let module = dev.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(name), source: wgpu::ShaderSource::Wgsl(source.into()) });
        let p: &'static wgpu::ComputePipeline = Box::leak(Box::new(dev.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: Some(name), layout: None, module: &module, entry_point: Some(name), compilation_options: Default::default(), cache: crate::pipecache::get() })));
        l.insert(name, p);
        p
    }
}

pub fn raw(v: impl Iterator<Item = [f32; 4]>) -> Vec<u8> {
    let l: Vec<[f32; 4]> = v.collect();
    unsafe { std::slice::from_raw_parts(l.as_ptr().cast::<u8>(), std::mem::size_of_val(&l[..])) }.to_vec()
}

pub fn cam4(c: &Camera) -> [[f32; 4]; 4] {
    let q = |v: V3, w: f32| [v[0], v[1], v[2], w];
    [q(c.pos, c.tan_half), q(c.fwd, 0.0), q(c.right, 0.0), q(c.up, 0.0)]
}

pub fn uniform(dev: &wgpu::Device, bytes: &[u8]) -> wgpu::Buffer {
    dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("film.u"), contents: bytes, usage: wgpu::BufferUsages::UNIFORM })
}

pub fn store(dev: &wgpu::Device, label: &str, bytes: &[u8]) -> wgpu::Buffer {
    dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents: if bytes.is_empty() { &[0; 64] } else { bytes }, usage: wgpu::BufferUsages::STORAGE })
}

pub fn bind(dev: &wgpu::Device, pipe: &wgpu::ComputePipeline, l: &[(u32, &wgpu::Buffer)]) -> wgpu::BindGroup {
    bind_all(dev, pipe, None, l)
}

pub fn bind_all(dev: &wgpu::Device, pipe: &wgpu::ComputePipeline, tlas: Option<&wgpu::Tlas>, l: &[(u32, &wgpu::Buffer)]) -> wgpu::BindGroup {
    let entries: Vec<wgpu::BindGroupEntry> = tlas.iter().map(|t| wgpu::BindGroupEntry { binding: 0, resource: t.as_binding() }).chain(l.iter().map(|(b, r)| wgpu::BindGroupEntry { binding: *b, resource: r.as_entire_binding() })).collect();
    dev.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("film"), layout: &pipe.get_bind_group_layout(0), entries: &entries })
}

pub fn go(enc: &mut wgpu::CommandEncoder, pipe: &wgpu::ComputePipeline, bind: &wgpu::BindGroup, (x, y): (u32, u32)) {
    let mut pass = enc.begin_compute_pass(&Default::default());
    pass.set_pipeline(pipe);
    pass.set_bind_group(0, bind, &[]);
    pass.dispatch_workgroups(x, y, 1);
}

pub fn half(h: u16) -> f32 {
    let (s, e, m) = ((h >> 15) as u32, (h >> 10 & 31) as u32, (h & 1023) as u32);
    if e == 0 {
        let v = m as f32 / 16_777_216.0;
        return if s == 1 { -v } else { v };
    }
    f32::from_bits(s << 31 | (if e == 31 { 255 } else { e + 112 }) << 23 | m << 13)
}

static BACKS: Mutex<Vec<wgpu::Buffer>> = Mutex::new(Vec::new());

fn back(dev: &wgpu::Device, size: u64) -> wgpu::Buffer {
    let mut l = BACKS.lock().unwrap_or_else(|e| e.into_inner());
    match l.iter().position(|b| b.size() >= size && b.size() <= size.saturating_mul(4).max(1 << 16)) {
        Some(i) => l.swap_remove(i),
        None => dev.create_buffer(&wgpu::BufferDescriptor { label: Some("film.back"), size: size.next_multiple_of(1 << 16), usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false }),
    }
}

pub fn peek<T>(gpu: &crate::Gpu, l: &[&wgpu::Buffer], f: impl FnOnce(&[&[u8]]) -> T) -> Result<T, String> {
    let mut enc = gpu.device.create_command_encoder(&Default::default());
    let backs: Vec<wgpu::Buffer> = l.iter().map(|s| {
        let b = back(&gpu.device, s.size());
        enc.copy_buffer_to_buffer(s, 0, &b, 0, s.size());
        b
    }).collect();
    gpu.queue.submit([enc.finish()]);
    backs.iter().zip(l).for_each(|(b, s)| b.slice(..s.size()).map_async(wgpu::MapMode::Read, |_| {}));
    gpu.device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| format!("GPU wait failed: {e}"))?;
    let out = {
        let views = backs.iter().zip(l).map(|(b, s)| b.slice(..s.size()).get_mapped_range().map_err(|e| format!("GPU readback failed: {e:?}"))).collect::<Result<Vec<_>, _>>()?;
        f(&views.iter().map(|v| &v[..]).collect::<Vec<&[u8]>>())
    };
    backs.iter().for_each(wgpu::Buffer::unmap);
    let mut held = BACKS.lock().unwrap_or_else(|e| e.into_inner());
    held.extend(backs);
    let extra = held.len().saturating_sub(8);
    held.drain(..extra);
    Ok(out)
}

pub fn fetch(gpu: &crate::Gpu, l: &[&wgpu::Buffer]) -> Result<Vec<Vec<u8>>, String> {
    peek(gpu, l, |v| v.iter().map(|b| b.to_vec()).collect())
}

pub struct Glow<'a> {
    pub from: &'a wgpu::Buffer,
    pub scratch: &'a [wgpu::Buffer; 2],
    pub out: &'a wgpu::Buffer,
    pub a: &'a wgpu::Buffer,
    pub c: &'a wgpu::Buffer,
    pub gain: f32,
    pub auto: f32,
    pub above: f32,
    pub wide: f32,
    pub tan: f32,
}

pub fn glow(pipes: &Pipes, dev: &wgpu::Device, enc: &mut wgpu::CommandEncoder, (w, h): (u32, u32), g: &Glow) {
    let ask = |r: u32, side: u32, gain: f32| {
        let mut u = super::live::u32s(&[w, h, r, side]);
        u.extend(raw([[gain, g.above, 0.0, 0.0], [g.wide, g.tan, 0.0, 0.0]].into_iter()));
        uniform(dev, &u)
    };
    let wide = (w.div_ceil(8), h.div_ceil(8));
    let [x, y] = g.scratch;
    for level in 0..9u32 {
        let sigma = (1u32 << level) as f32;
        let r = ((sigma * sigma + 1.0).sqrt() as u32).max(1);
        let pick = pipes.get(dev, "pick");
        go(enc, pick, &bind(dev, pick, &[(0, &ask(0, 0, g.gain * g.auto)), (1, g.from), (2, x), (4, g.c)]), wide);
        let blur = pipes.get(dev, "blur");
        let (along, down) = (ask(r, 0, 0.0), ask(r, 1, 0.0));
        for _ in 0..3 {
            go(enc, blur, &bind(dev, blur, &[(0, &along), (1, x), (2, y)]), (h.div_ceil(64), 1));
            go(enc, blur, &bind(dev, blur, &[(0, &down), (1, y), (2, x)]), (w.div_ceil(64), 1));
        }
        let lay = pipes.get(dev, "lay");
        go(enc, lay, &bind(dev, lay, &[(0, &ask(level, 0, g.gain)), (1, x), (2, g.out), (3, g.a), (4, g.c)]), wide);
    }
}
