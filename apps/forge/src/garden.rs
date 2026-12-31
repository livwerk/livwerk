use crate::crowd_ban::Ban;
use crate::ray::Bvh;
use crate::tnoise::sm;
use engine_core_base::fm;
use engine_core_mesh::noise::{Rng, fbm};
use engine_core_mesh::v::*;
use std::collections::HashMap;

pub struct Plant {
    pub name: String,
    pub wide: f32,
    pub tall: f32,
    pub sun: V2,
    pub wet: V2,
    pub back: V2,
    pub salt: f32,
    pub slope: f32,
    pub herd: f32,
    pub share: f32,
    pub apart: f32,
}

pub struct Ground {
    pub lo: V2,
    pub cell: f32,
    pub n: [usize; 2],
    pub open: Vec<bool>,
    pub high: Vec<f32>,
    pub steep: Vec<f32>,
    pub sun: Vec<f32>,
    pub wet: Vec<f32>,
    pub salt: Vec<f32>,
    pub back: Vec<f32>,
}

pub struct Put {
    pub kind: usize,
    pub at: V3,
    pub spin: f32,
    pub scale: f32,
}

fn gate(x: f32, k: V2, soft: f32) -> f32 {
    sm(k[0] - soft, k[0], x) * sm(k[1] + soft, k[1], x)
}

pub fn suns(lat: f32, north: V3) -> Vec<(V3, f32)> {
    let east = cross(north, Y);
    let (s, c) = (fm::sinf(lat.to_radians()), fm::cosf(lat.to_radians()));
    let mut out = Vec::new();
    for tilt in [-15.0f32, 8.0, 21.0] {
        let (ds, dc) = (fm::sinf(tilt.to_radians()), fm::cosf(tilt.to_radians()));
        for h in 0..9 {
            let a = (h as f32 - 4.0) * 15.0f32.to_radians();
            let up = s * ds + c * dc * fm::cosf(a);
            if up < 0.12 {
                continue;
            }
            let d = add(add(mul(Y, up), mul(north, c * ds - s * dc * fm::cosf(a))), mul(east, -dc * fm::sinf(a)));
            out.push((norm(d), up));
        }
    }
    out
}

impl Ground {
    fn mid(&self, i: usize) -> V2 {
        [self.lo[0] + ((i % self.n[0]) as f32 + 0.5) * self.cell, self.lo[1] + ((i / self.n[0]) as f32 + 0.5) * self.cell]
    }

    fn at(&self, p: V2) -> Option<usize> {
        let c = [0, 1].map(|k| ((p[k] - self.lo[k]) / self.cell).floor());
        (c[0] >= 0.0 && c[1] >= 0.0 && (c[0] as usize) < self.n[0] && (c[1] as usize) < self.n[1]).then(|| c[1] as usize * self.n[0] + c[0] as usize)
    }

    pub fn light(&mut self, block: &Bvh, days: &[(V3, f32)]) {
        let all: f32 = days.iter().map(|d| d.1).sum::<f32>().max(1e-6);
        let one = |i: usize| {
            if !self.open[i] {
                return (1.0, false);
            }
            let m = self.mid(i);
            let p = [m[0], self.high[i] + 0.15, m[1]];
            (days.iter().filter(|d| block.hit(p, d.0, 0.0, 80.0).is_none()).map(|d| d.1).sum::<f32>() / all, block.hit(p, Y, 0.0, 30.0).is_some())
        };
        let got: Vec<(f32, bool)> = crate::par::rows(self.n[1] as u32, &|y| (0..self.n[0]).map(|x| one(y as usize * self.n[0] + x)).collect::<Vec<_>>()).into_iter().flatten().collect();
        let near = ((0.45 / self.cell) as i64).max(1);
        for i in 0..got.len() {
            self.sun[i] = got[i].0;
            let (x, y) = ((i % self.n[0]) as i64, (i / self.n[0]) as i64);
            let drip = !got[i].1 && [(near, 0), (-near, 0), (0, near), (0, -near)].iter().any(|d| { let (a, b) = (x + d.0, y + d.1); a >= 0 && b >= 0 && a < self.n[0] as i64 && b < self.n[1] as i64 && got[b as usize * self.n[0] + a as usize].1 });
            self.wet[i] = (self.wet[i] + 0.25 * (1.0 - got[i].0) + if drip { 0.25 } else { 0.0 } - if got[i].1 { 0.35 } else { 0.0 }).clamp(0.0, 1.0);
        }
    }

