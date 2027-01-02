use super::live::u32s;
use engine_core_trace::comb::{Plan, Pose};
use engine_core_trace::reel::{Blend, Hair, KEYS};
use std::sync::OnceLock;
use wgpu::util::DeviceExt;

static COMB: OnceLock<wgpu::ComputePipeline> = OnceLock::new();

struct Tuft {
    words: [u32; 15],
    wet: [f32; KEYS],
    sizes: [usize; 2],
    asks: [wgpu::Buffer; 3],
    binds: [wgpu::BindGroup; 3],
    held: [wgpu::Buffer; 3],
}

pub struct Comb(Vec<Tuft>);

fn raw(l: &[[f32; 4]]) -> &[u8] {
    unsafe { std::slice::from_raw_parts(l.as_ptr().cast(), std::mem::size_of_val(l)) }
}

pub fn extra(p: &Plan) -> u64 {
    p.roots.len() as u64 * 64 + p.lead() as u64 * 16
}

impl Tuft {
    fn ask(&self, stage: usize, m: Blend) -> Vec<u8> {
        let (v, l) = (self.sizes[0] as u32, self.sizes[1] as u32);
        let mut u = self.words;
        u[7] = stage as u32;
        let mut u = u.to_vec();
        u.push((self.wet[m.a] + (self.wet[m.b] - self.wet[m.a]) * m.k).to_bits());
        u.extend([m.a as u32 * v, m.b as u32 * v, m.a as u32 * l, m.b as u32 * l, m.k.to_bits(), 0, 0, 0]);
        u32s(&u)
    }
}

impl Comb {
    pub fn new(dev: &wgpu::Device, hair: &[Hair], spots: &[(u32, u32)], pts: &wgpu::Buffer, tint: &wgpu::Buffer) -> Comb {
        let pipe = COMB.get_or_init(|| {
            let module = dev.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("fur.comb"), source: wgpu::ShaderSource::Wgsl(include_str!("hair.wgsl").into()) });
            dev.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: Some("fur.comb"), layout: None, module: &module, entry_point: Some("main"), compilation_options: Default::default(), cache: crate::pipecache::get() })
        });
        let (store, dst) = (wgpu::BufferUsages::STORAGE, wgpu::BufferUsages::COPY_DST);
        let empty = |label: &str, size: usize, usage: wgpu::BufferUsages| dev.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: size.max(1) as u64 * 16, usage, mapped_at_creation: false });
        Comb(hair.iter().zip(spots).map(|((p, pose), (first, tinted))| {
            let roots: Vec<u32> = p.roots.iter().flat_map(|r| {
                let (w, l) = (r.w.map(f32::to_bits), r.pull.map(f32::to_bits));
                [r.tri[0], r.tri[1], r.tri[2], r.long.to_bits(), w[0], w[1], w[2], r.clump, r.guide[0], r.guide[1], r.guide[2], r.herd, l[0], l[1], l[2], 0]
            }).collect();
            let s = &p.shape;
            let roots = dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("fur.roots"), contents: &u32s(&roots), usage: store });
            let sizes = [pose.skin.len(), pose.reins.len()];
            let held = [sizes[0], sizes[0], sizes[1]].map(|n| empty("fur.held", n * KEYS, store | dst));
            let lead = empty("fur.lead", p.lead(), store);
            let asks = [0, 1, 2].map(|_| empty("fur.ask", 6, wgpu::BufferUsages::UNIFORM | dst));
            let binds = asks.each_ref().map(|q| {
                let entries: Vec<wgpu::BindGroupEntry> = [q, &roots, &held[0], &held[1], &held[2], &lead, pts, tint].into_iter().enumerate().map(|(i, b)| wgpu::BindGroupEntry { binding: i as u32, resource: b.as_entire_binding() }).collect();
                dev.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("fur.comb"), layout: &pipe.get_bind_group_layout(0), entries: &entries })
            });
            let words = [p.strands, p.segs, p.clumps, p.herds, *first, *tinted, s.seed, 0, s.length.to_bits(), s.half.to_bits(), s.taper.to_bits(), s.fluff.to_bits(), s.frizz.to_bits(), s.curl.to_bits(), s.clump.to_bits()];
            Tuft { words, wet: [0.0; KEYS], sizes, asks, binds, held }
        }).collect())
    }

    pub fn key(&mut self, queue: &wgpu::Queue, k: usize, poses: &[Pose]) -> Result<(), String> {
        for (t, p) in self.0.iter_mut().zip(poses) {
            if [p.skin.len(), p.reins.len()] != t.sizes {
                return Err("The surface under the fur changed its vertices during a shot".into());
            }
            t.wet[k] = p.wet;
            for (b, l) in t.held.iter().zip([&p.skin, &p.nrm, &p.reins]) {
                queue.write_buffer(b, std::mem::size_of_val(&l[..]) as u64 * k as u64, raw(l));
            }
        }
        Ok(())
    }

    pub fn aim(&self, queue: &wgpu::Queue, m: Blend) {
        self.0.iter().for_each(|t| t.asks.iter().enumerate().for_each(|(s, b)| queue.write_buffer(b, 0, &t.ask(s, m))));
    }

    pub fn run(&self, pass: &mut wgpu::ComputePass) {
        let Some(pipe) = COMB.get() else { return };
        pass.set_pipeline(pipe);
        for stage in 0..3 {
            for t in &self.0 {
                pass.set_bind_group(0, &t.binds[stage], &[]);
                pass.dispatch_workgroups(t.words[[3, 2, 0][stage]].div_ceil(64), 1, 1);
            }
        }
    }
}
