use engine_core_mesh::noise::{Rng, hash3};
use engine_core_mesh::v::V3;

fn lk(x: u32, seed: u32) -> u32 {
    let mut x = x.wrapping_add(seed);
    x ^= x.wrapping_mul(0x6c50_b47c);
    x ^= x.wrapping_mul(0xb82f_1e52);
    x ^= x.wrapping_mul(0xc7af_e638);
    x ^= x.wrapping_mul(0x8d22_f6e6);
    x
}

fn owen(x: u32, seed: u32) -> u32 {
    lk(x.reverse_bits(), seed).reverse_bits()
}

fn sobol1(i: u32) -> u32 {
    let (mut v, mut y) = (1u32 << 31, 0u32);
    for b in 0..32 {
        if (i >> b) & 1 == 1 {
            y ^= v;
        }
        v ^= v >> 1;
    }
    y
}

fn hash2(a: u32, b: u32) -> u32 {
    hash3(a as i32, b as i32, 0x51ed, 0x2545_f491)
}

pub fn point(key: u32, index: u32, pair: u32) -> [f32; 2] {
    let seed = hash2(key, pair);
    let i = owen(index, seed);
    let (x, y) = (owen(i.reverse_bits(), hash2(seed, 1)), owen(sobol1(i), hash2(seed, 2)));
    [(x >> 8) as f32 * (1.0 / 16_777_216.0), (y >> 8) as f32 * (1.0 / 16_777_216.0)]
}

pub struct Smp {
    pub rng: Rng,
    qmc: Option<(u32, u32)>,
    dim: u32,
    pair: [f32; 2],
}

impl Smp {
    pub fn pcg(rng: Rng) -> Smp {
        Smp { rng, qmc: None, dim: 0, pair: [0.0; 2] }
    }
    pub fn sobol(key: u32, index: u32, rng: Rng) -> Smp {
        Smp { rng, qmc: Some((key, index)), dim: 0, pair: [0.0; 2] }
    }
    pub fn f32(&mut self) -> f32 {
        let Some((key, index)) = self.qmc else { return self.rng.f32() };
        let k = (self.dim & 1) as usize;
        if k == 0 {
            self.pair = point(key, index, self.dim >> 1);
        }
        self.dim += 1;
        self.pair[k]
    }
    pub fn dir(&mut self) -> V3 {
        self.rng.dir()
    }
}
