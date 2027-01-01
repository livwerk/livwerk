use super::net::Net;
use super::run::device;
use engine_core_mesh::v::*;
use engine_core_trace::Camera;
use std::sync::{Arc, Mutex};
use wgpu::util::DeviceExt;

pub const SLOTS: usize = 5;

static NETS: Mutex<Vec<((u32, u32), Arc<Net>)>> = Mutex::new(Vec::new());

fn net(w: u32, h: u32) -> Option<Arc<Net>> {
    let mut l = NETS.lock().ok()?;
    if let Some(x) = l.iter().find(|x| x.0 == (w, h)) {
        return Some(x.1.clone());
    }
    let n = Arc::new(Net::new(w, h).ok()?);
    l.push(((w, h), n.clone()));
    Some(n)
}

pub struct Whole<'a> {
    pub albedo: &'a [V3],
    pub behind: &'a [V3],
    pub cover: &'a [f32],
    pub whole: &'a [bool],
    pub scale: f32,
}

pub struct Filter {
    size: (u32, u32),
    slots: Vec<[wgpu::Buffer; 2]>,
    turns: [wgpu::Buffer; 2],
    blend: wgpu::ComputePipeline,
    smooth: wgpu::ComputePipeline,
    more: [wgpu::Buffer; 2],
    net: Option<Arc<Net>>,
}

pub struct Near<'a> {
    pub slot: usize,
    pub cam: &'a Camera,
    pub weight: f32,
    pub rel: Vec<Option<Xf>>,
    pub aim: Option<Vec<[f32; 4]>>,
}

fn raw(v: impl Iterator<Item = [f32; 4]>) -> Vec<u8> {
    v.flatten().flat_map(f32::to_le_bytes).collect()
}

fn cam4(c: &Camera) -> [[f32; 4]; 4] {
    let q = |v: V3, w: f32| [v[0], v[1], v[2], w];
    [q(c.pos, c.tan_half), q(c.fwd, 0.0), q(c.right, 0.0), q(c.up, 0.0)]
}

