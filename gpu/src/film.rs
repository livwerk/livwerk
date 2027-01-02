use super::film_kit::{self as kit, Pipes, bind, cam4, go, raw, uniform};
use super::live::{Live, u32s};
use super::net::Net;
use super::run::device;
use engine_core_mesh::v::*;
use engine_core_trace::reel::{COAT, LIVE, RIGID, SLOTS, Shown, Step};
use engine_core_trace::{Backdrop, Camera, Display, Frame, Setup};
use std::sync::{Arc, Mutex};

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

const STILL: f32 = 128.0;
const QUICK: f32 = 6.0;

struct Slot {
    a: wgpu::Buffer,
    b: wgpu::Buffer,
    c: wgpu::Buffer,
    spot: wgpu::Buffer,
    behind: wgpu::Buffer,
    tris: Option<wgpu::Buffer>,
    pts: Option<wgpu::Buffer>,
    flow: Option<wgpu::Buffer>,
    kinds: Option<wgpu::Buffer>,
    step: Option<Step>,
}

pub struct Film {
    size: (u32, u32),
    slots: Vec<Slot>,
    spare: [wgpu::Buffer; 4],
    turns: [wgpu::Buffer; 2],
    more: [wgpu::Buffer; 2],
    moves: Option<wgpu::Buffer>,
    none: wgpu::Buffer,
    pipes: Pipes,
    net: Option<Arc<Net>>,
    soft: u32,
    last: usize,
}