    fn suit(&self, k: &Plant, i: usize) -> f32 {
        if !self.open[i] || self.steep[i] > k.slope {
            return 0.0;
        }
        gate(self.sun[i], k.sun, 0.18) * gate(self.wet[i], k.wet, 0.18) * gate(self.back[i], k.back, (k.wide * 0.45).max(0.12)) * sm(k.salt + 0.25, k.salt, self.salt[i])
    }
}

struct Bed<'a> {
    g: &'a Ground,
    ban: &'a Ban,
    kinds: &'a [Plant],
    puts: Vec<Put>,
    slot: HashMap<[i32; 2], Vec<u32>>,
    big: f32,
}

impl Bed<'_> {
    fn free(&self, k: usize, p: V2, size: f32) -> bool {
        let me = &self.kinds[k];
        let r = me.wide * 0.5 * size;
        if self.ban.room(p) < r * 0.75 {
            return false;
        }
        let g = p.map(|x| (x / self.big).floor() as i32);
        (-1..=1).all(|y| (-1..=1).all(|x| self.slot.get(&[g[0] + x, g[1] + y]).into_iter().flatten().all(|j| {
            let q = &self.puts[*j as usize];
            let o = &self.kinds[q.kind];
            let far = r + o.wide * 0.5 * q.scale;
            let (lo, hi) = (me.tall.min(o.tall), me.tall.max(o.tall));
            let need = if lo < 0.15 && hi >= 0.15 { 0.42 } else if hi > lo * 2.2 && hi > 0.5 { 0.6 } else if q.kind == k { me.apart } else { 0.9 };
            let d = [p[0] - q.at[0], p[1] - q.at[2]];
            d[0] * d[0] + d[1] * d[1] >= (far * need) * (far * need)
        })))
    }

    fn put(&mut self, k: usize, p: V2, scale: f32, spin: f32) {
        let i = self.g.at(p).unwrap_or(0);
        self.slot.entry(p.map(|x| (x / self.big).floor() as i32)).or_default().push(self.puts.len() as u32);
        self.puts.push(Put { kind: k, at: [p[0], self.g.high[i], p[1]], spin, scale });
    }
}

