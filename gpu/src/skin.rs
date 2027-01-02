use crate::film_kit::{bind, fetch, go, raw, uniform};
use crate::live::u32s;
use crate::run::device;
use crate::scan::{scan, spread};
use engine_core_mesh::v::*;
use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock};

const BATCH: u32 = 4096;
const ROOM: u64 = 640 << 20;
const MAP: u64 = 32 << 20;

pub struct Grains<'a> {
    pub x: &'a [V3],
    pub v: Option<&'a [V3]>,
    pub size: &'a [f32],
    pub d: f32,
    pub cell: f32,
}

pub struct Onto<'a> {
    pub first: u32,
    pub slots: u32,
    pub sink: V3,
    pub pos: &'a wgpu::Buffer,
    pub nrm: &'a wgpu::Buffer,
    pub way: Option<&'a wgpu::Buffer>,
}

pub struct Sheet {
    pub pos: Vec<V3>,
    pub nrm: Vec<V3>,
    pub vel: Vec<V3>,
    pub tris: Vec<[u32; 3]>,
}

#[derive(Default)]
struct Bench {
    held: BTreeMap<&'static str, wgpu::Buffer>,
    tops: [Vec<wgpu::Buffer>; 2],
}

static BENCH: Mutex<Option<Bench>> = Mutex::new(None);

fn pipe(dev: &wgpu::Device, name: &'static str) -> &'static wgpu::ComputePipeline {
    static MADE: OnceLock<Mutex<BTreeMap<&'static str, &'static wgpu::ComputePipeline>>> = OnceLock::new();
    let mut l = MADE.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    l.entry(name).or_insert_with(|| {
        let module = dev.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(name), source: wgpu::ShaderSource::Wgsl(include_str!("skin.wgsl").into()) });
        Box::leak(Box::new(dev.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: Some(name), layout: None, module: &module, entry_point: Some(name), compilation_options: Default::default(), cache: crate::pipecache::get() })))
    })
}

impl Bench {
    fn room(&mut self, dev: &wgpu::Device, name: &'static str, size: u64) {
        if self.held.get(name).is_none_or(|b| b.size() < size) {
            self.held.remove(name);
            self.held.insert(name, dev.create_buffer(&wgpu::BufferDescriptor { label: Some(name), size: (size + size / 4).next_multiple_of(16).max(64), usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }));
        }
    }
}

struct Map {
    lo: [i32; 3],
    dims: [u32; 3],
    spot: Vec<u32>,
    list: Vec<[i32; 4]>,
}

fn map(g: &Grains, reach: f32) -> Result<Map, String> {
    let key = |p: f32| ((p / g.cell).floor() as i32).div_euclid(8);
    let boxes: Vec<([i32; 3], [i32; 3])> = g.x.iter().map(|p| (p.map(|c| key(c - reach)), p.map(|c| key(c + reach)))).collect();
    let (lo, hi) = boxes.iter().fold(([i32::MAX; 3], [i32::MIN; 3]), |(l, h), b| (core::array::from_fn(|k| l[k].min(b.0[k])), core::array::from_fn(|k| h[k].max(b.1[k]))));
    let dims: [u32; 3] = core::array::from_fn(|k| hi[k].abs_diff(lo[k]) + 1);
    if dims.iter().map(|d| *d as u64).product::<u64>() * 4 > MAP {
        return Err("The drops are spread too far apart for the graphics card".into());
    }
    let mut spot = vec![0u32; dims.iter().map(|d| *d as usize).product()];
    let at = |x: i32, y: i32, z: i32| (((x - lo[0]) as u32 * dims[1] + (y - lo[1]) as u32) * dims[2] + (z - lo[2]) as u32) as usize;
    for (l, h) in &boxes {
        for x in l[0]..=h[0] {
            for y in l[1]..=h[1] {
                for z in l[2]..=h[2] {
                    spot[at(x, y, z)] = 1;
                }
            }
        }
    }
    let mut list = Vec::new();
    for (i, s) in spot.iter_mut().enumerate().filter(|x| *x.1 > 0) {
        let i = i as u32;
        list.push([lo[0] + (i / dims[2] / dims[1]) as i32, lo[1] + (i / dims[2] % dims[1]) as i32, lo[2] + (i % dims[2]) as i32, 0]);
        *s = list.len() as u32;
    }
    Ok(Map { lo, dims, spot, list })
}

struct Job<'a> {
    g: &'a Grains<'a>,
    m: Map,
    reach: f32,
    fast: f32,
    sink: V3,
    first: u32,
    slots: u32,
    cap: u32,
}

