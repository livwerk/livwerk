#[derive(Clone, Debug)]
pub struct Rng {
    s: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng { s: seed ^ 0x6A09_E667_F3BC_C909 }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.s = self.s.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.s;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn f(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 * (1.0 / 16_777_216.0)
    }

    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.f()
    }

    pub fn signed(&mut self) -> f32 {
        self.f() * 2.0 - 1.0
    }

    pub fn below(&mut self, n: u32) -> u32 {
        (((self.next_u64() >> 32) * n as u64) >> 32) as u32
    }

    pub fn chance(&mut self, p: f32) -> bool {
        self.f() < p
    }

    pub fn normal(&mut self) -> f32 {
        let s = self.f() + self.f() + self.f() + self.f();
        (s - 2.0) * 1.732_050_8
    }

    pub fn fork(&mut self, tag: u64) -> Rng {
        Rng::new(mix(self.next_u64(), tag))
    }

    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len() as u32) as usize]
    }
}

pub fn mix(seed: u64, tag: u64) -> u64 {
    let mut r = Rng::new(seed ^ tag.wrapping_mul(0xD6E8_FEB8_6659_FD93));
    r.next_u64()
}

pub fn tag(name: &str) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in name.bytes() {
        h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3);
    }
    h
}

#[inline]
pub fn hash_u32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    x
}

#[inline]
pub fn hash2(x: i32, y: i32, seed: u32) -> u32 {
    hash_u32((x as u32).wrapping_mul(0x8da6_b343) ^ hash_u32((y as u32).wrapping_mul(0xd816_3841) ^ seed))
}

#[inline]
pub fn hash3(x: i32, y: i32, z: i32, seed: u32) -> u32 {
    hash_u32((x as u32).wrapping_mul(0x8da6_b343) ^ hash_u32((y as u32).wrapping_mul(0xd816_3841) ^ hash_u32((z as u32).wrapping_mul(0xcb1a_b31f) ^ seed)))
}

#[inline]
pub fn unit(h: u32) -> f32 {
    (h >> 8) as f32 * (1.0 / 16_777_216.0)
}

#[inline]
pub fn seed32(seed: u64) -> u32 {
    (seed ^ (seed >> 32)) as u32
}
