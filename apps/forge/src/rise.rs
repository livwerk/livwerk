use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, noise, normals, topo};
use std::collections::HashMap;

pub struct Wave {
    pub amount: f32,
    pub freq: f32,
    pub octaves: u32,
    pub cells: bool,
    pub seed: u32,
}

const STEEP: f32 = 0.55;

impl Wave {
    fn fine(&self) -> f32 {
        1.0 / (self.freq.abs().max(1e-6) * if self.cells { 2.0 } else { (1u32 << (self.octaves.clamp(1, 12) - 1)) as f32 })
    }

    fn at(&self, p: V3, least: f32) -> f32 {
        let q = mul(p, self.freq);
        if self.cells {
            return self.amount * (noise::cells(q, self.seed).0 - 0.5);
        }
        let (mut sum, mut amp, mut norm, mut k) = (0.0, 1.0, 0.0, 1.0);
        for o in 0..self.octaves.clamp(1, 12) {
            let wide = 1.0 / (self.freq.abs().max(1e-6) * k);
            let seen = ((wide / least - 2.0) * 0.5).clamp(0.0, 1.0);
            let slope = self.amount.abs() * amp / wide;
            let held = if o == 0 { 1.0 } else { (STEEP / slope.max(1e-9)).min(1.0) };
            sum += amp * seen * held * noise::perlin(mul(q, k), self.seed.wrapping_add(o.wrapping_mul(0x632B_E5AB)));
            norm += amp;
            (amp, k) = (amp * 0.5, k * 2.0);
        }
        self.amount * sum / norm
    }
}

fn round_in(m: &mut Mesh, n: &[V3], mids: &HashMap<(u32, u32), u32>) {
    for ((a, b), c) in mids {
        let (a, b, c) = (*a as usize, *b as usize, *c as usize);
        if dot(n[a], n[b]) < 0.7 {
            continue;
        }
        let p = m.pos[c];
        let drop = |k: usize| madd(p, n[k], -dot(sub(p, m.pos[k]), n[k]));
        m.pos[c] = lerp(p, mul(add(drop(a), drop(b)), 0.5), 0.75);
    }
}

fn near(m: &Mesh, w: &topo::Weld) -> Vec<Vec<u32>> {
    let mut l = vec![Vec::new(); w.n];
    for t in 0..m.nt() {
        let v = m.tri(t).map(|v| w.class[v]);
        for k in 0..3 {
            l[v[k] as usize].push(v[(k + 1) % 3]);
            l[v[(k + 1) % 3] as usize].push(v[k]);
        }
    }
    l.iter_mut().for_each(|x| { x.sort_unstable(); x.dedup(); });
    l
}

fn blunt(h: &mut [f32], p: &[V3], by: &[Vec<u32>]) {
    for _ in 0..4 {
        let next: Vec<f32> = h.iter().enumerate().map(|(i, x)| {
            let l = &by[i];
            if l.is_empty() {
                return *x;
            }
            let k = 1.0 / l.len() as f32;
            let (mid, wide) = l.iter().fold((0.0, 0.0), |s, j| (s.0 + h[*j as usize] * k, s.1 + dist(p[i], p[*j as usize]) * k));
            mid + (x - mid).clamp(-0.22 * wide, 0.22 * wide)
        }).collect();
        h.copy_from_slice(&next);
    }
}

pub fn raise(m: &mut Mesh, wave: &Wave, crease: f32) {
    let limit = (m.nt() * 24).clamp(60_000, 600_000);
    let want = wave.fine() / 4.0;
    for round in 0..9 {
        let w = topo::weld(&m.pos, 0.0);
        let n = normals::smooth_by_class(m, &w);
        let own: Vec<V3> = (0..m.nv()).map(|v| n[w.class[v] as usize]).collect();
        let up: Vec<V3> = if round < 6 { Vec::new() } else { crate::par::rows(m.nv() as u32, &|i| madd(m.pos[i as usize], own[i as usize], wave.at(m.pos[i as usize], want * 2.0))) };
        let long = |m: &Mesh, a: u32, b: u32| {
            let (a, b) = (a as usize, b as usize);
            if round < 6 { dist(m.pos[a], m.pos[b]) > want * 1.4 } else { up.len() > a.max(b) && dist(up[a], up[b]) > want * 2.2 }
        };
        match crate::cmd_shade::split(m, limit, &long) {
            Some(mids) => round_in(m, &own, &mids),
            None if round < 6 => continue,
            None => break,
        }
    }
    let w = topo::weld(&m.pos, 0.0);
    let n = normals::smooth_by_class(m, &w);
    let base: Vec<V3> = (0..w.n).map(|c| m.pos[w.rep[c] as usize]).collect();
    let by = near(m, &w);
    let (sum, count) = by.iter().enumerate().flat_map(|(i, l)| l.iter().map(move |j| (i, *j as usize))).fold((0.0f64, 0usize), |s, (i, j)| (s.0 + dist(base[i], base[j]) as f64, s.1 + 1));
    let step = if count == 0 { want } else { (sum / count as f64) as f32 };
    let mut h = crate::par::rows(w.n as u32, &|c| wave.at(base[c as usize], step));
    blunt(&mut h, &base, &by);
    for v in 0..m.nv() {
        let c = w.class[v] as usize;
        m.pos[v] = madd(base[c], n[c], h[c]);
    }
    normals::auto(m, crease);
}
