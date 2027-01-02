use super::live::{f32s, u32s};
use engine_core_trace::{Coat, coat::TRIS};
use std::sync::{Arc, OnceLock};
use wgpu::util::DeviceExt;

static POSE: OnceLock<wgpu::ComputePipeline> = OnceLock::new();
pub const MARK: u32 = 1 << 22;
const ROOM: u64 = 1900 << 20;

struct One {
    first: u32,
    len: usize,
    strands: u32,
    index: u32,
    size: wgpu::BlasTriangleGeometrySizeDescriptor,
    blas: wgpu::Blas,
    bind: wgpu::BindGroup,
}

pub struct Pelt {
    pts: wgpu::Buffer,
    verts: wgpu::Buffer,
    index: wgpu::Buffer,
    tint: wgpu::Buffer,
    head: wgpu::Buffer,
    list: Vec<One>,
}

pub fn bytes(strands: usize, segs: usize) -> u64 {
    strands as u64 * ((segs as u64 + 1) * 80 + 8 + segs as u64 * (48 + TRIS as u64 * 72))
}

fn raw(l: &[[f32; 4]]) -> &[u8] {
    unsafe { std::slice::from_raw_parts(l.as_ptr().cast(), std::mem::size_of_val(l)) }
}

impl Pelt {
    pub fn new(gpu: &crate::Gpu, coats: &[Arc<Coat>]) -> Result<Pelt, String> {
        let dev = &gpu.device;
        let need: u64 = coats.iter().map(|c| bytes(c.strands(), c.segs as usize)).sum();
        let strands: usize = coats.iter().map(|c| c.strands()).sum();
        if need > ROOM {
            return Err(format!("Fur needs about {} MB of GPU memory for {strands} strands (the limit is {} MB). Lower density or count, or widen the strands", need >> 20, ROOM >> 20));
        }
        let (mut pts, mut tint, mut head, mut index, mut runs) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for c in coats {
            let (first, from) = (pts.len() as u32, index.len() as u32);
            head.extend([first, c.segs, tint.len() as u32 / 2, c.mat, c.obj, 0, 0, 0]);
            head.extend([c.feel.long, c.feel.round, c.feel.tilt, c.feel.gloss].map(f32::to_bits));
            pts.extend_from_slice(&c.pts);
            tint.extend(c.tint.iter().flatten().map(|t| u32::from_le_bytes(*t)));
            for s in 0..c.strands() as u32 {
                for i in 0..c.segs {
                    let a = (s * (c.segs + 1) + i) * 4;
                    let b = a + 4;
                    index.extend([a, a + 1, b + 1, a, b + 1, b, a + 2, a + 3, b + 3, a + 2, b + 3, b + 2]);
                }
            }
            runs.push((first, from));
        }
        let (none, dst) = (wgpu::BufferUsages::empty(), wgpu::BufferUsages::COPY_DST);
        let store = |label: &str, contents: &[u8], extra: wgpu::BufferUsages| dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents, usage: wgpu::BufferUsages::STORAGE | extra });
        let verts = dev.create_buffer(&wgpu::BufferDescriptor { label: Some("fur.verts"), size: pts.len().max(1) as u64 * 64, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::BLAS_INPUT, mapped_at_creation: false });
        let pts = store("fur.pts", raw(&pts), dst);
        let pipe = pipe(dev);
        let list = coats.iter().zip(runs).map(|(c, (first, from))| {
            let (strands, n) = (c.strands() as u32, c.pts.len());
            let q = dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("fur.q"), contents: &u32s(&[first, strands, c.segs, first * 4]), usage: wgpu::BufferUsages::UNIFORM });
            let entries: Vec<wgpu::BindGroupEntry> = [&q, &pts, &verts].into_iter().enumerate().map(|(i, b)| wgpu::BindGroupEntry { binding: i as u32, resource: b.as_entire_binding() }).collect();
            let size = wgpu::BlasTriangleGeometrySizeDescriptor { vertex_format: wgpu::VertexFormat::Float32x3, vertex_count: n as u32 * 4, index_format: Some(wgpu::IndexFormat::Uint32), index_count: Some(strands * c.segs * TRIS as u32 * 3), flags: wgpu::AccelerationStructureGeometryFlags::OPAQUE };
            let blas = dev.create_blas(&wgpu::CreateBlasDescriptor { label: Some("fur.blas"), flags: wgpu::AccelerationStructureFlags::PREFER_FAST_TRACE, update_mode: wgpu::AccelerationStructureUpdateMode::Build }, wgpu::BlasGeometrySizeDescriptors::Triangles { descriptors: vec![size.clone()] });
            One { first, len: n, strands, index: from, size, blas, bind: dev.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("fur.pose"), layout: &pipe.get_bind_group_layout(0), entries: &entries }) }
        }).collect();
        let me = Pelt { pts, verts, index: store("fur.index", &u32s(&index), wgpu::BufferUsages::BLAS_INPUT), tint: store("fur.tint", &u32s(&tint), dst), head: store("fur.head", &u32s(&head), none), list };
        me.spread(gpu);
        Ok(me)
    }

    pub fn comb(&self, gpu: &crate::Gpu, coats: &[Arc<Coat>]) -> Result<(), String> {
        for (o, c) in self.list.iter().zip(coats) {
            if c.pts.len() != o.len {
                return Err("The number of fur strands changed during a shot".into());
            }
            gpu.queue.write_buffer(&self.pts, o.first as u64 * 16, raw(&c.pts));
        }
        let tint: Vec<u32> = coats.iter().flat_map(|c| c.tint.iter().flatten().map(|t| u32::from_le_bytes(*t))).collect();
        gpu.queue.write_buffer(&self.tint, 0, &u32s(&tint));
        self.spread(gpu);
        Ok(())
    }

    fn spread(&self, gpu: &crate::Gpu) {
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_compute_pass(&Default::default());
            pass.set_pipeline(pipe(&gpu.device));
            for o in &self.list {
                pass.set_bind_group(0, &o.bind, &[]);
                pass.dispatch_workgroups(o.strands.div_ceil(256), 1, 1);
            }
        }
        gpu.queue.submit([enc.finish()]);
    }

    pub fn entries(&self) -> Vec<wgpu::BlasBuildEntry<'_>> {
        self.list.iter().map(|o| wgpu::BlasBuildEntry { blas: &o.blas, geometry: wgpu::BlasGeometries::TriangleGeometries(vec![wgpu::BlasTriangleGeometry { size: &o.size, vertex_buffer: &self.verts, first_vertex: o.first * 4, vertex_stride: 16, index_buffer: Some(&self.index), first_index: Some(o.index), transform_buffer: None, transform_buffer_offset: None }]) }).collect()
    }

    pub fn place(&self, tlas: &mut wgpu::Tlas, from: usize) {
        for (i, o) in self.list.iter().enumerate() {
            tlas[from + i] = Some(wgpu::TlasInstance::new(&o.blas, [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0], MARK + i as u32, 0xff));
        }
    }

    pub fn buffers(&self) -> [&wgpu::Buffer; 3] {
        [&self.pts, &self.tint, &self.head]
    }
}

fn pipe(dev: &wgpu::Device) -> &'static wgpu::ComputePipeline {
    POSE.get_or_init(|| {
        let module = dev.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("fur.pose"), source: wgpu::ShaderSource::Wgsl(include_str!("strand.wgsl").into()) });
        dev.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: Some("fur.pose"), layout: None, module: &module, entry_point: Some("main"), compilation_options: Default::default(), cache: crate::pipecache::get() })
    })
}
