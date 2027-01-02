use crate::comb::{Plan, Pose};
use crate::setup::Camera;
use engine_core_mesh::v::*;
use std::sync::Arc;

pub const RIGID: u32 = 0;
pub const SOFT: u32 = 1;
pub const COAT: u32 = 2;
pub const FLOW: u32 = 3;
pub const LOST: u32 = 4;
pub const LIVE: u32 = 16;
pub const SLOTS: usize = 5;

pub type Hair = (Arc<Plan>, Arc<Pose>);

#[derive(Clone, Copy)]
pub struct Tri {
    pub at: u32,
    pub p: [[f32; 4]; 3],
    pub n: [[f32; 4]; 3],
}

#[derive(Clone, Copy)]
pub struct Probe {
    pub o: V3,
    pub n: V3,
    pub reach: f32,
    pub phase: f32,
    pub who: u32,
}

pub struct Step {
    pub cam: Camera,
    pub at: Vec<Xf>,
    pub time: f32,
    pub kinds: Vec<[u32; 4]>,
    pub flow: Vec<(u32, [V3; 3])>,
}

pub struct Shown {
    pub px: Vec<u8>,
    pub id: Vec<u32>,
    pub depth: Vec<f32>,
}
