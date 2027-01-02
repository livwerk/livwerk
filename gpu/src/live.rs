use super::coat::Pelt;
use super::pack::{self, Packed};
use super::run::{device, traced};
use super::{Needs, Soup, shader_source};
use engine_core_mesh::v::*;
use engine_core_trace::reel::{Blend, KEYS, Keys};
use engine_core_trace::{Frame, Scene, Shot};
use std::sync::OnceLock;
use wgpu::util::DeviceExt;

static PIPES: [OnceLock<wgpu::ComputePipeline>; 16] = [const { OnceLock::new() }; 16];
static POSE: OnceLock<wgpu::ComputePipeline> = OnceLock::new();
const POSE_RUN: u32 = 256 * 60_000;
const BAND_PX: u32 = 1 << 18;

struct Part {
    live: bool,
    blas: wgpu::Blas,
    geos: Vec<(u32, wgpu::BlasTriangleGeometrySizeDescriptor)>,
}

pub struct Live {
    w: u32,
    h: u32,
    bounds: (V3, V3),
    bump: bool,
    cuts: [u32; 4],
    still: u32,
    slot: Vec<u32>,
    back: Vec<u32>,
    furry: Vec<u32>,
    params: wgpu::Buffer,
    lamps: wgpu::Buffer,
    mats: wgpu::Buffer,
    pos: wgpu::Buffer,
    env: wgpu::Buffer,
    rest: [wgpu::Buffer; 2],
    xf: wgpu::Buffer,
    skin: wgpu::Buffer,
    mix: wgpu::Buffer,
    many: u32,
    pose: Vec<(u32, wgpu::BindGroup)>,
    accs: [wgpu::Buffer; 4],
    parts: Vec<Part>,
    tlas: wgpu::Tlas,
    binds: Vec<(u32, wgpu::BindGroup)>,
    pace: (usize, u32),
    done: u32,
    sea: Option<pack::Sea>,
    pelt: Option<Pelt>,
    kind: usize,
}

