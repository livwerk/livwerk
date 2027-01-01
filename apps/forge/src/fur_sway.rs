use crate::fur_comb::Curve;
use engine_core_mesh::v::*;

pub struct Sway {
    pub fps: f32,
    pub keys: Vec<Vec<Curve>>,
}

impl Sway {
    pub fn at(&self, t: f32, seats: &[Xf]) -> Vec<Curve> {
        let q = (t * self.fps).clamp(0.0, (self.keys.len() - 1) as f32);
        let i = q as usize;
        let (a, b, k) = (&self.keys[i], &self.keys[(i + 1).min(self.keys.len() - 1)], q - i as f32);
        seats.iter().enumerate().map(|(g, s)| core::array::from_fn(|j| s.dir(lerp(a[g][j], b[g][j], k)))).collect()
    }
}
