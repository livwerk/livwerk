use crate::gpu::{Field, field};
use crate::rays::Near;
use engine_core_base::fm;
use engine_core_mesh::v::*;
use engine_core_trace::reel::Probe;

const LEAST: usize = 1_500_000;

pub struct Shut<'a> {
    near: &'a Near,
    field: Option<Field>,
    rays: u32,
    apart: bool,
}

pub fn device(points: usize, rays: u32) -> Option<String> {
    if points * (rays as usize) < LEAST {
        return None;
    }
    crate::gpu::guard(crate::gpu::describe).ok()
}

impl<'a> Shut<'a> {
    pub fn new(near: &'a Near, rays: u32, apart: bool, fast: bool) -> Shut<'a> {
        Shut { near, field: if fast { crate::gpu::guard(|| field(near, rays, apart)).ok() } else { None }, rays, apart }
    }

    pub fn open(&self, l: Vec<Probe>, few: bool) -> Vec<f32> {
        if let Some(f) = &self.field
            && let Ok(v) = f.open(l.clone())
        {
            return v;
        }
        const RUN: usize = 64;
        crate::par::rows_if(!few, l.len().div_ceil(RUN) as u32, &|r| l[r as usize * RUN..((r as usize + 1) * RUN).min(l.len())].iter().map(|p| self.one(p)).collect::<Vec<f32>>()).into_iter().flatten().collect()
    }

    fn one(&self, p: &Probe) -> f32 {
        let t = perp(p.n);
        let b = cross(p.n, t);
        let mut open = 0f32;
        for s in 0..self.rays {
            let u = (s as f32 + 0.5) / self.rays as f32;
            let ph = 2.399_963 * s as f32 + p.phase;
            let r = fm::sqrtf(u);
            let d = norm(add(add(mul(t, r * fm::cosf(ph)), mul(b, r * fm::sinf(ph))), mul(p.n, fm::sqrtf(1.0 - u))));
            let hit = if self.apart { self.near.contact(p.o, d, p.reach, p.who) } else { self.near.rays.hit(p.o, d, 0.0, p.reach) };
            open += hit.map_or(1.0, |h| (h.t / p.reach).min(1.0) * 0.8);
        }
        open / self.rays as f32
    }
}
