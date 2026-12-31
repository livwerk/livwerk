use crate::args;
use engine_api::{ApiError, Value};
use engine_core_base::fm;
use engine_core_mesh::v::*;
use engine_core_trace::{Camera, env::Env};
use std::sync::Arc;

pub struct Photo {
    w: usize,
    h: usize,
    px: Vec<V3>,
}

#[derive(Clone)]
pub struct View {
    pub photo: Arc<Photo>,
    pub turn: (f32, f32),
    pub gain: f32,
    pub blur: f32,
}

const WIDE: usize = 2048;

impl Photo {
    pub fn load(path: &std::path::Path) -> Result<Photo, ApiError> {
        let b = std::fs::read(path).map_err(|e| crate::cmd_io::io_err("read panorama", path, e))?;
        let i = engine_assets::hdr::parse_hdr(&b).map_err(|e| ApiError::new("bad_file", e))?;
        Ok(Photo { w: i.width as usize, h: i.height as usize, px: i.rgb })
    }

    fn env(&self, turn: f32, gain: f32) -> Env {
        let k = self.w.div_ceil(WIDE);
        let (w, h) = (self.w / k, self.h / k);
        let px = (0..w * h).map(|i| mul((0..k * k).fold([0f32; 3], |s, j| add(s, self.px[(i / w * k + j / k) * self.w + i % w * k + j % k])), 1.0 / (k * k) as f32)).collect();
        Env::new("photo", w, h, px, gain, turn)
    }

    fn at(&self, u: f32, v: f32) -> V3 {
        let (x, y) = (u * self.w as f32 - 0.5, (v * self.h as f32 - 0.5).clamp(0.0, self.h as f32 - 1.0));
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let col = |k: i64| k.rem_euclid(self.w as i64) as usize;
        let (a, b) = (col(x0 as i64), col(x0 as i64 + 1));
        let (r, s) = (y0 as usize * self.w, (y0 as usize + 1).min(self.h - 1) * self.w);
        lerp(lerp(self.px[r + a], self.px[r + b], fx), lerp(self.px[s + a], self.px[s + b], fx), fy)
    }
}

impl View {
    pub fn of(photo: Arc<Photo>, a: &Value) -> View {
        let r = args::f(a, "turn", 0.0).to_radians();
        View { photo, turn: (fm::cosf(r), fm::sinf(r)), gain: args::f(a, "gain", 1.0), blur: args::f(a, "blur", 0.0).clamp(0.0, 1.0) }
    }

    pub fn light(a: &Value) -> Result<Option<(View, Env)>, ApiError> {
        let Some(path) = a["path"].as_str() else { return Ok(None) };
        let v = View::of(Arc::new(Photo::load(std::path::Path::new(path))?), a);
        let env = v.photo.env(args::f(a, "turn", 0.0), v.gain);
        Ok(Some((v, env)))
    }

    pub fn see(&self, d: V3) -> V3 {
        let (c, s) = self.turn;
        let (x, z) = (d[0] * c - d[2] * s, d[0] * s + d[2] * c);
        let y = d[1].clamp(-1.0, 1.0);
        mul(self.photo.at(fm::atan2f(x, z) / (2.0 * fm::PIF) + 0.5, fm::atan2f(fm::sqrtf((1.0 - y * y).max(0.0)), y) / fm::PIF), self.gain)
    }

    pub fn through(&self, cam: &Camera, d: V3, x: u32, y: u32) -> V3 {
        let r = (cam.aperture / cam.focus.max(1e-3) + self.blur * 0.1).min(0.4);
        if r < 0.0012 {
            return self.see(d);
        }
        let n = if r < 0.01 { 14 } else { 40 };
        let spin = crate::smoke::dither(x, y, 3) * 2.0 * fm::PIF;
        let sum = (0..n).fold([0f32; 3], |s, k| {
            let (q, a) = (r * fm::sqrtf((k as f32 + 0.5) / n as f32), spin + k as f32 * 2.399_963);
            let c = self.see(norm(add(d, add(mul(cam.right, q * fm::cosf(a)), mul(cam.up, q * fm::sinf(a))))));
            let top = c[0].max(c[1]).max(c[2]);
            add(s, if top > 40.0 { mul(c, 40.0 / top) } else { c })
        });
        mul(sum, 1.0 / n as f32)
    }
}
