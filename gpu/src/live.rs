use super::coat::Pelt;
use super::pack::{self, Packed};
use super::run::{device, traced};
use super::{Needs, Soup, shader_source};
use engine_core_mesh::v::*;
use engine_core_trace::reel::KEYS;
use engine_core_trace::{Frame, Scene, Shot};
use std::sync::OnceLock;
use wgpu::util::DeviceExt;

static PIPES: [OnceLock<wgpu::ComputePipeline>; 16] = [const { OnceLock::new() }; 16];
pub(super) static POSE: OnceLock<wgpu::ComputePipeline> = OnceLock::new();
const POSE_RUN: u32 = 256 * 60_000;
const BAND_PX: u32 = 1 << 18;

pub(super) struct Part {
    live: bool,
    blas: wgpu::Blas,
    geos: Vec<(u32, wgpu::BlasTriangleGeometrySizeDescriptor)>,
}

pub struct Live {
    pub(super) w: u32,
    pub(super) h: u32,
    pub(super) bounds: (V3, V3),
    pub(super) bump: bool,
    pub(super) cuts: [u32; 4],
    pub(super) still: u32,
    pub(super) slot: Vec<u32>,
    pub(super) params: wgpu::Buffer,
    pub(super) lamps: wgpu::Buffer,
    pub(super) mats: wgpu::Buffer,
    pub(super) pos: wgpu::Buffer,
    pub(super) env: wgpu::Buffer,
    pub(super) rest: [wgpu::Buffer; 2],
    pub(super) xf: wgpu::Buffer,
    pub(super) skin: wgpu::Buffer,
    pub(super) mix: wgpu::Buffer,
    pub(super) many: u32,
    pub(super) way: Option<wgpu::Buffer>,
    pub(super) pose: Vec<(u32, wgpu::BindGroup)>,
    pub(super) accs: Vec<wgpu::Buffer>,
    pub(super) named: Vec<(u32, wgpu::Buffer)>,
    pub(super) parts: Vec<Part>,
    pub(super) tlas: wgpu::Tlas,
    pub(super) binds: Vec<(u32, wgpu::BindGroup)>,
    pub(super) pace: (usize, u32),
    pub(super) done: u32,
    pub(super) sea: Option<pack::Sea>,
    pub(super) pelt: Option<Pelt>,
    pub(super) needs: Needs,
}

