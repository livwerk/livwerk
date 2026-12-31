use crate::v::*;
use engine_core_base::fm;

#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        let mut r = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(0x1405_7B7E_F767_814F));
        r.u32();
        r
    }
    pub fn u32(&mut self) -> u32 {
        let old = self.0;
        self.0 = old.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        let x = (((old >> 18) ^ old) >> 27) as u32;
        x.rotate_right((old >> 59) as u32)
    }
    pub fn f32(&mut self) -> f32 {
        (self.u32() >> 8) as f32 * (1.0 / 16_777_216.0)
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f32()
    }
    pub fn dir(&mut self) -> V3 {
        loop {
            let v = [self.range(-1.0, 1.0), self.range(-1.0, 1.0), self.range(-1.0, 1.0)];
            let l = dot(v, v);
            if l > 1e-4 && l <= 1.0 {
                return mul(v, 1.0 / fm::sqrtf(l));
            }
        }
    }
}

#[inline]
pub fn hash3(x: i32, y: i32, z: i32, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x8DA6_B343) ^ (y as u32).wrapping_mul(0xD816_3841) ^ (z as u32).wrapping_mul(0xCB1A_B31F) ^ seed.wrapping_mul(0x9E37_79B9);
    h ^= h >> 16;
    h = h.wrapping_mul(0x7FEB_352D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846C_A68B);
    h ^ (h >> 16)
}

#[inline]
fn unit(h: u32) -> f32 {
    (h >> 8) as f32 * (1.0 / 16_777_216.0)
}

#[inline]
fn fade(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

pub fn perlin(p: V3, seed: u32) -> f32 {
    let f = [fm::floorf(p[0]), fm::floorf(p[1]), fm::floorf(p[2])];
    let (ix, iy, iz) = (f[0] as i32, f[1] as i32, f[2] as i32);
    let (x, y, z) = (p[0] - f[0], p[1] - f[1], p[2] - f[2]);
    let grad = |dx: i32, dy: i32, dz: i32| -> f32 {
        let h = hash3(ix.wrapping_add(dx), iy.wrapping_add(dy), iz.wrapping_add(dz), seed);
        let (gx, gy, gz) = (x - dx as f32, y - dy as f32, z - dz as f32);
        match h % 12 {
            0 => gx + gy,
            1 => -gx + gy,
            2 => gx - gy,
            3 => -gx - gy,
            4 => gx + gz,
            5 => -gx + gz,
            6 => gx - gz,
            7 => -gx - gz,
            8 => gy + gz,
            9 => -gy + gz,
            10 => gy - gz,
            _ => -gy - gz,
        }
    };
    let (u, v, w) = (fade(x), fade(y), fade(z));
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let x00 = mix(grad(0, 0, 0), grad(1, 0, 0), u);
    let x10 = mix(grad(0, 1, 0), grad(1, 1, 0), u);
    let x01 = mix(grad(0, 0, 1), grad(1, 0, 1), u);
    let x11 = mix(grad(0, 1, 1), grad(1, 1, 1), u);
    mix(mix(x00, x10, v), mix(x01, x11, v), w)
}

pub fn fbm(p: V3, octaves: u32, lacunarity: f32, gain: f32, seed: u32) -> f32 {
    let (mut sum, mut amp, mut norm, mut q) = (0f32, 1f32, 0f32, p);
    for o in 0..octaves.max(1) {
        sum += amp * perlin(q, seed.wrapping_add(o.wrapping_mul(0x632B_E5AB)));
        norm += amp;
        amp *= gain;
        q = mul(q, lacunarity);
    }
    sum / norm
}

pub fn cells(p: V3, seed: u32) -> (f32, f32, f32) {
    let f = [fm::floorf(p[0]), fm::floorf(p[1]), fm::floorf(p[2])];
    let (mut d1, mut d2, mut id) = (f32::INFINITY, f32::INFINITY, 0f32);
    for dz in -1..=1 {
        for dy in -1..=1 {
            for dx in -1..=1 {
                let c = [(f[0] as i32).wrapping_add(dx), (f[1] as i32).wrapping_add(dy), (f[2] as i32).wrapping_add(dz)];
                let h = hash3(c[0], c[1], c[2], seed);
                let q = [c[0] as f32 + unit(h), c[1] as f32 + unit(hash3(c[0], c[1], c[2], seed ^ 0x5bd1_e995)), c[2] as f32 + unit(hash3(c[0], c[1], c[2], seed ^ 0x27d4_eb2f))];
                let d = dist(p, q);
                if d < d1 {
                    (d2, d1, id) = (d1, d, unit(h.rotate_left(13)));
                } else if d < d2 {
                    d2 = d;
                }
            }
        }
    }
    (d1, d2, id)
}