impl Filter {
    pub fn new(w: u32, h: u32, ai: bool) -> Result<Filter, String> {
        let dev = &device()?.device;
        let make = |label: &str, extra: wgpu::BufferUsages| dev.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: (w * h) as u64 * 16, usage: wgpu::BufferUsages::STORAGE | extra, mapped_at_creation: false });
        let dst = wgpu::BufferUsages::COPY_DST;
        let module = dev.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("reel.clean"), source: wgpu::ShaderSource::Wgsl(include_str!("clean.wgsl").into()) });
        let pipe = |entry: &str| dev.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: Some("reel.clean"), layout: None, module: &module, entry_point: Some(entry), compilation_options: Default::default(), cache: crate::pipecache::get() });
        Ok(Filter {
            size: (w, h),
            slots: (0..SLOTS).map(|_| [make("reel.a", dst), make("reel.b", dst)]).collect(),
            turns: [make("reel.x", wgpu::BufferUsages::COPY_SRC), make("reel.y", wgpu::BufferUsages::COPY_SRC)],
            blend: pipe("blend"),
            smooth: pipe("smooth_"),
            more: [make("reel.alb", dst), make("reel.behind", dst)],
            net: if ai { net(w, h) } else { None },
        })
    }

    pub fn smart(&self) -> bool {
        self.net.is_some()
    }

    pub fn put(&self, slot: usize, irr: &[V3], depth: &[f32], nrm: &[V3], id: &[u32], albedo: &[V3], torn: &[bool]) -> Result<(), String> {
        let q = &device()?.queue;
        q.write_buffer(&self.slots[slot][0], 0, &raw(irr.iter().zip(depth).map(|(c, d)| [c[0], c[1], c[2], *d])));
        q.write_buffer(&self.slots[slot][1], 0, &raw(nrm.iter().zip(id).zip(albedo).enumerate().map(|(k, ((n, i), a))| {
            let own = if *i == 0 { 0.0 } else { *i as f32 + dot(*a, [0.2126, 0.7152, 0.0722]).clamp(0.0, 1.0).sqrt() * 0.9 };
            [n[0], n[1], n[2], if torn.get(k) == Some(&true) { -own } else { own }]
        })));
        q.submit([]);
        Ok(())
    }

    pub fn run(&self, slot: usize, cam: &Camera, near: &[Near], strength: f32, whole: Option<Whole>) -> Result<Vec<V3>, String> {
        let gpu = device()?;
        let dev = &gpu.device;
        let (w, h) = self.size;
        let many = near.first().map_or(1, |n| n.rel.len()).max(1);
        let blank = cam4(cam);
        let uniform = |step: f32| {
            let mut v: Vec<u8> = [w, h, near.len() as u32, many as u32].iter().flat_map(|x| x.to_le_bytes()).collect();
            v.extend(raw([[step, strength, near.iter().any(|n| n.aim.is_some()) as u32 as f32, 0.0]].into_iter().chain(cam4(cam)).chain((0..4).flat_map(|k| near.get(k).map_or(blank, |n| cam4(n.cam)))).chain([[0, 1, 2, 3].map(|k| near.get(k).map_or(0.0, |n| n.weight))])));
            dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("reel.u"), contents: &v, usage: wgpu::BufferUsages::UNIFORM })
        };
        let rel: Vec<u8> = if near.is_empty() { vec![0; 64] } else {
            raw(near.iter().flat_map(|n| n.rel.iter().flat_map(|x| { let (x, ok) = x.map_or((Xf::ID, 0.0), |x| (x, 1.0)); [[x.x[0], x.x[1], x.x[2], ok], [x.y[0], x.y[1], x.y[2], 0.0], [x.z[0], x.z[1], x.z[2], 0.0], [x.t[0], x.t[1], x.t[2], 0.0]] })))
        };
        let rel = dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("reel.rel"), contents: &rel, usage: wgpu::BufferUsages::STORAGE });
        let moves: Vec<u8> = if near.iter().any(|n| n.aim.is_some()) { raw(near.iter().flat_map(|n| (0..(w * h) as usize).map(|i| n.aim.as_ref().map_or([0.0; 4], |a| a[i])))) } else { vec![0; 16] };
        let moves = dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("reel.moves"), contents: &moves, usage: wgpu::BufferUsages::STORAGE });
        let me = &self.slots[slot];
        let bind = |pipe: &wgpu::ComputePipeline, l: &[(u32, &wgpu::Buffer)]| dev.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("reel.clean"), layout: &pipe.get_bind_group_layout(0), entries: &l.iter().map(|(b, r)| wgpu::BindGroupEntry { binding: *b, resource: r.as_entire_binding() }).collect::<Vec<_>>() });
        let first = uniform(1.0);
        let mut l: Vec<(u32, &wgpu::Buffer)> = vec![(0, &first), (1, &me[0]), (2, &me[1]), (4, &self.turns[0]), (5, &rel), (14, &moves)];
        for k in 0..4u32 {
            let s = near.get(k as usize).map_or(me, |n| &self.slots[n.slot]);
            l.extend([(6 + k * 2, &s[0]), (7 + k * 2, &s[1])]);
        }
        let mut enc = dev.create_command_encoder(&Default::default());
        let go = |enc: &mut wgpu::CommandEncoder, pipe: &wgpu::ComputePipeline, bind: &wgpu::BindGroup| {
            let mut pass = enc.begin_compute_pass(&Default::default());
            pass.set_pipeline(pipe);
            pass.set_bind_group(0, bind, &[]);
            pass.dispatch_workgroups(w.div_ceil(8), h.div_ceil(8), 1);
        };
        go(&mut enc, &self.blend, &bind(&self.blend, &l));
        let mut at = 0;
        if let (Some(n), Some(x)) = (&self.net, &whole) {
            gpu.queue.write_buffer(&self.more[0], 0, &raw(x.albedo.iter().enumerate().map(|(i, c)| [c[0], c[1], c[2], x.cover.get(i).map_or(0.0, |a| (1.0 - a).max(0.0))])));
            gpu.queue.write_buffer(&self.more[1], 0, &raw(x.behind.iter().enumerate().map(|(i, c)| [c[0], c[1], c[2], if x.whole.get(i) == Some(&true) { 1.0 } else { 0.0 }])));
            n.run(&mut enc, &self.turns[0], &me[1], &self.more[0], &self.more[1], x.scale, &self.turns[1])?;
            at = 1;
        }
        for pass in 0..if at == 1 { 0 } else { 5u32 } {
            let un = uniform((1u32 << pass) as f32);
            go(&mut enc, &self.smooth, &bind(&self.smooth, &[(0, &un), (2, &me[1]), (3, &self.turns[at]), (4, &self.turns[1 - at])]));
            at = 1 - at;
        }
        let size = (w * h) as u64 * 16;
        let back = dev.create_buffer(&wgpu::BufferDescriptor { label: Some("reel.back"), size, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        enc.copy_buffer_to_buffer(&self.turns[at], 0, &back, 0, size);
        gpu.queue.submit([enc.finish()]);
        back.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        dev.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| format!("GPU wait failed: {e}"))?;
        let v = back.slice(..).get_mapped_range().map_err(|e| format!("GPU readback failed: {e:?}"))?;
        let f = |b: &[u8]| f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        Ok(v.chunks_exact(16).map(|b| [f(b), f(&b[4..]), f(&b[8..])]).collect())
    }
}