pub fn u32s(v: &[u32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

pub fn f32s(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

pub(super) fn raw_xf(l: &[Xf]) -> Vec<u8> {
    f32s(&l.iter().flat_map(|x| [x.x, x.y, x.z, x.t]).flat_map(|v| [v[0], v[1], v[2], 0.0]).collect::<Vec<f32>>())
}

fn fits(sc: &Scene, lim: wgpu::Limits) -> Result<(), String> {
    let most = (lim.max_storage_buffer_binding_size as u64).min(lim.max_buffer_size);
    let size = |i: usize| { let (w, h) = sc.texs[i].size(); w as u64 * h as u64 * 4 };
    let all: u64 = (0..sc.texs.len()).map(size).sum();
    if all <= most {
        return Ok(());
    }
    let mut seen = std::collections::HashSet::new();
    let mut by: Vec<(u64, &str)> = sc.mats.iter().map(|m| ([m.base_tex, m.normal_tex, m.data_tex, m.emit_tex].into_iter().flatten().filter(|i| seen.insert(*i)).map(|i| size(i as usize)).sum(), m.name.as_str())).collect();
    by.sort_by_key(|x| std::cmp::Reverse(x.0));
    let big: Vec<String> = by.iter().take(5).map(|(n, name)| format!("{name} {} MB", n >> 20)).collect();
    Err(format!("The textures of this scene need {} MB, and this graphics card takes at most {} MB. The largest materials: {}. Give them a smaller size in look({{ …, size: 1024 }}), or render a smaller picture", all >> 20, most >> 20, big.join(", ")))
}

impl Live {
    pub fn new(shot: &Shot, soup: &Soup, sc: &Scene, w: u32, h: u32) -> Result<Live, String> {
        let gpu = traced()?;
        let dev = &gpu.device;
        fits(sc, dev.limits())?;
        let p: Packed = pack::pack(shot, soup, sc, w, h);
        let scope = dev.push_error_scope(wgpu::ErrorFilter::Validation);
        let pelt = if soup.coats.is_empty() && soup.hair.is_empty() { None } else { Some(Pelt::new(gpu, soup.coats, soup.hair)?) };
        let storage = |label: &str, bytes: &[u8], extra: wgpu::BufferUsages| dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents: bytes, usage: wgpu::BufferUsages::STORAGE | extra });
        let (none, dst) = (wgpu::BufferUsages::empty(), wgpu::BufferUsages::COPY_DST);
        let pos = storage("gpu_trace.pos", &f32s(&p.pos), wgpu::BufferUsages::BLAS_INPUT | wgpu::BufferUsages::COPY_SRC | dst);
        let nrm = storage("gpu_trace.nrm", &f32s(&p.nrm), dst);
        let lamps = storage("gpu_trace.lamps", &f32s(&p.lamps), dst);
        let stirs = p.cuts[2] + p.cuts[3] > 0;
        let still = if stirs { (p.cuts[0] + p.cuts[1]) * 3 } else { 0 };
        let mine = p.cuts.iter().sum::<u32>() as usize * 12;
        let rest = [("gpu_trace.rest_pos", &p.pos), ("gpu_trace.rest_nrm", &p.nrm)].map(|(label, v)| storage(label, &f32s(if stirs { &v[still as usize * 4..mine] } else { &v[..12] }), dst));
        let many = soup.parts.iter().map(|q| q.base + q.idx.iter().max().map_or(0, |v| v + 1)).max().unwrap_or(0);
        let mut corner = vec![0u32; (p.cuts.iter().sum::<u32>() * 3 - still).max(1) as usize];
        for q in soup.parts {
            for (t, v) in q.idx.chunks_exact(3).enumerate() {
                let at = (p.slot[q.first as usize + t] * 3).checked_sub(still).ok_or("A bending piece is not marked as moving")? as usize;
                (0..3).for_each(|k| corner[at + k] = q.base + v[k] + 1);
            }
        }
        let corner = storage("gpu_trace.corner", &u32s(&corner), none);
        let skin = dev.create_buffer(&wgpu::BufferDescriptor { label: Some("gpu_trace.skin"), size: many.max(1) as u64 * 32 * KEYS as u64, usage: wgpu::BufferUsages::STORAGE | dst, mapped_at_creation: false });
        let mix = dev.create_buffer(&wgpu::BufferDescriptor { label: Some("gpu_trace.mix"), size: 16, usage: wgpu::BufferUsages::UNIFORM | dst, mapped_at_creation: false });
        let insts = storage("gpu_trace.insts", &u32s(&p.insts), none);
        let objs = soup.obj.iter().max().map_or(1, |x| x + 1) as usize;
        let xf = storage("gpu_trace.xf", &raw_xf(&vec![Xf::ID; objs]), dst);
        let bufs = [
            storage("gpu_trace.uv", &f32s(&p.uv), none),
            storage("gpu_trace.col", &u32s(&p.col), none),
            storage("gpu_trace.meta", &u32s(&p.meta), none),
            storage("gpu_trace.mats", &u32s(&p.mats), dst),
            storage("gpu_trace.pats", &u32s(&p.pats), none),
            storage("gpu_trace.texinfo", &u32s(&p.texinfo), none),
            storage("gpu_trace.texels", &u32s(&p.texels), none),
            storage("gpu_trace.lut", &f32s(&p.lut), none),
        ];
        let envs = [
            storage("gpu_trace.env_px", &f32s(&p.env_px), none),
            storage("gpu_trace.env_rows", &f32s(&p.env_rows), none),
            storage("gpu_trace.env_cols", &f32s(&p.env_cols), none),
            storage("gpu_trace.fogv", &f32s(&p.fogv), dst),
        ];
        let params = dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("gpu_trace.params"), contents: &u32s(&p.params), usage: wgpu::BufferUsages::UNIFORM | dst });
        let fast = wgpu::AccelerationStructureFlags::PREFER_FAST_TRACE;
        let build = wgpu::AccelerationStructureUpdateMode::Build;
        let first = [0, p.cuts[0], p.cuts[0] + p.cuts[1], p.cuts[0] + p.cuts[1] + p.cuts[2]];
        let mut parts: Vec<Part> = [0usize, 2]
            .into_iter()
            .filter(|k| p.cuts[*k] + p.cuts[k + 1] > 0)
            .map(|k| {
                let geos: Vec<(u32, wgpu::BlasTriangleGeometrySizeDescriptor)> = [(k, wgpu::AccelerationStructureGeometryFlags::OPAQUE), (k + 1, wgpu::AccelerationStructureGeometryFlags::empty())]
                    .into_iter()
                    .filter(|(i, _)| p.cuts[*i] > 0)
                    .map(|(i, flags)| (first[i], wgpu::BlasTriangleGeometrySizeDescriptor { vertex_format: wgpu::VertexFormat::Float32x3, vertex_count: p.cuts[i] * 3, index_format: None, index_count: None, flags }))
                    .collect();
                let descriptors = geos.iter().map(|g| g.1.clone()).collect();
                Part { live: k > 0, blas: dev.create_blas(&wgpu::CreateBlasDescriptor { label: Some("gpu_trace.blas"), flags: fast, update_mode: build }, wgpu::BlasGeometrySizeDescriptors::Triangles { descriptors }), geos }
            })
            .collect();
        let flat = parts.len();
        parts.extend(p.kinds.iter().map(|k| {
            let geos: Vec<(u32, wgpu::BlasTriangleGeometrySizeDescriptor)> = [(k[0], k[1], wgpu::AccelerationStructureGeometryFlags::OPAQUE), (k[0] + k[1], k[2], wgpu::AccelerationStructureGeometryFlags::empty())]
                .into_iter()
                .filter(|x| x.1 > 0)
                .map(|(from, n, flags)| (from, wgpu::BlasTriangleGeometrySizeDescriptor { vertex_format: wgpu::VertexFormat::Float32x3, vertex_count: n * 3, index_format: None, index_count: None, flags }))
                .collect();
            let descriptors = geos.iter().map(|g| g.1.clone()).collect();
            Part { live: false, blas: dev.create_blas(&wgpu::CreateBlasDescriptor { label: Some("gpu_trace.kind"), flags: fast, update_mode: build }, wgpu::BlasGeometrySizeDescriptors::Triangles { descriptors }), geos }
        }));
        let mut tlas = dev.create_tlas(&wgpu::CreateTlasDescriptor { label: Some("gpu_trace.tlas"), max_instances: 2 + (soup.copies.len() + soup.coats.len() + soup.hair.len()) as u32, flags: fast, update_mode: build });
        for (i, c) in soup.copies.iter().enumerate() {
            let x = c.xf;
            tlas[flat + i] = Some(wgpu::TlasInstance::new(&parts[flat + c.kind as usize].blas, core::array::from_fn(|k| [x.x, x.y, x.z, x.t][k % 4][k / 4]), 2 + i as u32, 0xff));
        }
        for (i, part) in parts.iter().enumerate().take(flat) {
            tlas[i] = Some(wgpu::TlasInstance::new(&part.blas, [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0], part.live as u32, 0xff));
        }
        if let Some(f) = &pelt {
            f.place(&mut tlas, flat + soup.copies.len());
        }
        let needs = Needs::of(shot, soup, sc);
        let named: Vec<(u32, wgpu::Buffer)> = [(1, &params), (2, &pos), (3, &nrm), (12, &lamps)].into_iter().chain(bufs.iter().enumerate().map(|(i, b)| (4 + i as u32, b))).chain(envs.iter().enumerate().map(|(i, b)| (18 + i as u32, b)).filter(|(i, _)| *i != 21 || needs.fog)).chain([(22, &insts)]).chain(pelt.iter().flat_map(|f| f.buffers()).enumerate().map(|(i, b)| (23 + i as u32, b))).map(|(i, b)| (i, b.clone())).collect();
        let mover = POSE.get_or_init(|| {
            let module = dev.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("gpu_trace.pose"), source: wgpu::ShaderSource::Wgsl(include_str!("pose.wgsl").into()) });
            dev.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: Some("gpu_trace.pose"), layout: None, module: &module, entry_point: Some("main"), compilation_options: Default::default(), cache: crate::pipecache::get() })
        });
        let verts = p.cuts.iter().sum::<u32>() * 3;
        let pose = (0..if stirs { (verts - still).div_ceil(POSE_RUN) } else { 0 }).map(|k| {
            let q = dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("gpu_trace.poseq"), contents: &u32s(&[verts, still + k * POSE_RUN, still, 0]), usage: wgpu::BufferUsages::UNIFORM });
            let l = [&q, &xf, &rest[0], &rest[1], &bufs[2], &pos, &nrm, &corner, &skin, &mix];
            let entries: Vec<wgpu::BindGroupEntry> = l.iter().enumerate().map(|(i, b)| wgpu::BindGroupEntry { binding: i as u32, resource: b.as_entire_binding() }).collect();
            ((verts - still - k * POSE_RUN).min(POSE_RUN).div_ceil(256), dev.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("gpu_trace.pose"), layout: &mover.get_bind_group_layout(0), entries: &entries }))
        }).collect();
        let live = Live { w, h, bounds: (soup.lo, soup.hi), bump: sc.bump, cuts: p.cuts, still, slot: p.slot, params, lamps, mats: bufs[3].clone(), pos, env: envs[0].clone(), rest, xf, skin, mix, many, way: None, pose, accs: Vec::new(), parts, tlas, named, binds: Vec::new(), pace: (1, 1), done: 0, sea: pack::sea(shot, sc), pelt, needs };
        live.build(gpu, false);
        crate::pipecache::flush();
        if let Some(e) = pollster::block_on(scope.pop()) {
            return Err(format!("Cannot set up GPU rendering: {e}"));
        }
        Ok(live)
    }

    pub(super) fn build(&self, gpu: &crate::Gpu, live: bool) {
        let todo: Vec<wgpu::BlasBuildEntry> = self.parts.iter().filter(|x| x.live || !live)
            .map(|x| {
                let geos = x.geos.iter().map(|(start, size)| wgpu::BlasTriangleGeometry { size, vertex_buffer: &self.pos, first_vertex: start * 3, vertex_stride: 16, index_buffer: None, first_index: None, transform_buffer: None, transform_buffer_offset: None }).collect();
                wgpu::BlasBuildEntry { blas: &x.blas, geometry: wgpu::BlasGeometries::TriangleGeometries(geos) }
            })
            .chain(self.pelt.iter().flat_map(Pelt::entries))
            .collect();
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        enc.build_acceleration_structures(&todo, [&self.tlas]);
        gpu.queue.submit([enc.finish()]);
    }

    fn unfold(&mut self) -> Result<(), String> {
        if !self.binds.is_empty() {
            return Ok(());
        }
        let (gpu, w, h) = (device()?, self.w, self.h);
        let (dev, dst) = (&gpu.device, wgpu::BufferUsages::COPY_DST);
        let px = (w * h) as u64;
        let lim = dev.limits();
        let need = px * 80;
        if px * 16 > lim.max_storage_buffer_binding_size as u64 || px * 16 > lim.max_buffer_size || need > (1u64 << 31) {
            return Err(format!("The image is too large: {w} × {h} needs about {} MB of GPU memory for samples (the limit is 2 GB or the largest buffer of this GPU, {} MB). Use a smaller size", need >> 20, lim.max_buffer_size.min(lim.max_storage_buffer_binding_size as u64) >> 20));
        }
        let acc = |label: &str, per: u64| dev.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: px * per, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC | dst, mapped_at_creation: false });
        self.accs = vec![acc("gpu_trace.acc_rgb", 16), acc("gpu_trace.acc_alb", 16), acc("gpu_trace.acc_nrm", 16), acc("gpu_trace.acc_dep", 16)];
        let needs = self.needs;
        let pipe = PIPES[needs.at()].get_or_init(|| crate::pipecache::kernel(dev, shader_source(needs)));
        let named = self.named.iter().map(|(i, b)| (*i, b)).chain(self.accs.iter().enumerate().map(|(i, b)| (13 + i as u32, b)));
        let entries: Vec<wgpu::BindGroupEntry> = std::iter::once(wgpu::BindGroupEntry { binding: 0, resource: self.tlas.as_binding() }).chain(named.map(|(binding, b)| wgpu::BindGroupEntry { binding, resource: b.as_entire_binding() })).collect();
        let rows = ((BAND_PX / w.max(1)).max(8) / 8 * 8).min(h.div_ceil(8) * 8);
        let bands: Vec<(u32, wgpu::Buffer)> = (0..h.div_ceil(rows))
            .map(|b| {
                let (y0, n) = (b * rows, rows.min(h - b * rows));
                (n, dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("gpu_trace.band"), contents: &u32s(&[y0, n, 0, 0]), usage: wgpu::BufferUsages::UNIFORM }))
            })
            .collect();
        self.binds = bands
            .iter()
            .map(|(n, buf)| {
                let mut e = entries.clone();
                e.push(wgpu::BindGroupEntry { binding: 17, resource: buf.as_entire_binding() });
                (*n, dev.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("gpu_trace"), layout: &pipe.get_bind_group_layout(0), entries: &e }))
            })
            .collect();
        crate::pipecache::flush();
        Ok(())
    }

    pub fn clear(&mut self) -> Result<(), String> {
        self.unfold()?;
        let gpu = device()?;
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        self.accs.iter().for_each(|b| enc.clear_buffer(b, 0, None));
        gpu.queue.submit([enc.finish()]);
        self.done = 0;
        Ok(())
    }

    pub fn gather(&mut self, spp: u32) -> Result<(), String> {
        let gpu = device()?;
        self.unfold()?;
        let (dev, queue) = (&gpu.device, &gpu.queue);
        let pipe = PIPES[self.needs.at()].get().ok_or("GPU rendering is not set up")?;
        for i in 0..spp {
            let (k, t0) = (self.done, std::time::Instant::now());
            queue.write_buffer(&self.params, (pack::SAMPLE_WORD * 4) as u64, &k.to_le_bytes());
            for part in self.binds.chunks(self.pace.0) {
                let mut enc = dev.create_command_encoder(&Default::default());
                {
                    let mut pass = enc.begin_compute_pass(&Default::default());
                    pass.set_pipeline(pipe);
                    for (n, bind) in part {
                        pass.set_bind_group(0, bind, &[]);
                        pass.dispatch_workgroups(self.w.div_ceil(8), n.div_ceil(8), 1);
                    }
                }
                queue.submit([enc.finish()]);
            }
            self.done += 1;
            if self.done % self.pace.1 == 0 || i + 1 == spp {
                dev.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| format!("GPU wait failed: {e}"))?;
            }
            if k == 1 && self.pace == (1, 1) {
                let ms = t0.elapsed().as_secs_f64() * 1000.0;
                if ms < 250.0 {
                    self.pace = (self.binds.len().max(1), ((400.0 / ms.max(1.0)) as u32).clamp(1, 8));
                }
            }
        }
        Ok(())
    }

    pub fn finish(&self) -> Result<Frame, String> {
        let l = crate::film_kit::fetch(device()?, &self.accs.iter().collect::<Vec<_>>())?;
        let (at, k) = (|b: &[u8], i: usize| f32::from_le_bytes([b[i * 4], b[i * 4 + 1], b[i * 4 + 2], b[i * 4 + 3]]), 1.0 / self.done.max(1) as f32);
        let v3 = |b: &[u8], i: usize| [at(b, i * 4), at(b, i * 4 + 1), at(b, i * 4 + 2)];
        let n = (self.w * self.h) as usize;
        Ok(Frame { w: self.w, h: self.h, rgb: (0..n).map(|i| mul(v3(&l[0], i), k)).collect(), alpha: (0..n).map(|i| at(&l[0], i * 4 + 3) * k).collect(), albedo: (0..n).map(|i| mul(v3(&l[1], i), k)).collect(), normal: (0..n).map(|i| norm(v3(&l[2], i))).collect(), depth: (0..n).map(|i| at(&l[3], i * 4)).collect(), id: (0..n).map(|i| at(&l[3], i * 4 + 1).to_bits()).collect() })
    }
}
