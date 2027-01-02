use super::live::u32s;
use super::run::{device, traced};
use engine_core_mesh::v::*;
use engine_core_trace::reel::Probe;
use std::sync::{Arc, Mutex, OnceLock};
use wgpu::util::DeviceExt;

static PIPE: OnceLock<wgpu::ComputePipeline> = OnceLock::new();
const BATCH: u32 = 1 << 16;

pub struct Copy3 {
    pub form: u32,
    pub xf: Xf,
    pub who: u32,
}

type Answer = Arc<OnceLock<Result<Vec<f32>, String>>>;

pub struct Field {
    tlas: wgpu::Tlas,
    _forms: Vec<wgpu::Blas>,
    owners: wgpu::Buffer,
    insts: wgpu::Buffer,
    rays: u32,
    apart: bool,
    queue: Mutex<Vec<(Vec<Probe>, Answer)>>,
    desk: Mutex<()>,
}

fn flat(l: &[[V3; 3]]) -> Vec<u8> {
    l.iter().flatten().flat_map(|p| [p[0], p[1], p[2]]).flat_map(f32::to_le_bytes).collect()
}

impl Field {
    pub fn new(tris: &[[V3; 3]], owners: &[u32], forms: &[&[[V3; 3]]], list: &[Copy3], rays: u32, apart: bool) -> Result<Field, String> {
        let gpu = traced()?;
        let dev = &gpu.device;
        let most = dev.limits().max_blas_primitive_count as usize;
        let room = dev.limits().max_buffer_size as usize;
        if std::iter::once(tris).chain(forms.iter().copied()).any(|l| l.len() > most || l.len() * 36 > room) {
            return Err("Too many triangles for this graphics card".into());
        }
        let scope = dev.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let none = [[[0.0, -1e9, 0.0]; 3]];
        let all: Vec<&[[V3; 3]]> = std::iter::once(if tris.is_empty() { &none[..] } else { tris }).chain(forms.iter().copied()).collect();
        let made: Vec<(wgpu::Buffer, wgpu::BlasTriangleGeometrySizeDescriptor, wgpu::Blas)> = all.iter().map(|l| {
            let size = wgpu::BlasTriangleGeometrySizeDescriptor { vertex_format: wgpu::VertexFormat::Float32x3, vertex_count: l.len() as u32 * 3, index_format: None, index_count: None, flags: wgpu::AccelerationStructureGeometryFlags::empty() };
            let blas = dev.create_blas(&wgpu::CreateBlasDescriptor { label: Some("cast.blas"), flags: wgpu::AccelerationStructureFlags::PREFER_FAST_TRACE, update_mode: wgpu::AccelerationStructureUpdateMode::Build }, wgpu::BlasGeometrySizeDescriptors::Triangles { descriptors: vec![size.clone()] });
            (dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("cast.pos"), contents: &flat(l), usage: wgpu::BufferUsages::BLAS_INPUT }), size, blas)
        }).collect();
        let mut tlas = dev.create_tlas(&wgpu::CreateTlasDescriptor { label: Some("cast.tlas"), max_instances: 1 + list.len() as u32, flags: wgpu::AccelerationStructureFlags::PREFER_FAST_TRACE, update_mode: wgpu::AccelerationStructureUpdateMode::Build });
        let id = Xf::ID;
        for (i, (x, form)) in std::iter::once((id, 0)).chain(list.iter().map(|c| (c.xf, c.form as usize + 1))).enumerate() {
            tlas[i] = Some(wgpu::TlasInstance::new(&made[form].2, core::array::from_fn(|k| [x.x, x.y, x.z, x.t][k % 4][k / 4]), i as u32, 0xff));
        }
        let store = |label: &str, l: &[u32]| dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents: &u32s(if l.is_empty() { &[0] } else { l }), usage: wgpu::BufferUsages::STORAGE });
        let (owners, insts) = (store("cast.owners", owners), store("cast.insts", &list.iter().map(|c| c.who).collect::<Vec<u32>>()));
        let builds: Vec<wgpu::BlasBuildEntry> = made.iter().map(|(b, size, blas)| wgpu::BlasBuildEntry { blas, geometry: wgpu::BlasGeometries::TriangleGeometries(vec![wgpu::BlasTriangleGeometry { size, vertex_buffer: b, first_vertex: 0, vertex_stride: 12, index_buffer: None, first_index: None, transform_buffer: None, transform_buffer_offset: None }]) }).collect();
        let mut enc = dev.create_command_encoder(&Default::default());
        enc.build_acceleration_structures(&builds, [&tlas]);
        gpu.queue.submit([enc.finish()]);
        drop(builds);
        if pollster::block_on(scope.pop()).is_some() {
            return Err("Not enough memory on this graphics card".into());
        }
        Ok(Field { tlas, _forms: made.into_iter().map(|m| m.2).collect(), owners, insts, rays, apart, queue: Mutex::new(Vec::new()), desk: Mutex::new(()) })
    }

    pub fn open(&self, l: Vec<Probe>) -> Result<Vec<f32>, String> {
        if l.is_empty() {
            return Ok(Vec::new());
        }
        let mine: Answer = Arc::default();
        self.queue.lock().unwrap_or_else(|e| e.into_inner()).push((l, mine.clone()));
        let _turn = self.desk.lock().unwrap_or_else(|e| e.into_inner());
        if mine.get().is_none() {
            let jobs = std::mem::take(&mut *self.queue.lock().unwrap_or_else(|e| e.into_inner()));
            let all: Vec<Probe> = jobs.iter().flat_map(|j| j.0.iter().copied()).collect();
            let got = self.run(&all);
            let mut at = 0;
            for (l, to) in jobs {
                let _ = to.set(got.as_ref().map(|v| v[at..at + l.len()].to_vec()).map_err(Clone::clone));
                at += l.len();
            }
        }
        mine.get().cloned().unwrap_or_else(|| Err("The graphics card gave no answer".into()))
    }

    fn run(&self, l: &[Probe]) -> Result<Vec<f32>, String> {
        let gpu = device()?;
        let dev = &gpu.device;
        let pipe = PIPE.get_or_init(|| {
            let module = dev.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("cast"), source: wgpu::ShaderSource::Wgsl(include_str!("cast.wgsl").into()) });
            dev.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: Some("cast"), layout: None, module: &module, entry_point: Some("main"), compilation_options: Default::default(), cache: crate::pipecache::get() })
        });
        let words: Vec<u32> = l.iter().flat_map(|p| [p.o[0].to_bits(), p.o[1].to_bits(), p.o[2].to_bits(), p.reach.to_bits(), p.n[0].to_bits(), p.n[1].to_bits(), p.n[2].to_bits(), p.phase.to_bits(), p.who, 0, 0, 0]).collect();
        let probes = dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("cast.probes"), contents: &u32s(&words), usage: wgpu::BufferUsages::STORAGE });
        let out = dev.create_buffer(&wgpu::BufferDescriptor { label: Some("cast.open"), size: l.len() as u64 * 4, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC, mapped_at_creation: false });
        for first in (0..l.len() as u32).step_by(BATCH as usize) {
            let many = BATCH.min(l.len() as u32 - first);
            let u = crate::film_kit::uniform(dev, &u32s(&[many, self.rays, self.apart as u32, first]));
            let entries: Vec<wgpu::BindGroupEntry> = [(0, &u), (2, &probes), (3, &self.owners), (4, &self.insts), (5, &out)].into_iter().map(|(binding, b)| wgpu::BindGroupEntry { binding, resource: b.as_entire_binding() }).chain([wgpu::BindGroupEntry { binding: 1, resource: self.tlas.as_binding() }]).collect();
            let b = dev.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("cast"), layout: &pipe.get_bind_group_layout(0), entries: &entries });
            let mut enc = dev.create_command_encoder(&Default::default());
            crate::film_kit::go(&mut enc, pipe, &b, (many.div_ceil(64), 1));
            gpu.queue.submit([enc.finish()]);
        }
        let b = crate::film_kit::fetch(gpu, &[&out])?;
        crate::pipecache::flush();
        Ok(b[0].chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect())
    }
}