impl Film {
    pub fn new(w: u32, h: u32, ai: bool) -> Result<Film, String> {
        let dev = &device()?.device;
        let px = (w * h) as u64;
        let (store, src, dst) = (wgpu::BufferUsages::STORAGE, wgpu::BufferUsages::COPY_SRC, wgpu::BufferUsages::COPY_DST);
        let make = |label: &str, size: u64| dev.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size, usage: store | src | dst, mapped_at_creation: false });
        let scope = dev.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let film = Film {
            size: (w, h),
            slots: (0..SLOTS).map(|_| Slot { a: make("film.a", px * 16), b: make("film.b", px * 16), c: make("film.c", px * 8), spot: make("film.spot", px * 8), behind: make("film.behind", px * 8), tris: None, pts: None, flow: None, kinds: None, step: None }).collect(),
            spare: [make("film.a", px * 16), make("film.b", px * 16), make("film.c", px * 8), make("film.behind", px * 8)],
            turns: [make("film.x", px * 16), make("film.y", px * 16)],
            more: [make("film.alb", px * 16), make("film.back", px * 16)],
            moves: None,
            none: make("film.none", 256),
            pipes: Pipes::default(),
            net: if ai { net(w, h) } else { None },
            soft: 0,
            last: 0,
        };
        match pollster::block_on(scope.pop()) {
            Some(_) => Err(format!("A film of {w} × {h} does not fit into the memory of this graphics card")),
            None => Ok(film),
        }
    }

    pub fn smart(&self) -> bool {
        self.net.is_some()
    }

    pub fn mark(&mut self, live: &Live, slot: usize) -> Result<(), String> {
        let gpu = device()?;
        let (pos, (first, many), pts) = live.shape();
        self.soft = first;
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        let mut keep = |to: &mut Option<wgpu::Buffer>, from: &wgpu::Buffer, off: u64, size: u64| {
            if to.as_ref().is_none_or(|b| b.size() != size) {
                *to = Some(gpu.device.create_buffer(&wgpu::BufferDescriptor { label: Some("film.past"), size, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }));
            }
            if let Some(b) = to {
                enc.copy_buffer_to_buffer(from, off, b, 0, size);
            }
        };
        let me = &mut self.slots[slot];
        if many > 0 {
            keep(&mut me.tris, pos, first as u64 * 48, many as u64 * 48);
        }
        if let Some(p) = pts {
            keep(&mut me.pts, p, 0, p.size());
        }
        if let Some(w) = live.way() {
            keep(&mut me.flow, w, 0, w.size());
        }
        gpu.queue.submit([enc.finish()]);
        Ok(())
    }

    pub fn take(&mut self, live: &Live, slot: usize, set: &Setup, mut step: Step, photo: Option<&[V3]>) -> Result<(), String> {
        let gpu = device()?;
        let dev = &gpu.device;
        let (w, h) = self.size;
        for (obj, [first, segs]) in live.coats() {
            if let Some(k) = step.kinds.get_mut(obj as usize) {
                *k = [COAT | k[0] & LIVE, first, segs, 0];
            }
        }
        let (accs, env, done) = live.taken();
        let me = &mut self.slots[slot];
        me.kinds = Some(kit::store(dev, "film.kinds", &u32s(step.kinds.iter().flatten().copied().collect::<Vec<u32>>().as_slice())));
        let hairy = step.kinds.iter().any(|k| k[0] & 7 == COAT);
        let sky = &set.sky;
        let (top, low, kind) = match set.backdrop { Backdrop::Gradient(a, b) => (a, b, 0.0), Backdrop::Env => ([0.0; 3], [0.0; 3], 1.0) };
        let q = |v: V3, k: f32| [v[0], v[1], v[2], k];
        let (e, ef) = sky.map.as_ref().map_or(([0.0; 4], [0.0; 4]), |m| ([m.w as f32, m.h as f32, 0.0, 0.0], [m.power, m.cs.0, m.cs.1, 0.0]));
        let f = &set.fog;
        let mut u = raw(cam4(&step.cam).into_iter());
        u.extend(u32s(&[w, h, done.max(1), photo.is_some() as u32 | (hairy as u32) << 1]));
        u.extend(raw([q(top, kind), q(low, 0.0), q(sky.env[0], 0.0), q(sky.env[1], 0.0), q(sky.env[2], 0.0), e, ef, [f.density, f.start, f.low, f.height], [f.falloff, f.vols.len() as f32, f.on() as u32 as f32, 0.0]].into_iter()));
        let u = uniform(dev, &u);
        let vols = kit::store(dev, "film.vols", &raw(f.vols.iter().flat_map(|v| [q(v.at, v.density), q(v.size, v.wisp), q(v.color, 0.0)]).chain([[0.0; 4]; 3])));
        let photo = photo.map(|p| kit::store(dev, "film.photo", &raw(p.iter().map(|c| q(*c, 1.0)))));
        let pipe = self.pipes.get(dev, "take");
        let b = bind(dev, pipe, &[(0, &u), (1, &accs[0]), (2, &accs[1]), (3, &accs[2]), (4, &accs[3]), (5, env), (6, &vols), (7, photo.as_ref().unwrap_or(&self.none)), (8, me.kinds.as_ref().unwrap_or(&self.none)), (9, &me.a), (10, &me.b), (11, &me.c), (12, &me.spot), (13, &me.behind)]);
        let mut enc = dev.create_command_encoder(&Default::default());
        go(&mut enc, pipe, &b, (w.div_ceil(8), h.div_ceil(8)));
        gpu.queue.submit([enc.finish()]);
        me.step = Some(step);
        Ok(())
    }

    fn rel(&self, dev: &wgpu::Device, slot: usize, near: &[(usize, f32)]) -> Option<wgpu::Buffer> {
        let home: Vec<Option<Xf>> = self.slots[slot].step.as_ref()?.at.iter().map(|x| x.inverse()).collect();
        let l: Vec<[f32; 4]> = near.iter().filter_map(|n| self.slots[n.0].step.as_ref()).flat_map(|s| home.iter().zip(&s.at).flat_map(|(b, x)| {
            let (x, ok) = b.map_or((Xf::ID, 0.0), |b| (x.mul(b), 1.0));
            [[x.x[0], x.x[1], x.x[2], ok], [x.y[0], x.y[1], x.y[2], 0.0], [x.z[0], x.z[1], x.z[2], 0.0], [x.t[0], x.t[1], x.t[2], 0.0]]
        })).collect();
        Some(kit::store(dev, "film.rel", &raw(l.into_iter())))
    }

    pub fn settle(&mut self, slot: usize, was: Option<usize>, weight: f32) -> Result<(), String> {
        let gpu = device()?;
        let dev = &gpu.device;
        let (w, h) = self.size;
        let near: Vec<(usize, f32)> = was.map(|k| (k, 1.0)).into_iter().collect();
        let mut enc = dev.create_command_encoder(&Default::default());
        let stirred = self.aims(&mut enc, dev, slot, &near);
        let missing = || "The film lost a frame".to_string();
        let rel = self.rel(dev, slot, &near).ok_or_else(missing)?;
        let (me, past) = (&self.slots[slot], &self.slots[was.unwrap_or(slot)]);
        let (now, then) = (me.step.as_ref().ok_or_else(missing)?, past.step.as_ref().ok_or_else(missing)?);
        let mut v = raw(cam4(&now.cam).into_iter().chain(cam4(&then.cam)));
        v.extend(u32s(&[w, h, near.len() as u32, 0]));
        v.extend(raw([[stirred as u32 as f32, STILL, QUICK, weight]].into_iter()));
        let u = uniform(dev, &v);
        let pipe = self.pipes.get(dev, "settle");
        let b = bind(dev, pipe, &[(0, &u), (1, &me.a), (2, &me.b), (3, &me.c), (4, &me.behind), (5, &rel), (6, self.moves.as_ref().filter(|_| stirred).unwrap_or(&self.none)), (7, &past.a), (8, &past.b), (9, &past.c), (10, &past.behind), (11, &self.spare[0]), (12, &self.spare[1]), (13, &self.spare[2]), (14, &self.spare[3]), (15, me.kinds.as_ref().unwrap_or(&self.none))]);
        go(&mut enc, pipe, &b, (w.div_ceil(8), h.div_ceil(8)));
        gpu.queue.submit([enc.finish()]);
        let (me, [a, b, c, behind]) = (&mut self.slots[slot], &mut self.spare);
        [(&mut me.a, a), (&mut me.b, b), (&mut me.c, c), (&mut me.behind, behind)].into_iter().for_each(|(x, y)| std::mem::swap(x, y));
        Ok(())
    }

    fn aims(&mut self, enc: &mut wgpu::CommandEncoder, dev: &wgpu::Device, slot: usize, near: &[(usize, f32)]) -> bool {
        let stirred = self.slots[slot].step.as_ref().is_some_and(|s| s.kinds.iter().any(|k| k[0] & 7 != RIGID));
        if !stirred || near.is_empty() {
            return false;
        }
        let (w, h) = self.size;
        let size = (w * h) as u64 * 16 * (SLOTS as u64 - 1);
        self.moves.get_or_insert_with(|| dev.create_buffer(&wgpu::BufferDescriptor { label: Some("film.moves"), size, usage: wgpu::BufferUsages::STORAGE, mapped_at_creation: false }));
        let pipe = self.pipes.get(dev, "aim");
        let (Some(moves), me) = (&self.moves, &self.slots[slot]) else { return false };
        let Some(step) = &me.step else { return false };
        for (j, (to, _)) in near.iter().enumerate() {
            let to = &self.slots[*to];
            let mut u = raw(cam4(&step.cam).into_iter());
            u.extend(u32s(&[w, h, j as u32, self.soft]));
            u.extend(raw([[to.step.as_ref().map_or(0.0, |s| s.time - step.time), 0.0, 0.0, 0.0]].into_iter()));
            let u = uniform(dev, &u);
            let or = |b: &Option<wgpu::Buffer>| b.clone().unwrap_or_else(|| self.none.clone());
            let b = bind(dev, pipe, &[(0, &u), (1, &me.a), (2, &me.b), (3, &me.spot), (4, &or(&me.kinds)), (5, &or(&me.tris)), (6, &or(&to.tris)), (7, &or(&me.pts)), (8, &or(&to.pts)), (9, &or(&me.flow)), (10, moves)]);
            go(enc, pipe, &b, (w.div_ceil(8), h.div_ceil(8)));
        }
        true
    }

    pub fn clean(&mut self, slot: usize, near: &[(usize, f32)], strength: f32, scale: f32, foggy: bool) -> Result<(), String> {
        let gpu = device()?;
        let dev = &gpu.device;
        let (w, h) = self.size;
        let wide = (w.div_ceil(8), h.div_ceil(8));
        let mut enc = dev.create_command_encoder(&Default::default());
        let stirred = self.aims(&mut enc, dev, slot, near);
        let missing = || "The film lost a frame".to_string();
        let step = self.slots[slot].step.as_ref().ok_or_else(missing)?;
        let blank = cam4(&step.cam);
        let past: Vec<&Step> = near.iter().map(|n| self.slots[n.0].step.as_ref().ok_or_else(missing)).collect::<Result<_, _>>()?;
        let many = step.at.len().max(1);
        let weights = [0, 1, 2, 3].map(|k| near.get(k).map_or(0.0, |n| n.1));
        let cams: Vec<[f32; 4]> = (0..4).flat_map(|k| past.get(k).map_or(blank, |s| cam4(&s.cam))).collect();
        let ask = |pass: f32| {
            let mut v = u32s(&[w, h, near.len() as u32, many as u32]);
            v.extend(raw([[pass, strength, stirred as u32 as f32, 0.0]].into_iter().chain(blank).chain(cams.iter().copied()).chain([weights])));
            uniform(dev, &v)
        };
        let rel = self.rel(dev, slot, near).ok_or_else(missing)?;
        let first = ask(1.0);
        let me = &self.slots[slot];
        let mut l: Vec<(u32, &wgpu::Buffer)> = vec![(0, &first), (1, &me.a), (2, &me.b), (4, &self.turns[0]), (5, &rel), (14, self.moves.as_ref().filter(|_| stirred).unwrap_or(&self.none))];
        for k in 0..4u32 {
            let s = near.get(k as usize).map_or(me, |n| &self.slots[n.0]);
            l.extend([(6 + k * 2, &s.a), (7 + k * 2, &s.b)]);
        }
        let pipe = self.pipes.get(dev, "blend");
        go(&mut enc, pipe, &bind(dev, pipe, &l), wide);
        let mut v = raw(blank.into_iter().chain(cams.iter().copied()));
        v.extend(u32s(&[w, h, near.len() as u32, foggy as u32]));
        v.extend(raw([weights].into_iter()));
        let v = uniform(dev, &v);
        let none = &self.none;
        let mut l: Vec<(u32, &wgpu::Buffer)> = vec![(0, &v), (1, me.kinds.as_ref().unwrap_or(none)), (2, &self.more[0]), (3, &self.more[1]), (4, &me.a), (5, &me.b), (6, &me.c), (7, &me.behind)];
        for k in 0..4u32 {
            let s = near.get(k as usize).map_or(me, |n| &self.slots[n.0]);
            l.extend([(8 + k * 4, &s.a), (9 + k * 4, &s.b), (10 + k * 4, &s.c), (11 + k * 4, &s.behind)]);
        }
        let pipe = self.pipes.get(dev, "calm");
        go(&mut enc, pipe, &bind(dev, pipe, &l), wide);
        self.last = 0;
        match &self.net {
            Some(n) if strength > 0.0 => {
                n.run(&mut enc, &self.turns[0], &me.b, &self.more[0], &self.more[1], scale, &self.turns[1])?;
                self.last = 1;
            }
            _ => {
                for pass in 0..if strength > 0.0 { 5u32 } else { 0 } {
                    let u = ask((1u32 << pass) as f32);
                    let pipe = self.pipes.get(dev, "smooth_");
                    go(&mut enc, pipe, &bind(dev, pipe, &[(0, &u), (2, &me.b), (3, &self.turns[self.last]), (4, &self.turns[1 - self.last])]), wide);
                    self.last = 1 - self.last;
                }
                let pipe = self.pipes.get(dev, "whole");
                go(&mut enc, pipe, &bind(dev, pipe, &[(0, &v), (1, &self.turns[self.last]), (2, &self.more[0]), (3, &self.more[1]), (4, &self.turns[1 - self.last])]), wide);
                self.last = 1 - self.last;
            }
        }
        gpu.queue.submit([enc.finish()]);
        Ok(())
    }

    pub fn frame(&self, slot: usize) -> Result<Frame, String> {
        let gpu = device()?;
        let me = &self.slots[slot];
        let [rgb, a, b, c] = <[Vec<u8>; 4]>::try_from(kit::fetch(gpu, &[&self.turns[self.last], &me.a, &me.b, &me.c])?).map_err(|_| "GPU readback failed")?;
        let at = |b: &[u8], i: usize| f32::from_le_bytes([b[i * 4], b[i * 4 + 1], b[i * 4 + 2], b[i * 4 + 3]]);
        let n = (self.size.0 * self.size.1) as usize;
        let alpha = (0..n).map(|i| kit::half(u16::from_le_bytes([c[i * 8 + 6], c[i * 8 + 7]]))).collect();
        Ok(Frame { w: self.size.0, h: self.size.1, rgb: (0..n).map(|i| [at(&rgb, i * 4), at(&rgb, i * 4 + 1), at(&rgb, i * 4 + 2)]).collect(), alpha, albedo: Vec::new(), normal: Vec::new(), depth: (0..n).map(|i| at(&a, i * 4 + 3)).collect(), id: (0..n).map(|i| at(&b, i * 4 + 3).abs() as u32).collect() })
    }

    pub fn show(&self, slot: usize, d: &Display, cam: &Camera, auto: f32) -> Result<Shown, String> {
        let gpu = device()?;
        let dev = &gpu.device;
        let (w, h) = self.size;
        let mut enc = dev.create_command_encoder(&Default::default());
        let result = self.turns[self.last].clone();
        let glow = self.more[0].clone();
        if d.glow > 0.0 {
            let me = &self.slots[slot];
            let scratch = [self.turns[1 - self.last].clone(), self.more[1].clone()];
            kit::glow(&self.pipes, dev, &mut enc, self.size, &kit::Glow { from: &result, scratch: &scratch, out: &glow, a: &me.a, c: &me.c, gain: d.exposure, auto, above: d.glow_at, wide: d.glow_mm, tan: cam.tan_half });
        }
        let me = &self.slots[slot];
        let mut u = u32s(&[w, h, 0, 0]);
        u.extend(raw([[d.exposure, d.contrast, d.shoulder, d.white], [d.temp, d.tint, d.lift, d.saturation], [d.vignette, d.grain, 0.0, d.agx as u32 as f32], [auto, d.glow, 0.0, 0.0]].into_iter()));
        let u = uniform(dev, &u);
        let px = (w * h) as u64;
        let out = [4u64, 8].map(|k| dev.create_buffer(&wgpu::BufferDescriptor { label: Some("film.shown"), size: px * k, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC, mapped_at_creation: false }));
        let pipe = self.pipes.get(dev, "show");
        go(&mut enc, pipe, &bind(dev, pipe, &[(0, &u), (1, &result), (2, &glow), (3, &me.a), (4, &me.b), (5, &out[0]), (6, &out[1])]), (w.div_ceil(8), h.div_ceil(8)));
        gpu.queue.submit([enc.finish()]);
        let [shown, seen] = <[Vec<u8>; 2]>::try_from(kit::fetch(gpu, &[&out[0], &out[1]])?).map_err(|_| "GPU readback failed")?;
        let word = |b: &[u8]| [b[0], b[1], b[2], b[3]];
        Ok(Shown { px: shown.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect(), id: seen.chunks_exact(8).map(|p| u32::from_le_bytes(word(p))).collect(), depth: seen.chunks_exact(8).map(|p| f32::from_le_bytes(word(&p[4..]))).collect() })
    }
}
