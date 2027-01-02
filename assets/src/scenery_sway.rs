use crate::scenery::StaticMesh;
use glam::Vec3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwayVertex {
    pub level: u8,
    pub branch_root: [f32; 3],
    pub branch_len: f32,
    pub leaf_root: [f32; 3],
    pub leaf_len: f32,
    pub phase: f32,
}

impl SwayVertex {
    pub const TRUNK: SwayVertex = SwayVertex { level: 0, branch_root: [0.0; 3], branch_len: 1.0, leaf_root: [0.0; 3], leaf_len: 1.0, phase: 0.0 };

    pub fn pack(&self, p: Vec3) -> u16 {
        let w = |root: [f32; 3], len: f32| ((p - Vec3::from(root)).length() / len.max(1e-6)).clamp(0.0, 1.0);
        let b = if self.level >= 1 { w(self.branch_root, self.branch_len).powf(1.5) } else { 0.0 };
        let l = if self.level >= 2 { w(self.leaf_root, self.leaf_len) } else { 0.0 };
        bits(b, l, self.phase)
    }
}

pub(crate) fn bits(branch: f32, leaf: f32, phase: f32) -> u16 {
    let q = |x: f32, n: u16| (x * n as f32).round() as u16;
    (q(branch.clamp(0.0, 1.0), 31) << 10) | (q(leaf.clamp(0.0, 1.0), 15) << 6) | (q(phase.rem_euclid(1.0), 64) & 63)
}

pub fn unpack(x: i16) -> [f32; 3] {
    let d = x.max(0) as u32;
    [((d >> 10) & 31) as f32 / 31.0, ((d >> 6) & 15) as f32 / 15.0, (d & 63) as f32 / 64.0]
}

impl StaticMesh {
    pub fn with_bend(mut self, bend: &[u16]) -> StaticMesh {
        if bend.len() == self.vertex_count() {
            bend.iter().enumerate().for_each(|(i, b)| self.set_extra(i, *b as i16));
        }
        self
    }

    pub fn with_sway(mut self, sway: &[SwayVertex]) -> Result<StaticMesh, String> {
        let n = self.vertex_count();
        if sway.len() != n {
            return Err(format!("Static mesh: {} sway entries, but {n} vertices (same number needed)", sway.len()));
        }
        for (i, s) in sway.iter().enumerate() {
            if !(s.branch_len > 0.0 && s.leaf_len > 0.0 && s.phase.is_finite()) || s.level > 2 {
                return Err(format!("Static mesh: vertex {i} has invalid sway data (level 0 … 2, branch and leaf length above 0): {s:?}"));
            }
            let packed = s.pack(self.position(i));
            self.set_extra(i, packed as i16);
        }
        Ok(self)
    }
}
