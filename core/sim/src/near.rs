use engine_core_mesh::v::*;

const MANY: usize = 1200;

pub fn split<T: Send>(wide: bool, n: usize, f: &(dyn Fn(usize) -> T + Sync)) -> Vec<T> {
    if !wide {
        return (0..n).map(f).collect();
    }
    let size = n.div_ceil(24);
    let parts = engine_core_trace::par::rows(n.div_ceil(size) as u32, 8, &|k| (k as usize * size..((k as usize + 1) * size).min(n)).map(f).collect::<Vec<T>>());
    let mut out = Vec::with_capacity(n);
    parts.into_iter().for_each(|p| out.extend(p));
    out
}

#[derive(Default)]
pub struct Crew {
    pub beat: u32,
    pub cost: [f64; 2],
}

impl Crew {
    pub fn wide(&self, n: usize) -> bool {
        n >= MANY && match self.beat % 64 { 0 => true, 1 => false, _ => self.cost[1] < self.cost[0] }
    }
}

pub struct Near {
    pub from: Vec<u32>,
    pub list: Vec<u32>,
}

impl Near {
    pub fn of(&self, i: usize) -> &[u32] {
        &self.list[self.from[i] as usize..self.from[i + 1] as usize]
    }
}

pub struct Cells {
    size: f32,
    keys: Vec<(u64, u32)>,
}

pub fn pack(k: [i32; 3]) -> u64 {
    k.iter().fold(0, |a, c| a << 21 | (c + (1 << 20)) as u64 & 0x1f_ffff)
}

impl Cells {
    pub fn key(size: f32, p: V3) -> [i32; 3] {
        p.map(|c| (c / size).floor() as i32)
    }

    pub fn new(x: &[V3], size: f32) -> Cells {
        let mut keys: Vec<(u64, u32)> = Vec::new();
        for (i, p) in x.iter().enumerate() {
            let k = pack(Cells::key(size, *p));
            if keys.last().is_none_or(|l| l.0 != k) {
                keys.push((k, i as u32));
            }
        }
        Cells { size, keys }
    }

    pub fn rows(&self, p: V3, n: usize, mut f: impl FnMut(usize)) {
        let k = Cells::key(self.size, p);
        for x in -1..=1 {
            for y in -1..=1 {
                let (lo, hi) = (pack([k[0] + x, k[1] + y, k[2] - 1]), pack([k[0] + x, k[1] + y, k[2] + 1]));
                let a = self.keys.partition_point(|c| c.0 < lo);
                let b = a + self.keys[a..].partition_point(|c| c.0 <= hi);
                if a < b {
                    let to = self.keys.get(b).map_or(n, |c| c.1 as usize);
                    (self.keys[a].1 as usize..to).for_each(&mut f);
                }
            }
        }
    }
}