pub fn u32s(v: &[u32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

pub fn f32s(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

fn raw_xf(l: &[Xf]) -> Vec<u8> {
    f32s(&l.iter().flat_map(|x| [x.x, x.y, x.z, x.t]).flat_map(|v| [v[0], v[1], v[2], 0.0]).collect::<Vec<f32>>())
}

type Made<'a> = (&'a [wgpu::Buffer; 4], &'a wgpu::Buffer, u32);

fn read_back(gpu: &crate::Gpu, src: &[wgpu::Buffer; 4]) -> Result<[Vec<u8>; 4], String> {
    let mut enc = gpu.device.create_command_encoder(&Default::default());
    let backs = src.each_ref().map(|s| {
        let b = gpu.device.create_buffer(&wgpu::BufferDescriptor { label: Some("gpu_trace.back"), size: s.size(), usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        enc.copy_buffer_to_buffer(s, 0, &b, 0, s.size());
        b
    });
    gpu.queue.submit([enc.finish()]);
    backs.iter().for_each(|b| b.slice(..).map_async(wgpu::MapMode::Read, |_| {}));
    gpu.device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| format!("GPU wait failed: {e}"))?;
    let mut out: [Vec<u8>; 4] = Default::default();
    for (o, b) in out.iter_mut().zip(&backs) {
        *o = b.slice(..).get_mapped_range().map_err(|e| format!("GPU readback failed: {e:?}"))?.to_vec();
    }
    Ok(out)
}

impl Live {
    pub fn new(shot: &Shot, soup: &Soup, sc: &Scene, w: u32, h: u32) -> Result<Live, String> {
        let gpu = traced()?;
        let dev = &gpu.device;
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
            storage("gpu_trace.fogv", &f32s(&p.fogv), none),
        ];
        let params = dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("gpu_trace.params"), contents: &u32s(&p.params), usage: wgpu::BufferUsages::UNIFORM | dst });
        let px = (w * h) as u64;
        let lim = dev.limits();
        let need = px * 80;
        if px * 16 > lim.max_storage_buffer_binding_size as u64 || px * 16 > lim.max_buffer_size || need > (1u64 << 31) {
            return Err(format!("The image is too large: {w} × {h} needs about {} MB of GPU memory for samples (the limit is 2 GB or the largest buffer of this GPU, {} MB). Use a smaller size", need >> 20, lim.max_buffer_size.min(lim.max_storage_buffer_binding_size as u64) >> 20));
        }
        let acc = |label: &str, per: u64| dev.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: px * per, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC | dst, mapped_at_creation: false });
        let accs = [acc("gpu_trace.acc_rgb", 16), acc("gpu_trace.acc_alb", 16), acc("gpu_trace.acc_nrm", 16), acc("gpu_trace.acc_dep", 16)];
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
        let pipe = PIPES[needs.at()].get_or_init(|| crate::pipecache::kernel(dev, shader_source(needs)));
        let mut entries = vec![wgpu::BindGroupEntry { binding: 0, resource: tlas.as_binding() }];
        let named = [(1, &params), (2, &pos), (3, &nrm), (12, &lamps)].into_iter().chain(bufs.iter().enumerate().map(|(i, b)| (4 + i as u32, b))).chain(accs.iter().enumerate().map(|(i, b)| (13 + i as u32, b))).chain(envs.iter().enumerate().map(|(i, b)| (18 + i as u32, b)).filter(|(i, _)| *i != 21 || needs.fog)).chain([(22, &insts)]).chain(pelt.iter().flat_map(|f| f.buffers()).enumerate().map(|(i, b)| (23 + i as u32, b)));
        entries.extend(named.map(|(binding, b)| wgpu::BindGroupEntry { binding, resource: b.as_entire_binding() }));
        let rows = ((BAND_PX / w.max(1)).max(8) / 8 * 8).min(h.div_ceil(8) * 8);
        let bands: Vec<(u32, wgpu::Buffer)> = (0..h.div_ceil(rows))
            .map(|b| {
                let (y0, n) = (b * rows, rows.min(h - b * rows));
                (n, dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("gpu_trace.band"), contents: &u32s(&[y0, n, 0, 0]), usage: wgpu::BufferUsages::UNIFORM }))
            })
            .collect();
        let binds: Vec<(u32, wgpu::BindGroup)> = bands
            .iter()
            .map(|(n, buf)| {
                let mut e = entries.clone();
                e.push(wgpu::BindGroupEntry { binding: 17, resource: buf.as_entire_binding() });
                (*n, dev.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("gpu_trace"), layout: &pipe.get_bind_group_layout(0), entries: &e }))
            })
            .collect();
        drop(entries);
        let mover = POSE.get_or_init(|| {
            let module = dev.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("gpu_trace.pose"), source: wgpu::ShaderSource::Wgsl(include_str!("pose.wgsl").into()) });
            dev.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: Some("gpu_trace.pose"), layout: None, module: &module, entry_point: Some("main"), compilation_options: Default::default(), cache: crate::pipecache::get() })
        });
        let verts = p.cuts.iter().sum::<u32>() * 3;
        let pose = (0..(verts - still).div_ceil(POSE_RUN)).map(|k| {
            let q = dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("gpu_trace.poseq"), contents: &u32s(&[verts, still + k * POSE_RUN, still, 0]), usage: wgpu::BufferUsages::UNIFORM });
            let l = [&q, &xf, &rest[0], &rest[1], &bufs[2], &pos, &nrm, &corner, &skin, &mix];
            let entries: Vec<wgpu::BindGroupEntry> = l.iter().enumerate().map(|(i, b)| wgpu::BindGroupEntry { binding: i as u32, resource: b.as_entire_binding() }).collect();
            ((verts - still - k * POSE_RUN).min(POSE_RUN).div_ceil(256), dev.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("gpu_trace.pose"), layout: &mover.get_bind_group_layout(0), entries: &entries }))
        }).collect();
        let live = Live { w, h, bounds: (soup.lo, soup.hi), bump: sc.bump, cuts: p.cuts, still, back: { let mut l = vec![0; p.slot.len()]; p.slot.iter().enumerate().for_each(|(t, s)| l[*s as usize] = t as u32); l }, furry: soup.coats.iter().map(|c| c.obj + 1).chain(soup.hair.iter().map(|h| h.0.obj + 1)).collect(), slot: p.slot, params, lamps, mats: bufs[3].clone(), pos, env: envs[0].clone(), rest, xf, skin, mix, many, pose, accs, parts, tlas, binds, pace: (1, 1), done: 0, sea: pack::sea(shot, sc), pelt, kind: needs.at() };
        live.build(gpu, false);
        crate::pipecache::flush();
        if let Some(e) = pollster::block_on(scope.pop()) {
            return Err(format!("Cannot set up GPU rendering: {e}"));
        }
        Ok(live)
    }

    fn build(&self, gpu: &crate::Gpu, live: bool) {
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

    pub fn keys(&mut self, l: &Keys) -> Result<(), String> {
        let gpu = device()?;
        for (k, v) in l.skins.iter().enumerate() {
            gpu.queue.write_buffer(&self.skin, k as u64 * self.many as u64 * 32, &crate::film_kit::raw(v.iter().copied()));
        }
        if let Some(f) = &mut self.pelt {
            l.poses.iter().enumerate().try_for_each(|(k, p)| f.key(gpu, k, p))?;
        }
        Ok(())
    }

    pub fn moved(&self, at: &[Xf], tris: &[crate::Tri], m: Blend) -> Result<(), String> {
        let gpu = device()?;
        if let Some(f) = &self.pelt {
            f.pose(gpu, m);
        }
        gpu.queue.write_buffer(&self.mix, 0, &u32s(&[m.a as u32 * self.many, m.b as u32 * self.many, m.k.to_bits(), 0]));
        gpu.queue.write_buffer(&self.xf, 0, &raw_xf(at)[..(at.len() * 64).min(self.xf.size() as usize)]);
        let mut l: Vec<(u32, usize)> = tris.iter().enumerate().map(|(i, t)| (self.slot[t.at as usize], i)).collect();
        l.sort_unstable();
        let mut from = 0;
        while from < l.len() {
            let mut end = from + 1;
            while end < l.len() && l[end].0 == l[end - 1].0 + 1 {
                end += 1;
            }
            let flat = |f: &dyn Fn(usize) -> [[f32; 4]; 3]| -> Vec<u8> { l[from..end].iter().flat_map(|x| f(x.1)).flatten().flat_map(f32::to_le_bytes).collect() };
            let off = (l[from].0 * 3 - self.still) as u64 * 16;
            gpu.queue.write_buffer(&self.rest[0], off, &flat(&|i| tris[i].p));
            gpu.queue.write_buffer(&self.rest[1], off, &flat(&|i| tris[i].n));
            from = end;
        }
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_compute_pass(&Default::default());
            pass.set_pipeline(POSE.get().ok_or("GPU rendering is not set up")?);
            for (n, b) in &self.pose {
                pass.set_bind_group(0, b, &[]);
                pass.dispatch_workgroups(*n, 1, 1);
            }
        }
        gpu.queue.submit([enc.finish()]);
        self.build(gpu, self.parts.iter().any(|x| x.live));
        Ok(())
    }

    pub fn shape(&self) -> (&wgpu::Buffer, (u32, u32), Option<&wgpu::Buffer>) {
        (&self.pos, (self.cuts[0] + self.cuts[1], self.cuts[2] + self.cuts[3]), self.pelt.as_ref().map(Pelt::points))
    }

    pub fn coats(&self) -> Vec<(u32, [u32; 2])> {
        self.pelt.iter().flat_map(Pelt::spots).collect()
    }

    pub fn taken(&self) -> Made<'_> {
        (&self.accs, &self.env, self.done)
    }

    pub fn place(&self, tri: u32) -> u32 {
        self.slot.get(tri as usize).copied().unwrap_or(u32::MAX)
    }

    pub fn light(&self) -> Result<Vec<[f32; 4]>, String> {
        let gpu = device()?;
        let k = 1.0 / self.done.max(1) as f32;
        let b = crate::film_kit::fetch(gpu, &[&self.accs[0]])?;
        let f = |b: &[u8]| f32::from_le_bytes([b[0], b[1], b[2], b[3]]) * k;
        Ok(b[0].chunks_exact(16).map(|p| [f(p), f(&p[4..]), f(&p[8..]), f(&p[12..])]).collect())
    }

    pub fn aim(&self, shot: &Shot) -> Result<(), String> {
        let gpu = device()?;
        let w = pack::world(shot, self.bounds, self.bump, self.w, self.h, self.cuts, self.sea.as_ref());
        gpu.queue.write_buffer(&self.params, 0, &u32s(&w.params));
        let l = f32s(&w.lamps);
        if l.len() as u64 == self.lamps.size() {
            gpu.queue.write_buffer(&self.lamps, 0, &l);
        }
        Ok(())
    }

    pub fn repaint(&self, mats: &[engine_core_trace::Mat]) -> Result<(), String> {
        let b = u32s(&pack::skins(mats).0);
        device()?.queue.write_buffer(&self.mats, 0, &b[..b.len().min(self.mats.size() as usize)]);
        Ok(())
    }

    pub fn clear(&mut self) -> Result<(), String> {
        let gpu = device()?;
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        self.accs.iter().for_each(|b| enc.clear_buffer(b, 0, None));
        gpu.queue.submit([enc.finish()]);
        self.done = 0;
        Ok(())
    }

    pub fn gather(&mut self, spp: u32) -> Result<(), String> {
        let gpu = device()?;
        let (dev, queue) = (&gpu.device, &gpu.queue);
        let pipe = PIPES[self.kind].get().ok_or("GPU rendering is not set up")?;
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
        let [rgb, alb, nrm, dep] = read_back(device()?, &self.accs)?;
        let fl = |b: &[u8], i: usize| f32::from_le_bytes([b[i * 4], b[i * 4 + 1], b[i * 4 + 2], b[i * 4 + 3]]);
        let v3 = |b: &[u8], i: usize| [fl(b, i * 4), fl(b, i * 4 + 1), fl(b, i * 4 + 2)];
        let k = 1.0 / self.done.max(1) as f32;
        let w = self.w as usize;
        let word = |i: usize| u32::from_le_bytes([dep[i * 4], dep[i * 4 + 1], dep[i * 4 + 2], dep[i * 4 + 3]]);
        type Row = (Vec<V3>, Vec<f32>, Vec<V3>, Vec<V3>, Vec<f32>, Vec<(u32, [u32; 2], f32)>);
        let rows: Vec<Row> = engine_core_trace::par::rows(self.h, 0, &|y| {
            let l = y as usize * w..(y as usize + 1) * w;
            (l.clone().map(|i| mul(v3(&rgb, i), k)).collect(), l.clone().map(|i| fl(&rgb, i * 4 + 3) * k).collect(), l.clone().map(|i| mul(v3(&alb, i), k)).collect(), l.clone().map(|i| norm(v3(&nrm, i))).collect(), l.clone().map(|i| fl(&dep, i * 4)).collect(), l.map(|i| {
                let (id, t) = (word(i * 4 + 1), word(i * 4 + 2));
                (id, [if self.furry.contains(&id) { t } else { self.back.get(t as usize).copied().unwrap_or(t) }, word(i * 4 + 3)], fl(&nrm, i * 4 + 3) * k)
            }).collect())
        });
        let mut f = Frame { w: self.w, h: self.h, rgb: Vec::new(), alpha: Vec::new(), albedo: Vec::new(), normal: Vec::new(), depth: Vec::new(), id: Vec::new(), spot: Vec::new(), pure: Vec::new() };
        for r in rows {
            f.rgb.extend(r.0);
            f.alpha.extend(r.1);
            f.albedo.extend(r.2);
            f.normal.extend(r.3);
            f.depth.extend(r.4);
            for (id, spot, pure) in r.5 {
                f.id.push(id);
                f.spot.push(spot);
                f.pure.push(pure);
            }
        }
        Ok(f)
    }
}