impl Job<'_> {
    fn ask(&self, dev: &wgpu::Device, batch: (u32, u32), k: f32) -> wgpu::Buffer {
        let (lo, d) = (self.m.lo.map(|x| x as u32), self.m.dims);
        let mut u = u32s(&[lo[0], lo[1], lo[2], 0, d[0], d[1], d[2], 0, self.g.x.len() as u32, self.m.list.len() as u32, batch.0, batch.1]);
        u.extend(raw([[self.g.d, self.g.cell, self.reach, self.fast]].into_iter()));
        u.extend(u32s(&[self.first, self.slots, self.cap, self.g.v.is_some() as u32]));
        u.extend(raw([[self.sink[0], self.sink[1], self.sink[2], k]].into_iter()));
        uniform(dev, &u)
    }
}

fn field(b: &mut Bench, gpu: &crate::Gpu, enc: &mut wgpu::CommandEncoder, j: &Job) {
    let dev = &gpu.device;
    let n = j.m.list.len() as u32;
    let nodes = n as u64 * 512;
    let pace = j.g.v.is_some();
    let parts = raw(j.g.x.iter().enumerate().flat_map(|(i, p)| { let v = j.g.v.map_or([0.0; 3], |v| v[i]); [[p[0], p[1], p[2], j.g.size[i]], [v[0], v[1], v[2], 0.0]] }));
    let list = u32s(&j.m.list.iter().flatten().map(|x| *x as u32).collect::<Vec<u32>>());
    let spot = u32s(&j.m.spot);
    for (name, size) in [("parts", parts.len() as u64), ("blocks", list.len() as u64), ("spot", spot.len() as u64), ("field", BATCH.min(n) as u64 * 512 * 32), ("far", nodes * 4), ("pace", if pace { nodes * 8 } else { 64 }), ("cells", nodes * 4), ("faces", nodes * 4), ("total", 64)] {
        b.room(dev, name, size);
    }
    gpu.queue.write_buffer(&b.held["parts"], 0, &parts);
    gpu.queue.write_buffer(&b.held["blocks"], 0, &list);
    gpu.queue.write_buffer(&b.held["spot"], 0, &spot);
    let h = &b.held;
    let mut run = |enc: &mut wgpu::CommandEncoder, name: &'static str, u: &wgpu::Buffer, l: &[(u32, &str)], items: u32| {
        let p = pipe(dev, name);
        let l: Vec<(u32, &wgpu::Buffer)> = std::iter::once((0, u)).chain(l.iter().map(|(k, n)| (*k, &h[*n]))).collect();
        go(enc, p, &bind(dev, p, &l), spread(items.div_ceil(64)));
    };
    for from in (0..n).step_by(BATCH as usize) {
        let many = BATCH.min(n - from);
        let u = j.ask(dev, (from, many), 0.0);
        enc.clear_buffer(&h["field"], 0, Some(many as u64 * 512 * 32));
        run(enc, "splat", &u, &[(1, "parts"), (2, "spot"), (4, "field")], j.g.x.len() as u32);
        run(enc, "resolve", &u, &[(4, "field"), (5, "far"), (6, "pace")], many * 512);
    }
    let u = j.ask(dev, (0, n), 0.0);
    run(enc, "count", &u, &[(2, "spot"), (3, "blocks"), (5, "far"), (7, "cells"), (8, "faces")], n * 512);
    for (k, name) in ["cells", "faces"].into_iter().enumerate() {
        let top = scan(dev, enc, &h[name], n * 512, &mut b.tops[k]);
        enc.copy_buffer_to_buffer(&b.tops[k][top], 0, &h["total"], k as u64 * 4, 4);
    }
}

