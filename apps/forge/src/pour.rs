use crate::digest::{In, Out, Pack, Sink};
use crate::reel_cast::{Tri, flat};
use engine_core_base::fm;
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use engine_core_sim::jet::Jet;
use engine_core_sim::skin::{Sheet, wrap};
use engine_core_trace::reel::Fluid;
use std::collections::BTreeMap;

pub trait Flowing: Send + Sync {
    fn place(&self, t: f32, open: f32, first: u32, sink: V3) -> Vec<Tri>;
    fn fluid(&self, _t: f32) -> Option<Fluid> {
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
    pub hit: Vec<f32>,
    pub layers: Vec<u32>,
    pub jets: Vec<Jet>,
    pub frames: Vec<Vec<V3>>,
    pub slots: u32,
}

pub const AWAY: V3 = [f32::INFINITY; 3];

impl Pour {
    pub fn grains(&self, t: f32) -> (Vec<V3>, Vec<V3>, Vec<u32>) {
        let q = (t * self.fps).clamp(0.0, (self.frames.len() - 1) as f32);
        let i = (q as usize).min(self.frames.len() - 1);
        let j = (i + 1).min(self.frames.len() - 1);
        let (a, b, far) = (&self.frames[i], &self.frames[j], &self.frames[(j + 1).min(self.frames.len() - 1)]);
        let (u, mut x, mut v, mut who) = (q - i as f32, Vec::with_capacity(b.len()), Vec::with_capacity(b.len()), Vec::with_capacity(b.len()));
        for (k, p) in b.iter().enumerate() {
            if self.born[k] > t + 1e-5 || *p == AWAY {
                continue;
            }
            who.push(k as u32);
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
        (x, v, who)
    }

    fn aloft(&self, t: f32, who: &[u32]) -> (Vec<Option<f32>>, Vec<bool>) {
        let mut rows: BTreeMap<u32, (f32, bool)> = BTreeMap::new();
        for i in who.iter().map(|i| *i as usize).filter(|i| self.layers[*i] != u32::MAX) {
            let e = rows.entry(self.layers[i]).or_insert((self.born[i], true));
            *e = (e.0.min(self.born[i]), e.1 && self.hit[i] > t);
        }
        let (mut from, mut shut) = (vec![None; self.jets.len()], vec![false; self.jets.len()]);
        let mut up = std::collections::BTreeSet::new();
        for (id, (born, whole)) in rows.iter().rev() {
            let k = (id >> 20) as usize;
            shut[k] |= !whole;
            if !shut[k] {
                from[k] = Some(*born);
                up.insert(*id);
            }
        }
        let gone = who.iter().map(|i| up.contains(&self.layers[*i as usize])).collect();
        (from, gone)
    }

    fn drops(&self, t: f32) -> (Vec<V3>, Vec<V3>, Vec<f32>, Vec<Option<f32>>) {
        let (mut x, mut v, who) = self.grains(t);
        let d = self.grain;
        let (from, gone) = self.aloft(t, &who);
        let mut k = 0;
        x.retain(|_| { k += 1; !gone[k - 1] });
        k = 0;
        v.retain(|_| { k += 1; !gone[k - 1] });
        let grid = engine_core_sim::grid::Grid::new(&x, d * 1.6);
        let keep: Vec<u32> = who.iter().zip(&gone).filter(|x| !x.1).map(|x| *x.0).collect();
        let size: Vec<f32> = x.iter().zip(&keep).map(|(p, id)| {
            let mut n = 0f32;
            grid.near(*p, d * 1.6, |j| n += (dist(*p, x[j as usize]) < d * 1.6) as u32 as f32);
            let (near, age) = (((n - 1.0) / 7.0).clamp(0.0, 1.0), t - self.born[*id as usize]);
            let odd = engine_core_mesh::noise::hash3(*id as i32, 5, 7, 3) as f32 / u32::MAX as f32;
            let fresh = if self.layers[*id as usize] == u32::MAX { (1.0 - age * 6.0).clamp(0.0, 1.0) * 0.42 } else { 0.0 };
            d * ((0.24 + 0.34 * odd * odd + fresh) * (1.0 - near) + 0.64 * near)
        }).collect();
        (x, v, size, from)
    }

    fn tubes(&self, t: f32, from: &[Option<f32>], s: &mut Sheet) {
        self.jets.iter().zip(from).filter_map(|(j, f)| Some((j, (*f)?))).for_each(|(jet, from)| jet.tube(t, from, s));
    }

    pub fn sheet(&self, t: f32) -> Sheet {
        let (x, _, size, from) = self.drops(t);
        let mut s = wrap(&x, &size, self.grain, self.cell);
        s.vel.resize(s.pos.len(), [0.0; 3]);
        self.tubes(t, &from, &mut s);
        s
    }

    pub fn measure(&mut self) {
        let n = self.frames.len();
        let picks = n.min(10) as u32;
        let most = (0..picks).map(|k| self.sheet(k as f32 * (n - 1) as f32 / (picks.max(2) - 1) as f32 / self.fps).tris.len()).max().unwrap_or(0);
        self.slots = (most + most * 2 / 5 + 400) as u32;
    }

    pub fn mesh(&self, mat: &str, still: Option<f32>, sink: V3) -> Mesh {
        let mut m = Mesh::new();
        let k = m.mat(mat);
        if let Some(t) = still {
            let s = self.sheet(t);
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
        self.hit.put(o);
        self.layers.put(o);
        o.word(self.jets.len() as u32);
        for j in &self.jets {
            j.path.iter().map(|p| [p[0][0], p[0][1], p[0][2], p[1][0], p[1][1], p[1][2]].to_vec()).collect::<Vec<_>>().put(o);
            [j.fps, j.from, j.to, j.radius, j.speed, j.rough, j.grow, j.seed].iter().for_each(|x| x.put(o));
        }
        self.frames.put(o);
        o.word(self.slots);
    }

    pub fn thaw(r: &mut In) -> Option<Pour> {
        let (fps, grain, cell) = (f32::get(r)?, f32::get(r)?, f32::get(r)?);
        let (born, hit, layers) = (Pack::get(r)?, Pack::get(r)?, Pack::get(r)?);
        let n = r.word()?;
        let jets = (0..n).map(|_| {
            let path = Vec::<Vec<f32>>::get(r)?.iter().map(|p| Some([[*p.first()?, *p.get(1)?, *p.get(2)?], [*p.get(3)?, *p.get(4)?, *p.get(5)?]])).collect::<Option<Vec<_>>>()?;
            let mut f = || f32::get(r);
            Some(Jet { path, fps: f()?, from: f()?, to: f()?, radius: f()?, speed: f()?, rough: f()?, grow: f()?, seed: f()? })
        }).collect::<Option<Vec<_>>>()?;
        Some(Pour { fps, grain, cell, born, hit, layers, jets, frames: Pack::get(r)?, slots: r.word()? })
    }
}

impl Flowing for Pour {
    fn place(&self, t: f32, _open: f32, first: u32, sink: V3) -> Vec<Tri> {
        let s = self.sheet(t);
        (0..self.slots).map(|k| match s.tris.get(k as usize) {
            Some(v) => flat(first + k, v.map(|i| s.pos[i as usize]), v.map(|i| s.nrm[i as usize])),
            None => flat(first + k, [sink; 3], [Y; 3]),
        }).collect()
    }

    fn fluid(&self, t: f32) -> Option<Fluid> {
        let (x, v, size, from) = self.drops(t);
        let mut s = Sheet { pos: Vec::new(), nrm: Vec::new(), vel: Vec::new(), tris: Vec::new() };
        self.tubes(t, &from, &mut s);
        let tube = s.tris.iter().map(|v| [&s.pos, &s.nrm, &s.vel].map(|l| v.map(|i| l[i as usize]))).collect();
        Some(Fluid { x, v, size, d: self.grain, cell: self.cell, tube })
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
