use engine_core_mesh::v::*;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

#[derive(Default)]
struct Quick(u64);

impl Hasher for Quick {
    fn finish(&self) -> u64 {
        self.0 ^ (self.0 >> 29)
    }

    fn write(&mut self, b: &[u8]) {
        b.chunks(8).for_each(|c| self.0 = (self.0 ^ c.iter().fold(0, |s, x| s << 8 | *x as u64)).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(23));
    }
}

pub struct Grid {
    reach: f32,
    cell: f32,
    map: HashMap<[i32; 3], Vec<u32>, BuildHasherDefault<Quick>>,
}

impl Grid {
    pub fn new(reach: f32) -> Grid {
        let reach = reach.max(1e-5);
        Grid { reach, cell: reach * 2.0, map: HashMap::default() }
    }

    pub fn line(&mut self, a: V3, b: V3, id: u32) {
        let n = (dist(a, b) / self.cell * 2.0).ceil().clamp(1.0, 100_000.0) as usize;
        let mut last = None;
        for i in 0..=n {
            let k = lerp(a, b, i as f32 / n as f32).map(|x| (x / self.cell).floor() as i32);
            if last != Some(k) {
                self.map.entry(k).or_default().push(id);
                last = Some(k);
            }
        }
    }

    pub fn near(&self, p: V3) -> impl Iterator<Item = u32> + '_ {
        let end = |d: f32| p.map(|x| ((x + d) / self.cell).floor() as i32);
        let (lo, hi) = (end(-self.reach), end(self.reach));
        (lo[0]..=hi[0]).flat_map(move |x| (lo[1]..=hi[1]).flat_map(move |y| (lo[2]..=hi[2]).map(move |z| [x, y, z]))).filter_map(|k| self.map.get(&k)).flatten().copied()
    }
}
