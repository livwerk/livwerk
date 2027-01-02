use super::live::u32s;
use engine_core_trace::comb::{Plan, Pose};
use engine_core_trace::reel::Hair;
use std::sync::{Arc, OnceLock};
use wgpu::util::DeviceExt;

static COMB: OnceLock<wgpu::ComputePipeline> = OnceLock::new();
const WET: u64 = 15 * 4;

struct Tuft {
    many: [u32; 3],
    asks: [wgpu::Buffer; 3],
    binds: [wgpu::BindGroup; 3],
    skin: wgpu::Buffer,
    nrm: wgpu::Buffer,
    reins: wgpu::Buffer,
}

pub struct Comb(Vec<Tuft>);

fn raw(l: &[[f32; 4]]) -> &[u8] {
    unsafe { std::slice::from_raw_parts(l.as_ptr().cast(), std::mem::size_of_val(l)) }
}

pub fn extra(p: &Plan) -> u64 {
    p.roots.len() as u64 * 64 + p.lead() as u64 * 16
}

impl Comb {
    pub fn new(dev: &wgpu::Device, hair: &[Hair], spots: &[(u32, u32)], pts: &wgpu::Buffer, tint: &wgpu::Buffer) -> Comb {
        let pipe = COMB.get_or_init(|| {
            let module = dev.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("fur.comb"), source: wgpu::ShaderSource::Wgsl(include_str!("hair.wgsl").into()) });
            dev.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: Some("fur.comb"), layout: None, module: &module, entry_point: Some("main"), compilation_options: Default::default(), cache: crate::pipecache::get() })
        });
        let (store, dst) = (wgpu::BufferUsages::STORAGE, wgpu::BufferUsages::COPY_DST);
        let make = |label: &str, contents: &[u8], usage: wgpu::BufferUsages| dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents, usage });
        Comb(hair.iter().zip(spots).map(|((p, pose), (first, tinted))| {
            let roots: Vec<u32> = p.roots.iter().flat_map(|r| {
                let (w, l) = (r.w.map(f32::to_bits), r.pull.map(f32::to_bits));
                [r.tri[0], r.tri[1], r.tri[2], r.long.to_bits(), w[0], w[1], w[2], r.clump, r.guide[0], r.guide[1], r.guide[2], r.herd, l[0], l[1], l[2], 0]
            }).collect();
            let s = &p.shape;
            let roots = make("fur.roots", &u32s(&roots), store);
            let (skin, nrm, reins) = (make("fur.skin", raw(&pose.skin), store | dst), make("fur.nrm", raw(&pose.nrm), store | dst), make("fur.reins", raw(&pose.reins), store | dst));
            let lead = dev.create_buffer(&wgpu::BufferDescriptor { label: Some("fur.lead"), size: p.lead().max(1) as u64 * 16, usage: store, mapped_at_creation: false });
            let asks = [0u32, 1, 2].map(|stage| make("fur.ask", &u32s(&[p.strands, p.segs, p.clumps, p.herds, *first, *tinted, s.seed, stage, s.length.to_bits(), s.half.to_bits(), s.taper.to_bits(), s.fluff.to_bits(), s.frizz.to_bits(), s.curl.to_bits(), s.clump.to_bits(), pose.wet.to_bits()]), wgpu::BufferUsages::UNIFORM | dst));
            let binds = asks.each_ref().map(|q| {
                let entries: Vec<wgpu::BindGroupEntry> = [q, &roots, &skin, &nrm, &reins, &lead, pts, tint].into_iter().enumerate().map(|(i, b)| wgpu::BindGroupEntry { binding: i as u32, resource: b.as_entire_binding() }).collect();
                dev.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("fur.comb"), layout: &pipe.get_bind_group_layout(0), entries: &entries })
            });
            Tuft { many: [p.herds, p.clumps, p.strands], asks, binds, skin, nrm, reins }
        }).collect())
    }

    pub fn pose(&self, queue: &wgpu::Queue, poses: &[Arc<Pose>]) -> Result<(), String> {
        for (t, p) in self.0.iter().zip(poses) {
            if std::mem::size_of_val(&p.skin[..]) as u64 != t.skin.size() || std::mem::size_of_val(&p.reins[..]) as u64 != t.reins.size() {
                return Err("The surface under the fur changed its vertices during a shot".into());
            }
            queue.write_buffer(&t.skin, 0, raw(&p.skin));
            queue.write_buffer(&t.nrm, 0, raw(&p.nrm));
            queue.write_buffer(&t.reins, 0, raw(&p.reins));
            t.asks.iter().for_each(|q| queue.write_buffer(q, WET, &p.wet.to_le_bytes()));
        }
        Ok(())
    }

    pub fn run(&self, pass: &mut wgpu::ComputePass) {
        let Some(pipe) = COMB.get() else { return };
        pass.set_pipeline(pipe);
        for stage in 0..3 {
            for t in &self.0 {
                pass.set_bind_group(0, &t.binds[stage], &[]);
                pass.dispatch_workgroups(t.many[stage].div_ceil(64), 1, 1);
            }
        }
    }
}
