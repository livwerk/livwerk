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

pub type Hair = (Arc<Plan>, Pose);

#[derive(Clone, Copy)]
pub struct Tri {
    pub at: u32,
    pub p: [[f32; 4]; 3],
    pub n: [[f32; 4]; 3],
}

pub struct Fluid {
    pub x: Vec<V3>,
    pub v: Vec<V3>,
    pub size: Vec<f32>,
    pub d: f32,
    pub cell: f32,
    pub tube: Vec<[[V3; 3]; 3]>,
}

pub const KEYS: usize = 3;

pub struct Part {
    pub first: u32,
    pub base: u32,
    pub idx: Vec<u32>,
}

#[derive(Clone, Copy, Default, PartialEq)]
pub struct Blend {
    pub a: usize,
    pub b: usize,
    pub k: f32,
}

#[derive(Default)]
pub struct Keys {
    pub times: Vec<f32>,
    pub skins: Vec<Vec<[f32; 4]>>,
    pub poses: Vec<Vec<Pose>>,
}

impl Keys {
    pub fn times(of: &[f32]) -> Vec<f32> {
        let (lo, hi) = of.iter().fold((f32::MAX, f32::MIN), |(a, b), t| (a.min(*t), b.max(*t)));
        let n = of.len().min(KEYS);
        (0..n).map(|i| if n > 1 { lo + (hi - lo) * i as f32 / (n - 1) as f32 } else { lo }).collect()
    }

    pub fn at(&self, t: f32) -> Blend {
        let l = &self.times;
        let b = l.partition_point(|k| *k <= t).clamp(1, l.len().max(2) - 1).min(l.len().saturating_sub(1));
        let a = b.saturating_sub(1);
        Blend { a, b, k: if a == b { 0.0 } else { ((t - l[a]) / (l[b] - l[a]).max(1e-9)).clamp(0.0, 1.0) } }
    }

    pub fn is_empty(&self) -> bool {
        self.skins.iter().all(Vec::is_empty) && self.poses.iter().all(Vec::is_empty)
    }
}

pub struct Step {
    pub cam: Camera,
    pub at: Vec<Xf>,
    pub time: f32,
    pub kinds: Vec<[u32; 4]>,
}

#[derive(Clone, Copy, Default)]
pub struct Dot {
    pub alb: V3,
    pub z: f32,
    pub n: V3,
    pub id: u32,
    pub p: V3,
    pub veil: u32,
    pub stain: V3,
    pub lit: f32,
    pub glow: f32,
    pub shine: f32,
    pub rough: f32,
    pub metal: f32,
    pub wet: f32,
    pub hair: bool,
    pub shut: f32,
}

pub struct Look {
    pub aa: u32,
    pub wide: f32,
    pub soft: f32,
    pub rays: u32,
    pub reach: f32,
    pub glass: f32,
    pub seed: u32,
    pub key: V3,
    pub grain: f32,
}

pub struct Flat {
    pub mips: Vec<(u32, u32, Vec<V3>)>,
    pub tones: Vec<V3>,
    pub full: f32,
}

pub struct Shown {
    pub px: Vec<u8>,
    pub id: Vec<u32>,
    pub depth: Vec<f32>,
}
