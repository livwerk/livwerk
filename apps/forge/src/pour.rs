use crate::digest::{In, Out, Pack, Sink};
use crate::reel_cast::{Tri, flat};
use engine_core_base::fm;
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use engine_core_sim::skin::{Sheet, wrap};

pub trait Flowing: Send + Sync {
    fn place(&self, t: f32, open: f32, first: u32, sink: V3) -> Vec<Tri>;
    fn pace(&self, _t: f32) -> Option<Vec<[V3; 3]>> {
        None
    }
}

impl Flowing for crate::spray::Spray {
    fn place(&self, t: f32, open: f32, first: u32, sink: V3) -> Vec<Tri> {
        crate::spray::Spray::place(self, t, open, first, sink)
    }
}

pub struct Pour {
    pub fps: f32,
    pub grain: f32,
    pub cell: f32,
    pub born: Vec<f32>,
    pub frames: Vec<Vec<V3>>,
    pub slots: u32,
}

pub const AWAY: V3 = [f32::INFINITY; 3];

impl Pour {
    pub fn grains(&self, t: f32) -> (Vec<V3>, Vec<V3>) {
        let q = (t * self.fps).clamp(0.0, (self.frames.len() - 1) as f32);
        let i = (q as usize).min(self.frames.len() - 1);
        let j = (i + 1).min(self.frames.len() - 1);
        let (a, b, far) = (&self.frames[i], &self.frames[j], &self.frames[(j + 1).min(self.frames.len() - 1)]);
        let (u, mut x, mut v) = (q - i as f32, Vec::with_capacity(b.len()), Vec::with_capacity(b.len()));
        for (k, p) in b.iter().enumerate() {
            if self.born[k] > t + 1e-5 || *p == AWAY {
                continue;
            }
            match a.get(k).filter(|o| **o != AWAY) {
                Some(o) => {
                    x.push(lerp(*o, *p, u));
                    v.push(mul(sub(*p, *o), self.fps));
                }
                None => {
                    let w = far.get(k).filter(|o| **o != AWAY && j + 1 < self.frames.len()).map_or([0.0; 3], |o| mul(sub(*o, *p), self.fps));
                    x.push(madd(*p, w, (t - j as f32 / self.fps).min(0.0)));
                    v.push(w);
                }
            }
        }
        (x, v)
    }

    pub fn sheet(&self, t: f32, pace: bool) -> Sheet {
        let (x, v) = self.grains(t);
        let d = self.grain;
        let grid = engine_core_sim::grid::Grid::new(&x, d * 1.6);
        let size: Vec<f32> = x.iter().map(|p| {
            let mut n = 0f32;
            grid.near(*p, d * 1.6, |j| n += (dist(*p, x[j as usize]) < d * 1.6) as u32 as f32);
            d * (0.4 + 0.24 * ((n - 1.0) / 7.0).clamp(0.0, 1.0))
        }).collect();
        wrap(&x, pace.then_some(&v[..]), &size, d, self.cell)
    }

    pub fn measure(&mut self) {
        let n = self.frames.len();
        let picks = n.min(10) as u32;
        let most = (0..picks).map(|k| self.sheet(k as f32 * (n - 1) as f32 / (picks.max(2) - 1) as f32 / self.fps, false).tris.len()).max().unwrap_or(0);
        self.slots = (most + most * 2 / 5 + 400) as u32;
    }

    pub fn mesh(&self, mat: &str, still: Option<f32>, sink: V3) -> Mesh {
        let mut m = Mesh::new();
        let k = m.mat(mat);
        if let Some(t) = still {
            let s = self.sheet(t, false);
            s.pos.iter().zip(&s.nrm).for_each(|(p, n)| drop(m.push(*p, *n, [0.0; 2], [255; 4])));
            m.idx = s.tris.iter().flatten().copied().collect();
            m.tri_mat = vec![k; s.tris.len()];
            return m;
        }
        for _ in 0..self.slots {
            let b = m.pos.len() as u32;
            (0..3).for_each(|_| drop(m.push(sink, Y, [0.0; 2], [255; 4])));
            m.idx.extend([b, b + 1, b + 2]);
            m.tri_mat.push(k);
        }
        m
    }

    pub fn freeze(&self, o: &mut Out) {
        [self.fps, self.grain, self.cell].iter().for_each(|x| x.put(o));
        self.born.put(o);
        self.frames.put(o);
        o.word(self.slots);
    }

    pub fn thaw(r: &mut In) -> Option<Pour> {
        Some(Pour { fps: f32::get(r)?, grain: f32::get(r)?, cell: f32::get(r)?, born: Pack::get(r)?, frames: Pack::get(r)?, slots: r.word()? })
    }
}

impl Flowing for Pour {
    fn place(&self, t: f32, _open: f32, first: u32, sink: V3) -> Vec<Tri> {
        let s = self.sheet(t, false);
        (0..self.slots).map(|k| match s.tris.get(k as usize) {
            Some(v) => flat(first + k, v.map(|i| s.pos[i as usize]), v.map(|i| s.nrm[i as usize])),
            None => flat(first + k, [sink; 3], [Y; 3]),
        }).collect()
    }

    fn pace(&self, t: f32) -> Option<Vec<[V3; 3]>> {
        let s = self.sheet(t, true);
        Some((0..self.slots).map(|k| s.tris.get(k as usize).map_or([[0.0; 3]; 3], |v| v.map(|i| s.vel[i as usize]))).collect())
    }
}

#[derive(Clone)]
pub struct Wet {
    pub marks: Vec<[f32; 3]>,
    pub soak: f32,
    pub dry: f32,
    pub hand: Option<(f32, f32, f32)>,
}

impl Wet {
    pub fn at(&self, t: f32) -> Vec<f32> {
        let rise = |from: f32, over: f32| { let u = ((t - from) / over.max(1e-3)).clamp(0.0, 1.0); u * u * (3.0 - 2.0 * u) };
        let fall = |last: f32| if self.dry > 0.0 { fm::expf(-((t - last) / self.dry).max(0.0) * 2.3) } else { 1.0 };
        let hand = self.hand.map_or(0.0, |(amount, from, to)| amount * rise(from, self.soak.max(0.05)) * fall(to));
        self.marks.iter().map(|[first, last, much]| if *first > t { hand } else { hand.max(rise(*first, self.soak) * much.min(1.0) * fall(last.min(t))) }).collect()
    }

    pub fn freeze(&self, o: &mut Out) {
        self.marks.put(o);
        [self.soak, self.dry].iter().for_each(|x| x.put(o));
        self.hand.map(|h| [h.0, h.1, h.2]).put(o);
    }

    pub fn thaw(r: &mut In) -> Option<Wet> {
        Some(Wet { marks: Pack::get(r)?, soak: f32::get(r)?, dry: f32::get(r)?, hand: Option::<[f32; 3]>::get(r)?.map(|h| (h[0], h[1], h[2])) })
    }
}
