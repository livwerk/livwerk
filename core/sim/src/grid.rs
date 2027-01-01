use engine_core_mesh::v::*;

pub struct Grid {
    cell: f32,
    mask: usize,
    from: Vec<u32>,
    items: Vec<u32>,
}

impl Grid {
    pub fn new(x: &[V3], cell: f32) -> Grid {
        let mask = (x.len() * 2).next_power_of_two().max(16) - 1;
        let mut g = Grid { cell, mask, from: vec![0; mask + 2], items: vec![0; x.len()] };
        let at: Vec<usize> = x.iter().map(|p| g.slot(g.key(*p))).collect();
        at.iter().for_each(|k| g.from[*k + 1] += 1);
        (0..=mask).for_each(|k| g.from[k + 1] += g.from[k]);
        let mut next = g.from.clone();
        for (i, k) in at.iter().enumerate() {
            g.items[next[*k] as usize] = i as u32;
            next[*k] += 1;
        }
        g
    }

    fn key(&self, p: V3) -> [i32; 3] {
        p.map(|c| (c / self.cell).floor() as i32)
    }

    fn slot(&self, k: [i32; 3]) -> usize {
        ((k[0].wrapping_mul(92_837_111) ^ k[1].wrapping_mul(689_287_499) ^ k[2].wrapping_mul(283_923_481)) as u32 as usize) & self.mask
    }

    pub fn near(&self, p: V3, reach: f32, mut f: impl FnMut(u32)) {
        let (lo, hi) = (self.key(p.map(|c| c - reach)), self.key(p.map(|c| c + reach)));
        let mut seen: [usize; 27] = [usize::MAX; 27];
        let mut n = 0;
        for z in lo[2]..=hi[2] {
            for y in lo[1]..=hi[1] {
                for x in lo[0]..=hi[0] {
                    let s = self.slot([x, y, z]);
                    if seen[..n].contains(&s) {
                        continue;
                    }
                    if n < 27 {
                        seen[n] = s;
                        n += 1;
                    }
                    self.items[self.from[s] as usize..self.from[s + 1] as usize].iter().for_each(|i| f(*i));
                }
            }
        }
    }
}
