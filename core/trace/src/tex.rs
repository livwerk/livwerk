use crate::color;
use engine_core_mesh::v::V2;

pub trait Texels: Send + Sync {
    fn size(&self) -> (u32, u32);
    fn rgba(&self, x: u32, y: u32) -> [u8; 4];
    fn srgb(&self) -> bool;
}

#[derive(Clone, Debug)]
pub struct Tex {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>,
    pub srgb: bool,
}

impl Tex {
    pub fn new(w: u32, h: u32, srgb: bool) -> Tex {
        Tex { w, h, px: vec![0; (w * h * 4) as usize], srgb }
    }
    #[inline]
    pub fn at(&self, x: u32, y: u32) -> [u8; 4] {
        let i = ((y.min(self.h - 1) * self.w + x.min(self.w - 1)) * 4) as usize;
        [self.px[i], self.px[i + 1], self.px[i + 2], self.px[i + 3]]
    }
    #[inline]
    pub fn put(&mut self, x: u32, y: u32, c: [u8; 4]) {
        let i = ((y * self.w + x) * 4) as usize;
        self.px[i..i + 4].copy_from_slice(&c);
    }
}

impl Texels for Tex {
    fn size(&self) -> (u32, u32) {
        (self.w, self.h)
    }
    fn rgba(&self, x: u32, y: u32) -> [u8; 4] {
        self.at(x, y)
    }
    fn srgb(&self) -> bool {
        self.srgb
    }
}

pub fn sample(t: &dyn Texels, uv: V2) -> [f32; 4] {
    let (w, h) = t.size();
    if w == 0 || h == 0 {
        return [1.0; 4];
    }
    let (fx, fy) = (uv[0] * w as f32 - 0.5, uv[1] * h as f32 - 0.5);
    let (x0, y0) = (fx.floor(), fy.floor());
    let (tx, ty) = (fx - x0, fy - y0);
    let wrap = |v: f32, n: u32| (v as i64).rem_euclid(n as i64) as u32;
    let (xa, xb, ya, yb) = (wrap(x0, w), wrap(x0 + 1.0, w), wrap(y0, h), wrap(y0 + 1.0, h));
    let lut = color::lut();
    let srgb = t.srgb();
    let get = |x: u32, y: u32| -> [f32; 4] {
        let c = t.rgba(x, y);
        if srgb { [lut[c[0] as usize], lut[c[1] as usize], lut[c[2] as usize], c[3] as f32 / 255.0] } else { c.map(|v| v as f32 / 255.0) }
    };
    let (a, b, c, d) = (get(xa, ya), get(xb, ya), get(xa, yb), get(xb, yb));
    core::array::from_fn(|k| (a[k] * (1.0 - tx) + b[k] * tx) * (1.0 - ty) + (c[k] * (1.0 - tx) + d[k] * tx) * ty)
}
