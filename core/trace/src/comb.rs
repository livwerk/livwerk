use crate::coat::Feel;
use engine_core_mesh::v::*;

pub const KNOTS: usize = 7;

#[derive(Clone, Copy, Debug)]
pub struct Shape {
    pub length: f32,
    pub half: f32,
    pub taper: f32,
    pub fluff: f32,
    pub frizz: f32,
    pub curl: f32,
    pub clump: f32,
    pub seed: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Root {
    pub tri: [u32; 3],
    pub w: [f32; 3],
    pub guide: [u32; 3],
    pub pull: [f32; 3],
    pub long: f32,
    pub clump: u32,
    pub herd: u32,
}

#[derive(Clone, Debug)]
pub struct Plan {
    pub segs: u32,
    pub strands: u32,
    pub clumps: u32,
    pub herds: u32,
    pub guides: u32,
    pub shape: Shape,
    pub roots: Vec<Root>,
    pub tint: Vec<[[u8; 4]; 2]>,
    pub mat: u32,
    pub obj: u32,
    pub feel: Feel,
}

#[derive(Clone, Debug, Default)]
pub struct Pose {
    pub skin: Vec<[f32; 4]>,
    pub nrm: Vec<[f32; 4]>,
    pub reins: Vec<[f32; 4]>,
    pub wet: f32,
}

impl Plan {
    pub fn points(&self) -> usize {
        self.strands as usize * (self.segs as usize + 1)
    }

    pub fn lead(&self) -> usize {
        (self.herds + self.clumps) as usize * (self.segs as usize + 1)
    }
}

impl Pose {
    pub fn new(pos: &[V3], nrm: &[V3], soak: &[f32], reins: impl Iterator<Item = [V3; KNOTS]>, wet: f32) -> Pose {
        let skin = pos.iter().enumerate().map(|(i, p)| [p[0], p[1], p[2], soak.get(i).copied().unwrap_or(0.0)]).collect();
        Pose { skin, nrm: nrm.iter().map(|n| [n[0], n[1], n[2], 0.0]).collect(), reins: reins.flatten().map(|p| [p[0], p[1], p[2], 0.0]).collect(), wet }
    }

    pub fn mix(&self, o: &Pose, k: f32) -> Pose {
        let l = |a: &[[f32; 4]], b: &[[f32; 4]]| a.iter().zip(b).map(|(a, b)| core::array::from_fn(|j| a[j] + (b[j] - a[j]) * k)).collect();
        Pose { skin: l(&self.skin, &o.skin), nrm: l(&self.nrm, &o.nrm), reins: l(&self.reins, &o.reins), wet: self.wet + (o.wet - self.wet) * k }
    }
}
