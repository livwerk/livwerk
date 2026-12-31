use crate::q::{self, Q};
use crate::rig::{Local, Rig};
use engine_core_mesh::v::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chan {
    T,
    R,
    S,
}

#[derive(Clone, Debug)]
pub struct Track {
    pub bone: String,
    pub chan: Chan,
    pub times: Vec<f32>,
    pub vals: Vec<f32>,
    pub step: bool,
}

#[derive(Clone, Debug)]
pub struct MTrack {
    pub obj: String,
    pub names: Vec<String>,
    pub times: Vec<f32>,
    pub vals: Vec<f32>,
    pub step: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Clip {
    pub rig: String,
    pub duration: f32,
    pub tracks: Vec<Track>,
    pub morph: Vec<MTrack>,
}

pub fn lerp_keys(k: &[(f32, f32)], t: f32) -> f32 {
    if k.is_empty() {
        return 0.0;
    }
    let i = k.partition_point(|x| x.0 <= t);
    if i == 0 {
        return k[0].1;
    }
    if i >= k.len() {
        return k[k.len() - 1].1;
    }
    let (a, b) = (k[i - 1], k[i]);
    let span = b.0 - a.0;
    if span > 1e-9 { a.1 + (b.1 - a.1) * (t - a.0) / span } else { a.1 }
}

impl MTrack {
    pub fn at(&self, t: f32) -> Vec<f32> {
        let (n, w) = (self.times.len(), self.names.len());
        if n == 0 {
            return vec![0.0; w];
        }
        let key = |i: usize| &self.vals[i * w..i * w + w];
        let i = self.times.partition_point(|x| *x <= t);
        if i == 0 || i >= n {
            return key(if i == 0 { 0 } else { n - 1 }).to_vec();
        }
        if self.step {
            return key(i - 1).to_vec();
        }
        let span = self.times[i] - self.times[i - 1];
        let f = if span > 1e-9 { (t - self.times[i - 1]) / span } else { 0.0 };
        key(i - 1).iter().zip(key(i)).map(|(a, b)| a + (b - a) * f).collect()
    }
}

impl Track {
    fn width(&self) -> usize {
        if self.chan == Chan::R { 4 } else { 3 }
    }
    pub fn at(&self, t: f32) -> [f32; 4] {
        let (n, w) = (self.times.len(), self.width());
        let key = |i: usize| -> [f32; 4] { core::array::from_fn(|k| if k < w { self.vals[i * w + k] } else { 0.0 }) };
        if n == 0 {
            return [0.0, 0.0, 0.0, 1.0];
        }
        let i = self.times.partition_point(|x| *x <= t);
        if i == 0 {
            return key(0);
        }
        if i >= n {
            return key(n - 1);
        }
        let (a, b) = (key(i - 1), key(i));
        if self.step {
            return a;
        }
        let span = self.times[i] - self.times[i - 1];
        let f = if span > 1e-9 { (t - self.times[i - 1]) / span } else { 0.0 };
        if self.chan == Chan::R { q::slerp(a, b, f) } else { core::array::from_fn(|k| a[k] + (b[k] - a[k]) * f) }
    }
}

impl Clip {
    pub fn pose(&self, rig: &Rig, t: f32) -> Vec<Local> {
        let mut local = rig.rest_local();
        for tr in &self.tracks {
            let Some(b) = rig.find(&tr.bone) else { continue };
            let v = tr.at(t);
            match tr.chan {
                Chan::T => local[b].0 = [v[0], v[1], v[2]],
                Chan::R => local[b].1 = q::normalize(v as Q),
                Chan::S => local[b].2 = [v[0], v[1], v[2]],
            }
        }
        local
    }
}

pub fn skin(pos: &[V3], nrm: &[V3], joints: &[[u16; 4]], weights: &[[f32; 4]], mats: &[Xf]) -> (Vec<V3>, Vec<V3>) {
    let mut out = (Vec::with_capacity(pos.len()), Vec::with_capacity(pos.len()));
    for v in 0..pos.len() {
        let (mut p, mut n) = ([0f32; 3], [0f32; 3]);
        for k in 0..4 {
            let w = weights[v][k];
            if w > 0.0 {
                if let Some(m) = mats.get(joints[v][k] as usize) {
                    p = madd(p, m.point(pos[v]), w);
                    n = madd(n, m.normal(nrm[v]), w);
                }
            }
        }
        out.0.push(p);
        out.1.push(norm_or(n, nrm[v]));
    }
    out
}
