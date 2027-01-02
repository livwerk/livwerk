use super::coat::Pelt;
use super::live::{Live, POSE, f32s, raw_xf, u32s};
use super::run::device;
use super::{pack, skin};
use engine_core_mesh::v::*;
use engine_core_trace::Shot;
use engine_core_trace::reel::{Blend, Fluid, Keys};

type Made<'a> = (&'a [wgpu::Buffer], &'a wgpu::Buffer, u32);

fn corners(l: &[[V3; 3]]) -> Vec<u8> {
    crate::film_kit::raw(l.iter().flatten().map(|p| [p[0], p[1], p[2], 0.0]))
}

impl Live {
    pub fn pour(&mut self, first: u32, slots: u32, sink: V3, f: &Fluid) -> Result<(), String> {
        let gpu = device()?;
        let many = self.shape().1.1 as u64 * 48;
        let way = self.way.get_or_insert_with(|| gpu.device.create_buffer(&wgpu::BufferDescriptor { label: Some("gpu_trace.way"), size: many, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }));
        let at = self.slot[first as usize] - self.still / 3;
        let tube = &f.tube[..f.tube.len().min(slots as usize)];
        for (b, k) in [(&self.rest[0], 0), (&self.rest[1], 1), (&*way, 2)] {
            gpu.queue.write_buffer(b, at as u64 * 48, &corners(&tube.iter().map(|t| t[k]).collect::<Vec<_>>()));
        }
        let used = tube.len() as u32;
        skin::weave(f, &skin::Onto { first: at + used, slots: slots - used, sink, pos: &self.rest[0], nrm: &self.rest[1], way })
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
        self.build(gpu, true);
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

    pub fn light(&self) -> Result<Vec<[f32; 4]>, String> {
        let gpu = device()?;
        let k = 1.0 / self.done.max(1) as f32;
        let b = crate::film_kit::fetch(gpu, &[&self.accs[0]])?;
        let f = |b: &[u8]| f32::from_le_bytes([b[0], b[1], b[2], b[3]]) * k;
        Ok(b[0].chunks_exact(16).map(|p| [f(p), f(&p[4..]), f(&p[8..]), f(&p[12..])]).collect())
    }

    pub fn way(&self) -> Option<&wgpu::Buffer> {
        self.way.as_ref()
    }

    pub fn aim(&self, shot: &Shot) -> Result<(), String> {
        let gpu = device()?;
        let w = pack::world(shot, self.bounds, self.bump, self.w, self.h, self.cuts, self.sea.as_ref());
        gpu.queue.write_buffer(&self.params, 0, &u32s(&w.params));
        let l = f32s(&w.lamps);
        if l.len() as u64 == self.lamps.size() {
            gpu.queue.write_buffer(&self.lamps, 0, &l);
        }
        let vols = f32s(&w.fogv);
        if let Some((_, b)) = self.named.iter().find(|n| n.0 == 21).filter(|n| n.1.size() == vols.len() as u64) {
            gpu.queue.write_buffer(b, 0, &vols);
        }
        Ok(())
    }

    pub fn repaint(&self, mats: &[engine_core_trace::Mat]) -> Result<(), String> {
        let b = u32s(&pack::skins(mats).0);
        device()?.queue.write_buffer(&self.mats, 0, &b[..b.len().min(self.mats.size() as usize)]);
        Ok(())
    }
}
