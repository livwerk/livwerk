use crate::q::{self, Q};
use engine_core_mesh::v::*;

#[derive(Clone, Debug)]
pub struct Bone {
    pub name: String,
    pub parent: i32,
    pub t: V3,
    pub r: Q,
    pub s: V3,
    pub tail: V3,
}

#[derive(Clone, Debug, Default)]
pub struct Rig {
    pub bones: Vec<Bone>,
}

pub type Local = (V3, Q, V3);

impl Rig {
    pub fn find(&self, name: &str) -> Option<usize> {
        self.bones.iter().position(|b| b.name == name)
    }
    pub fn rest_local(&self) -> Vec<Local> {
        self.bones.iter().map(|b| (b.t, b.r, b.s)).collect()
    }
    pub fn world(&self, local: &[Local]) -> Vec<Xf> {
        let mut out: Vec<Xf> = Vec::with_capacity(self.bones.len());
        for (i, b) in self.bones.iter().enumerate() {
            let m = q::compose(local[i].0, local[i].1, local[i].2);
            out.push(if b.parent >= 0 { out[b.parent as usize].mul(m) } else { m });
        }
        out
    }
    pub fn rest_world(&self) -> Vec<Xf> {
        self.world(&self.rest_local())
    }
    pub fn skin_mats(&self, local: &[Local]) -> Vec<Xf> {
        let (now, rest) = (self.world(local), self.rest_world());
        now.iter().zip(&rest).map(|(n, r)| n.mul(r.inverse().unwrap_or(Xf::ID))).collect()
    }
}