fn mesh(b: &mut Bench, gpu: &crate::Gpu, enc: &mut wgpu::CommandEncoder, j: &Job, to: &Onto) {
    let dev = &gpu.device;
    let (n, cap) = (j.m.list.len() as u32, j.cap as u64);
    for (name, size) in [("pos", cap * 16), ("way", if j.g.v.is_some() { cap * 16 } else { 64 }), ("nrm", cap * 16), ("tris", cap * 12 + 24), ("sums", cap * 16)] {
        b.room(dev, name, size);
    }
    let h = &b.held;
    let run = |enc: &mut wgpu::CommandEncoder, name: &'static str, k: f32, l: &[(u32, &wgpu::Buffer)], items: u32| {
        let (p, u) = (pipe(dev, name), j.ask(dev, (0, n), k));
        let l: Vec<(u32, &wgpu::Buffer)> = std::iter::once((0, &u)).chain(l.iter().copied()).collect();
        go(enc, p, &bind(dev, p, &l), spread(items.div_ceil(64)));
    };
    run(enc, "points", 0.0, &[(2, &h["spot"]), (3, &h["blocks"]), (5, &h["far"]), (6, &h["pace"]), (7, &h["cells"]), (9, &h["pos"]), (10, &h["way"])], n * 512);
    run(enc, "weave", 0.0, &[(2, &h["spot"]), (3, &h["blocks"]), (5, &h["far"]), (7, &h["cells"]), (8, &h["faces"]), (12, &h["tris"])], n * 512);
    enc.clear_buffer(&h["sums"], 0, None);
    for k in [0.55f32, -0.35, 0.55, -0.35, 0.5] {
        run(enc, "lean", k, &[(9, &h["pos"]), (12, &h["tris"]), (13, &h["sums"]), (14, &h["total"])], j.cap);
        run(enc, "ease", k, &[(9, &h["pos"]), (13, &h["sums"]), (14, &h["total"])], j.cap);
    }
    for k in 0..4 {
        run(enc, "facing", k as f32, &[(9, &h["pos"]), (11, &h["nrm"]), (12, &h["tris"]), (13, &h["sums"]), (14, &h["total"])], j.cap);
        run(enc, "even", k as f32, &[(11, &h["nrm"]), (13, &h["sums"]), (14, &h["total"])], j.cap);
    }
    if to.slots > 0 {
        run(enc, "emit", 0.0, &[(9, &h["pos"]), (11, &h["nrm"]), (12, &h["tris"]), (14, &h["total"]), (15, to.pos), (16, to.nrm)], to.slots);
        if let Some(w) = to.way.filter(|_| j.g.v.is_some()) {
            run(enc, "drift", 0.0, &[(10, &h["way"]), (12, &h["tris"]), (14, &h["total"]), (17, w)], to.slots);
        }
    }
}

fn job<'a>(g: &'a Grains, first: u32, slots: u32, sink: V3) -> Result<Job<'a>, String> {
    let reach = g.d * 2.1;
    let m = map(g, reach)?;
    if m.list.len() as u64 * 512 * 24 > ROOM {
        return Err("The surface needs too much memory on the graphics card".into());
    }
    let fast = g.v.into_iter().flatten().map(|v| dot(*v, *v)).fold(0.0, f32::max).sqrt().max(1e-3);
    Ok(Job { g, m, reach, fast, sink, first, slots, cap: slots })
}

pub fn weave(g: &Grains, to: &Onto) -> Result<(), String> {
    let gpu = device()?;
    let j = job(g, to.first, to.slots, to.sink)?;
    let mut l = BENCH.lock().unwrap_or_else(|e| e.into_inner());
    let b = l.get_or_insert_with(Bench::default);
    let mut enc = gpu.device.create_command_encoder(&Default::default());
    field(b, gpu, &mut enc, &j);
    mesh(b, gpu, &mut enc, &j, to);
    gpu.queue.submit([enc.finish()]);
    Ok(())
}

pub fn sheet(g: &Grains) -> Result<Sheet, String> {
    let gpu = device()?;
    let mut j = job(g, 0, 0, [0.0; 3])?;
    let mut l = BENCH.lock().unwrap_or_else(|e| e.into_inner());
    let b = l.get_or_insert_with(Bench::default);
    let mut enc = gpu.device.create_command_encoder(&Default::default());
    field(b, gpu, &mut enc, &j);
    gpu.queue.submit([enc.finish()]);
    let total = fetch(gpu, &[&b.held["total"]])?;
    let word = |b: &[u8], i: usize| u32::from_le_bytes([b[i * 4], b[i * 4 + 1], b[i * 4 + 2], b[i * 4 + 3]]);
    let (nv, nt) = (word(&total[0], 0) as usize, word(&total[0], 1) as usize);
    j.cap = nv.max(nt).max(1) as u32;
    let mut enc = gpu.device.create_command_encoder(&Default::default());
    let none = b.held["total"].clone();
    mesh(b, gpu, &mut enc, &j, &Onto { first: 0, slots: 0, sink: [0.0; 3], pos: &none, nrm: &none, way: None });
    gpu.queue.submit([enc.finish()]);
    let got = fetch(gpu, &[&b.held["pos"], &b.held["nrm"], &b.held["tris"], &b.held["way"]])?;
    let vec = |b: &[u8], n: usize| (0..n).map(|i| [0, 1, 2].map(|k| f32::from_bits(word(b, i * 4 + k)))).collect::<Vec<V3>>();
    Ok(Sheet { pos: vec(&got[0], nv), nrm: vec(&got[1], nv).into_iter().map(|n| norm_or(n, Y)).collect(), vel: if g.v.is_some() { vec(&got[3], nv) } else { Vec::new() }, tris: (0..nt).map(|t| [0, 1, 2].map(|k| word(&got[2], t * 3 + k))).collect() })
}

pub fn rest() {
    *BENCH.lock().unwrap_or_else(|e| e.into_inner()) = None;
}
