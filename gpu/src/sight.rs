use super::film_kit::{bind_all, go, half, peek, store, uniform};
use super::live::{Live, u32s};
use super::run::device;
use super::{Needs, shader_parts};
use engine_core_mesh::v::*;
use engine_core_trace::reel::{Dot, Flat, Look};
use engine_core_trace::{Camera, par};
use std::sync::OnceLock;

static PIPES: [OnceLock<wgpu::ComputePipeline>; 2] = [const { OnceLock::new() }; 2];
const BAND: u64 = 48 << 20;
const SIZE: usize = 36;

fn open(b: &[u8], (o, d): (V3, V3)) -> Dot {
    let word = |i: usize| u32::from_le_bytes([b[i * 4], b[i * 4 + 1], b[i * 4 + 2], b[i * 4 + 3]]);
    let small = |i: usize| half(word(i / 2).wrapping_shr(i as u32 % 2 * 16) as u16);
    let part = |i: usize, k: usize| b[i * 4 + k] as f32 / 255.0;
    let n = [0, 16].map(|k| ((word(2) >> k) as u16 as i16 as f32 / 32767.0).max(-1.0));
    let up = 1.0 - n[0].abs() - n[1].abs();
    let n = if up >= 0.0 { [n[0], n[1], up] } else { [(1.0 - n[1].abs()).copysign(n[0]), (1.0 - n[0].abs()).copysign(n[1]), up] };
    Dot { alb: [small(0), small(1), small(2)], glow: small(3), n: norm_or(n, [0.0; 3]), z: f32::from_bits(word(3)), p: madd(o, d, f32::from_bits(word(4))), id: word(5) & 0x7fff_ffff, hair: word(5) >> 31 == 1, veil: word(6) & 0xff_ffff, shut: part(6, 3), stain: [part(7, 0), part(7, 1), part(7, 2)], shine: part(7, 3), lit: part(8, 0), rough: part(8, 1), metal: part(8, 2), wet: part(8, 3) }
}

impl Live {
    pub fn sight(&self, l: &Look, cam: &Camera, flats: &[Option<Flat>], all: &mut [Dot]) -> Result<(), String> {
        let gpu = device()?;
        let dev = &gpu.device;
        let fur = self.needs.fur;
        let pipe = PIPES[fur as usize].get_or_init(|| crate::pipecache::kernel(dev, shader_parts(Needs { fur, ..Needs::default() }) + include_str!("sight.wgsl")));
        let (mut info, mut px) = (vec![[0u32; 4]; flats.len().max(1) * 2], Vec::new());
        for (i, f) in flats.iter().enumerate().filter_map(|(i, f)| Some((i, f.as_ref()?))) {
            let first = info.len() as u32;
            for (w, h, own) in &f.mips {
                info.push([px.len() as u32, *w, *h, 0]);
                px.extend_from_slice(own);
            }
            (info[i * 2], info[i * 2 + 1]) = ([first, f.mips.len() as u32, px.len() as u32, f.tones.len() as u32], [f.full.to_bits(), 0, 0, 0]);
            px.extend_from_slice(&f.tones);
        }
        let info = store(dev, "sight.flats", &u32s(info.as_flattened()));
        let px = store(dev, "sight.px", &crate::film_kit::raw(px.iter().map(|c| [c[0], c[1], c[2], 0.0])));
        let (bw, bh) = (self.w * l.aa, self.h * l.aa);
        let each = bw as u64 * SIZE as u64;
        let rows = ((BAND / each).max(8) as u32 / 8 * 8).min(bh.next_multiple_of(8));
        let out = dev.create_buffer(&wgpu::BufferDescriptor { label: Some("sight.dots"), size: each * rows as u64, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC, mapped_at_creation: false });
        let size = self.bounds.1.iter().zip(self.bounds.0).map(|(a, b)| (a - b) * (a - b)).sum::<f32>().sqrt();
        for y in (0..bh).step_by(rows as usize) {
            let f = f32::to_bits;
            let ask = uniform(dev, &u32s(&[y, rows, 0, l.seed, f(l.wide), f(l.soft), f(l.reach), f(l.glass), f(l.rays as f32), f(l.grain), f(0.02 * size), f(l.aa as f32), f(l.key[0]), f(l.key[1]), f(l.key[2]), 0]));
            let used = |i: u32| matches!(i, 1..=11 | 22..=25);
            let mut list: Vec<(u32, &wgpu::Buffer)> = self.named.iter().filter(|x| used(x.0)).map(|(i, b)| (*i, b)).collect();
            list.extend([(30, &ask), (31, &info), (32, &px), (33, &out)]);
            let mut enc = dev.create_command_encoder(&Default::default());
            go(&mut enc, pipe, &bind_all(dev, pipe, Some(&self.tlas), &list), (bw.div_ceil(8), rows.div_ceil(8)));
            gpu.queue.submit([enc.finish()]);
            let many = rows.min(bh - y) as usize * bw as usize;
            let part = &mut all[(y * bw) as usize..][..many];
            peek(gpu, &[&out], |b| par::fill(part, bw as usize, &|r, line| for (x, dot) in line.iter_mut().enumerate() {
                let ray = cam.ray((x as f32 + 0.5) / bw as f32 * 2.0 - 1.0, 1.0 - ((y + r) as f32 + 0.5) / bh as f32 * 2.0, self.w as f32 / self.h as f32);
                *dot = open(&b[0][(r as usize * bw as usize + x) * SIZE..], ray);
            }))?;
        }
        Ok(())
    }
}
