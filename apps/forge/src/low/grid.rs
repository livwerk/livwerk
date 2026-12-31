use super::spin::Axis;
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, topo};
use std::collections::HashMap;
use std::f32::consts::TAU;

const TURNS: usize = 1021;
const WORDS: usize = TURNS.div_ceil(64);
const GRID: f32 = 640.0;

pub type Seg = ([V2; 2], bool, u32);

pub fn slices(m: &Mesh, x: &Axis) -> Vec<Vec<Seg>> {
    let mut out: Vec<Vec<Seg>> = vec![Vec::new(); TURNS];
    let flat: Vec<V3> = m.pos.iter().map(|p| x.flat(*p)).collect();
    let step = TAU / TURNS as f32;
    for t in 0..m.nt() {
        let q = m.tri(t).map(|i| flat[i]);
        let n = cross(sub(q[1], q[0]), sub(q[2], q[0]));
        let a = q.map(|p| p[1].atan2(p[0]));
        let turn = |x: f32| (x + TAU * 1.5).rem_euclid(TAU) - TAU * 0.5;
        let (d1, d2, d3) = (turn(a[1] - a[0]), turn(a[2] - a[1]), turn(a[0] - a[2]));
        let (from, to) = if (d1 + d2 + d3).abs() > 1.0 { (0, TURNS as i64) } else {
            let (lo, hi) = (0f32.min(d1).min(d1 + d2), 0f32.max(d1).max(d1 + d2));
            (((a[0] + lo) / step - 0.5).ceil() as i64, ((a[0] + hi) / step - 0.5).floor() as i64 + 1)
        };
        for k in from..to {
            let f = (k as f32 + 0.5) * step;
            let (c, s) = (f.cos(), f.sin());
            let side = q.map(|p| p[1] * c - p[0] * s);
            let mut hit = [[0f32; 2]; 2];
            let mut got = 0;
            for i in 0..3 {
                let j = (i + 1) % 3;
                if (side[i] > 0.0) != (side[j] > 0.0) && got < 2 {
                    let w = side[i] / (side[i] - side[j]);
                    let p = lerp(q[i], q[j], w);
                    hit[got] = [p[0] * c + p[1] * s, p[2]];
                    got += 1;
                }
            }
            if got < 2 || hit[0][0] <= 0.0 && hit[1][0] <= 0.0 {
                continue;
            }
            if let Some(i) = (0..2).find(|i| hit[*i][0] < 0.0) {
                let o = hit[1 - i];
                hit[i] = [0.0, o[1] + (hit[i][1] - o[1]) * o[0] / (o[0] - hit[i][0])];
            }
            out[k.rem_euclid(TURNS as i64) as usize].push((hit, n[0] * c + n[1] * s < 0.0, t as u32));
        }
    }
    out
}

pub struct Grid {
    pub w: usize,
    pub h: usize,
    low: f32,
    pub step: f32,
    bits: Vec<[u64; WORDS]>,
}

impl Grid {
    pub fn new(cuts: &[Vec<Seg>], least: f32, skin: f32, shut: &[bool]) -> Option<Grid> {
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        cuts.iter().flatten().flat_map(|s| s.0).for_each(|p| (0..2).for_each(|k| (lo[k], hi[k]) = (lo[k].min(p[k]), hi[k].max(p[k]))));
        if hi[0] <= 0.0 {
            return None;
        }
        let step = (hi[0].max(hi[1] - lo[1]) / GRID).max(least);
        let low = lo[1] - step * 3.0;
        let (w, h) = ((hi[0] / step) as usize + 5, ((hi[1] - low) / step) as usize + 5);
        let mut g = Grid { w, h, low, step, bits: vec![[0; WORDS]; w * h] };
        let rows: Vec<Vec<(usize, usize, usize)>> = crate::par::rows(TURNS as u32, &|k| {
            let mut row: Vec<Vec<(f32, i32, bool)>> = vec![Vec::new(); h];
            for ([a, b], into, t) in &cuts[k as usize] {
                let (p, q) = if a[1] <= b[1] { (a, b) } else { (b, a) };
                let from = ((p[1] - low) / step - 0.5).ceil().max(0.0) as usize;
                for (j, r) in row.iter_mut().enumerate().skip(from) {
                    let y = low + (j as f32 + 0.5) * step;
                    if y >= q[1] {
                        break;
                    }
                    r.push((p[0] + (q[0] - p[0]) * (y - p[1]) / (q[1] - p[1]), if *into { 1 } else { -1 }, shut[*t as usize]));
                }
            }
            let mut out = Vec::new();
            for (j, r) in row.iter_mut().enumerate().filter(|r| !r.1.is_empty()) {
                r.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut put = |a: f32, b: f32| out.push((j, (a / step - 0.5).ceil().max(0.0) as usize, ((b / step - 0.5).ceil().max(0.0) as usize).min(w)));
                let off: i32 = r.iter().filter(|x| x.2).map(|x| x.1).sum();
                let (mut deep, mut from, mut last) = ([0, (-off).max(0)], [0f32; 2], f32::MIN);
                for (x, s, shut) in r.iter() {
                    let k = *shut as usize;
                    if *s > 0 {
                        if deep[k] == 0 {
                            from[k] = *x;
                        }
                        deep[k] += 1;
                    } else if deep[k] > 0 {
                        deep[k] -= 1;
                        if deep[k] == 0 {
                            put(from[k], *x);
                        }
                    } else {
                        put(if x - last < skin * 8.0 { last } else { x - skin }, *x);
                    }
                    last = *x;
                }
                (0..2).filter(|k| deep[*k] > 0).for_each(|k| put(from[k], from[k] + skin));
            }
            out
        });
        for (k, l) in rows.iter().enumerate() {
            for (j, a, b) in l {
                (*a..*b).for_each(|i| g.bits[j * w + i][k / 64] |= 1 << (k % 64));
            }
        }
        Some(g)
    }