pub fn plant(g: &Ground, ban: &Ban, kinds: &[Plant], seed: u32, full: f32) -> Vec<Put> {
    let mut r = Rng::new(seed as u64 ^ 0x6a2d);
    let cells: Vec<usize> = (0..g.open.len()).filter(|i| g.open[*i]).collect();
    let area = cells.len() as f32 * g.cell * g.cell;
    let sum: f32 = kinds.iter().map(|k| k.share).sum::<f32>().max(1e-6);
    let mut b = Bed { g, ban, kinds, puts: Vec::new(), slot: HashMap::new(), big: kinds.iter().map(|k| k.wide * 1.3).fold(0.1, f32::max) };
    let mut order: Vec<usize> = (0..kinds.len()).collect();
    order.sort_by(|x, y| kinds[*y].tall.total_cmp(&kinds[*x].tall));
    let foot = |k: &Plant| k.wide * k.wide * 0.87 * k.apart * k.apart;
    let mut have = vec![0f32; kinds.len()];
    let mut herds: Vec<(usize, V2, f32)> = Vec::new();
    let tier = |k: usize| (kinds[k].tall <= 1.0) as usize;
    let want = |k: usize| kinds[k].share / sum * area * full;
    for t in 0..2 {
        let own: Vec<usize> = order.iter().copied().filter(|k| tier(*k) == t).collect();
        let mut dull = 0;
        while dull < 40 && !cells.is_empty() {
            let Some(k) = own.iter().copied().filter(|k| have[*k] < want(*k)).max_by(|x, y| (1.0 - have[*x] / want(*x)).total_cmp(&(1.0 - have[*y] / want(*y)))) else { break };
            let me = &kinds[k];
            let many = (me.herd * fm::expf(0.45 * (r.f32() + r.f32() - 1.0))).round().max(1.0);
            let reach = fm::sqrtf(many * foot(me) / 3.1416).max(me.wide * 0.5);
            let mut best = (0f32, [0f32; 2]);
            for _ in 0..64 {
                let i = cells[(r.f32() * cells.len() as f32) as usize % cells.len()];
                let m = g.mid(i);
                let p = [m[0] + (r.f32() - 0.5) * g.cell, m[1] + (r.f32() - 0.5) * g.cell];
                let s = g.suit(me, i);
                if s <= best.0 || !b.free(k, p, 1.0) {
                    continue;
                }
                let far = herds.iter().filter(|h| h.0 == k).map(|h| fm::sqrtf((h.1[0] - p[0]).powi(2) + (h.1[1] - p[1]).powi(2)) / (reach + h.2)).fold(3.0f32, f32::min);
                let s = s * (far / 2.2).min(1.0) * (0.75 + 0.5 * r.f32());
                if s > best.0 {
                    best = (s, p);
                }
            }
            if best.0 < 0.12 {
                have[k] += want(k) * 0.12;
                dull += 1;
                continue;
            }
            let c = best.1;
            let slope = { let q = |x: f32, y: f32| g.at([c[0] + x, c[1] + y]).map_or(0.0, |i| g.back[i]); norm_or([q(0.3, 0.0) - q(-0.3, 0.0), 0.0, q(0.0, 0.3) - q(0.0, -0.3)], X) };
            let (along, stretch) = ([-slope[2], slope[0]], 1.35 + 0.6 * r.f32());
            let first = b.puts.len();
            let size = |r: &mut Rng, s: f32| (0.86 + 0.28 * r.f32()) * (0.82 + 0.18 * s);
            let s0 = size(&mut r, best.0.min(1.0));
            b.put(k, c, s0, r.f32() * 360.0);
            let mut miss = 0;
            while ((b.puts.len() - first) as f32) < many && miss < 60 {
                let from = &b.puts[first + (r.f32() * (b.puts.len() - first) as f32) as usize % (b.puts.len() - first)];
                let (a, d) = (r.f32() * std::f32::consts::TAU, me.wide * me.apart * from.scale * (1.0 + 0.28 * r.f32()));
                let p = [from.at[0] + d * fm::cosf(a), from.at[2] + d * fm::sinf(a)];
                let v = [p[0] - c[0], p[1] - c[1]];
                let (u, w) = ((v[0] * along[0] + v[1] * along[1]) / stretch, (v[0] * along[1] - v[1] * along[0]) * stretch);
                let wild = 1.0 + 0.5 * (fbm([p[0] / reach.max(0.2), p[1] / reach.max(0.2), k as f32 * 7.3], 3, 2.0, 0.5, seed));
                let s = g.at(p).map_or(0.0, |i| g.suit(me, i));
                let z = size(&mut r, s);
                if u * u + w * w > (reach * 1.25 * wild).powi(2) || s < 0.25 * best.0 || !b.free(k, p, z) {
                    miss += 1;
                    continue;
                }
                miss = 0;
                b.put(k, p, z, r.f32() * 360.0);
            }
            have[k] += (b.puts.len() - first) as f32 * foot(me);
            herds.push((k, c, reach));
            dull = 0;
        }
    }
    let small: Vec<usize> = (0..kinds.len()).filter(|k| kinds[*k].tall <= 0.5 && kinds[*k].herd > 1.0).collect();
    if !small.is_empty() {
        let mut list = cells.clone();
        for i in (1..list.len()).rev() {
            list.swap(i, (r.f32() * (i + 1) as f32) as usize % (i + 1));
        }
        for i in list {
            let m = g.mid(i);
            if fbm([m[0] * 0.9, m[1] * 0.9, 3.0], 3, 2.0, 0.5, seed + 5) + 0.5 > full {
                continue;
            }
            let liking = |k: usize| g.suit(&kinds[k], i) * (0.6 + 0.9 * fbm([m[0] / 1.1, m[1] / 1.1, k as f32 * 11.0], 2, 2.0, 0.5, seed + 9)).max(0.05) * (0.5 + kinds[k].share / sum);
            let Some(k) = small.iter().copied().filter(|k| have[*k] < want(*k) * 1.6).max_by(|x, y| liking(*x).total_cmp(&liking(*y))).filter(|k| g.suit(&kinds[*k], i) > 0.3) else { continue };
            let z = 0.78 + 0.2 * r.f32();
            if b.free(k, m, z) {
                b.put(k, m, z, r.f32() * 360.0);
                have[k] += foot(&kinds[k]);
            }
        }
    }
    b.puts
}
