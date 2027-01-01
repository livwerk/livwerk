use engine_core_mesh::v::*;

pub enum Keys {
    Rigid(Vec<Xf>),
    Soft(Vec<Vec<V3>>),
    Flex(crate::flex::Flex),
}

pub struct Motion {
    pub fps: f32,
    pub keys: Keys,
}

pub const GONE: Xf = Xf { x: [0.0; 3], y: [0.0; 3], z: [0.0; 3], t: [0.0; 3] };

impl Motion {
    fn spot(&self, t: f32, n: usize) -> (usize, usize, f32) {
        let q = (t * self.fps).clamp(0.0, n.saturating_sub(1) as f32);
        let i = (q as usize).min(n.saturating_sub(1));
        (i, (i + 1).min(n.saturating_sub(1)), q - i as f32)
    }

    pub fn at(&self, t: f32) -> Option<Xf> {
        let Keys::Rigid(l) = &self.keys else { return None };
        let (i, j, k) = self.spot(t, l.len());
        let (a, b) = (l[i], l[j]);
        if a == GONE || b == GONE || k < 1e-5 {
            return Some(a);
        }
        let m = |p: V3, q: V3| lerp(p, q, k);
        Some(Xf { x: m(a.x, b.x), y: m(a.y, b.y), z: m(a.z, b.z), t: m(a.t, b.t) })
    }

    pub fn shape(&self, t: f32) -> Option<Vec<V3>> {
        let l = match &self.keys {
            Keys::Soft(l) => l,
            Keys::Flex(f) => return Some(f.shape(t)),
            Keys::Rigid(_) => return None,
        };
        let (i, j, k) = self.spot(t, l.len());
        Some(l[i].iter().zip(&l[j]).map(|(a, b)| lerp(*a, *b, k)).collect())
    }

    pub fn flow(&self, _t: f32) -> Option<Vec<V3>> {
        None
    }

    pub fn drift(&self, t: f32) -> Option<V3> {
        let Keys::Flex(f) = &self.keys else { return None };
        Some(f.path.at(t))
    }
}