    pub fn share(&self, i: usize) -> f32 {
        self.bits[i].iter().map(|b| b.count_ones()).sum::<u32>() as f32 / TURNS as f32
    }

    pub fn gap(&self, i: usize) -> f32 {
        let on = |k: usize| self.bits[i][k / 64] >> (k % 64) & 1 == 1;
        let Some(first) = (0..TURNS).find(|k| on(*k)) else { return f32::MAX };
        let (mut run, mut most) = (0usize, 0usize);
        for k in 1..=TURNS {
            if on((first + k) % TURNS) {
                run = 0;
            } else {
                run += 1;
                most = most.max(run);
            }
        }
        (most as f32 - 0.5).max(0.0) * TAU / TURNS as f32 * (i % self.w) as f32 * self.step
    }

    pub fn near(&self, on: &[bool], want: bool, reach: f32) -> Vec<bool> {
        let k = (reach / self.step).ceil() as i64;
        let disk: Vec<(i64, i64)> = (-k..=k).flat_map(|y| (-k..=k).map(move |x| (x, y))).filter(|(x, y)| ((x * x + y * y) as f32).sqrt() * self.step <= reach + self.step * 0.5).collect();
        let mut out = vec![false; on.len()];
        let at = |x: i64, y: i64| if x < 0 { !want } else if y < 0 || x >= self.w as i64 || y >= self.h as i64 { false } else { on[(y * self.w as i64 + x) as usize] };
        for y in 0..self.h as i64 {
            for x in 0..self.w as i64 {
                if at(x, y) != want || [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().all(|(i, j)| at(x + i, y + j) == want) {
                    if at(x, y) == want {
                        out[(y * self.w as i64 + x) as usize] = true;
                    }
                    continue;
                }
                for (i, j) in &disk {
                    let (p, q) = (x + i, y + j);
                    if p >= 0 && q >= 0 && p < self.w as i64 && q < self.h as i64 {
                        out[(q * self.w as i64 + p) as usize] = true;
                    }
                }
            }
        }
        out
    }

    pub fn loops(&self, on: &[bool]) -> Vec<Vec<V2>> {
        let at = |x: i64, y: i64| y >= 0 && x >= 0 && x < self.w as i64 && y < self.h as i64 && on[(y * self.w as i64 + x) as usize];
        let mut next: HashMap<(i64, i64), Vec<(i64, i64)>> = HashMap::new();
        for y in 0..self.h as i64 {
            for x in (0..self.w as i64).filter(|x| at(*x, y)) {
                for (d, a, b) in [((0, -1), (0, 0), (1, 0)), ((1, 0), (1, 0), (1, 1)), ((0, 1), (1, 1), (0, 1)), ((-1, 0), (0, 1), (0, 0))] {
                    if !at(x + d.0, y + d.1) {
                        next.entry((x + a.0, y + a.1)).or_default().push((x + b.0, y + b.1));
                    }
                }
            }
        }
        let mut out = Vec::new();
        let mut starts: Vec<(i64, i64)> = next.keys().copied().collect();
        starts.sort_unstable();
        for s in starts {
            while next.get(&s).is_some_and(|l| !l.is_empty()) {
                let (mut now, mut way, mut l) = (s, (0, 0), Vec::new());
                while let Some(to) = next.get_mut(&now).filter(|l| !l.is_empty()) {
                    let left = |b: &(i64, i64)| { let d = (b.0 - now.0, b.1 - now.1); way.0 * d.1 - way.1 * d.0 };
                    let k = (0..to.len()).max_by_key(|k| left(&to[*k])).unwrap_or(0);
                    let b = to.swap_remove(k);
                    l.push([(now.0 + b.0) as f32 * 0.5 * self.step, self.low + (now.1 + b.1) as f32 * 0.5 * self.step]);
                    way = (b.0 - now.0, b.1 - now.1);
                    now = b;
                    if now == s {
                        break;
                    }
                }
                if l.len() > 7 {
                    out.push(l);
                }
            }
        }
        out
    }
}

pub fn shut(m: &Mesh) -> Vec<bool> {
    let w = topo::weld(&m.pos, super::melt::size(m) * 1e-6);
    let (of, n) = topo::components(&m.idx, &w.class, w.n);
    let mut edges: HashMap<(u32, u32), i32> = HashMap::new();
    let ends = |t: usize, k: usize| (w.class[m.idx[t * 3 + k] as usize], w.class[m.idx[t * 3 + (k + 1) % 3] as usize]);
    for (t, k) in (0..m.nt()).flat_map(|t| (0..3).map(move |k| (t, k))) {
        let (a, b) = ends(t, k);
        *edges.entry((a.min(b), a.max(b))).or_default() += if a < b { 1 } else { -1 };
    }
    let (mut all, mut open) = (vec![0usize; n], vec![0usize; n]);
    for (t, k) in (0..m.nt()).flat_map(|t| (0..3).map(move |k| (t, k))) {
        let (a, b) = ends(t, k);
        all[of[t] as usize] += 1;
        open[of[t] as usize] += (a != b && edges[&(a.min(b), a.max(b))] != 0) as usize;
    }
    of.iter().map(|c| open[*c as usize] * 200 <= all[*c as usize]).collect()
}
