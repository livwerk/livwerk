use crate::env::Env;
use engine_core_base::fm;
use engine_core_mesh::v::*;
use std::sync::Arc;

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub pos: V3,
    pub fwd: V3,
    pub right: V3,
    pub up: V3,
    pub tan_half: f32,
    pub ortho: Option<f32>,
    pub shift: [f32; 2],
    pub aperture: f32,
    pub focus: f32,
}

impl Camera {
    pub fn look(pos: V3, target: V3, up_hint: V3, fov_deg: f32) -> Camera {
        let fwd = norm_or(sub(target, pos), Z);
        let mut right = cross(up_hint, fwd);
        if len(right) < 1e-6 {
            right = cross(Z, fwd);
        }
        if len(right) < 1e-6 {
            right = X;
        }
        let right = norm(right);
        Camera { pos, fwd, right, up: cross(fwd, right), tan_half: fm::tanf(rad(fov_deg * 0.5)), ortho: None, shift: [0.0; 2], aperture: 0.0, focus: dist(pos, target) }
    }

    pub fn ray(&self, sx: f32, sy: f32, aspect: f32) -> (V3, V3) {
        let (sx, sy) = (sx - self.shift[0], sy - self.shift[1]);
        match self.ortho {
            Some(h) => (add(self.pos, add(mul(self.right, sx * h * aspect), mul(self.up, sy * h))), self.fwd),
            None => (self.pos, norm(add(self.fwd, add(mul(self.right, sx * self.tan_half * aspect), mul(self.up, sy * self.tan_half))))),
        }
    }

    pub fn project(&self, p: V3, aspect: f32) -> Option<(f32, f32, f32)> {
        let d = sub(p, self.pos);
        let z = dot(d, self.fwd);
        let (sx, sy) = match self.ortho {
            Some(h) => (dot(d, self.right) / (h * aspect), dot(d, self.up) / h),
            None if z > 1e-6 => (dot(d, self.right) / (z * self.tan_half * aspect), dot(d, self.up) / (z * self.tan_half)),
            None => return None,
        };
        Some((sx + self.shift[0], sy + self.shift[1], z))
    }
}

#[derive(Clone, Debug)]
pub enum Lamp {
    Dir { to: V3, rgb: V3, size: f32, aspect: f32, boxy: f32, focus: f32 },
    Local { pos: V3, rgb: V3, range: f32, radius: f32, cone: f32, axis: V3, shadow: bool },
}

pub fn lamp_axes(to: V3) -> (V3, V3) {
    let s = cross(Y, mul(to, -1.0));
    let right = if dot(s, s) > 1e-10 { mul(s, 1.0 / len(s).max(1e-6)) } else { X };
    (right, cross(mul(to, -1.0), right))
}

#[derive(Clone, Default)]
pub struct Sky {
    pub env: [V3; 3],
    pub map: Option<Arc<Env>>,
}

impl Sky {
    pub fn radiance(&self, d: V3) -> V3 {
        if let Some(m) = &self.map {
            return m.radiance(d);
        }
        let s = |x: f32| {
            let t = x.clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let (up, down) = (s(d[1]), s(-d[1]));
        let [k, h, g] = self.env;
        add(h, add(mul(sub(k, h), up), mul(sub(g, h), down)))
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Backdrop {
    Gradient(V3, V3),
    Env,
}

impl Backdrop {
    pub fn at(&self, sky: &Sky, d: V3, v: f32) -> V3 {
        match self {
            Backdrop::Gradient(top, bottom) => lerp(*top, *bottom, v.clamp(0.0, 1.0)),
            Backdrop::Env => sky.radiance(d),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct FogVol {
    pub at: V3,
    pub size: V3,
    pub density: f32,
    pub color: V3,
    pub wisp: f32,
}

#[derive(Clone, Debug)]
pub struct Fog {
    pub density: f32,
    pub start: f32,
    pub color: V3,
    pub low: f32,
    pub height: f32,
    pub falloff: f32,
    pub sun: V3,
    pub aniso: f32,
    pub patch: f32,
    pub patch_size: f32,
    pub wind: V3,
    pub vols: Vec<FogVol>,
}

impl Default for Fog {
    fn default() -> Fog {
        Fog { density: 0.0, start: 0.0, color: [0.6, 0.62, 0.66], low: 0.0, height: 0.0, falloff: 1.0, sun: [0.0; 3], aniso: 0.6, patch: 0.0, patch_size: 6.0, wind: [0.0; 3], vols: Vec::new() }
    }
}

impl Fog {
    pub fn on(&self) -> bool {
        self.density > 0.0 || self.low > 0.0 || !self.vols.is_empty()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Display {
    pub exposure: f32,
    pub contrast: f32,
    pub shoulder: f32,
    pub white: f32,
    pub saturation: f32,
    pub agx: bool,
    pub temp: f32,
    pub tint: f32,
    pub lift: f32,
    pub vignette: f32,
    pub grain: f32,
    pub glow: f32,
    pub glow_mm: f32,
    pub glow_at: f32,
    pub light: f32,
    pub auto: f32,
}

impl Default for Display {
    fn default() -> Display {
        Display { exposure: 1.0, contrast: 1.0, shoulder: 0.7, white: 4.0, saturation: 1.0, agx: false, temp: 0.0, tint: 0.0, lift: 0.0, vignette: 0.0, grain: 0.0, glow: 0.0, glow_mm: 30.0, glow_at: 1.0, light: 0.9, auto: 0.0 }
    }
}

#[derive(Clone)]
pub struct Setup {
    pub cam: Camera,
    pub lamps: Vec<Lamp>,
    pub sky: Sky,
    pub backdrop: Backdrop,
    pub fog: Fog,
    pub display: Display,
    pub time: f32,
    pub open: f32,
}
