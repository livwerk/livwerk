use super::spec::{Spec, Way};
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;

pub struct Ground<'a> {
    s: &'a Spec,
}

impl<'a> Ground<'a> {
    pub fn new(s: &'a Spec) -> Ground<'a> {
        Ground { s }
    }

    fn h(&self, i: isize, j: isize) -> f32 {
        self.s.h[((j + 1) * (self.s.n as isize + 3) + i + 1) as usize]
    }

    fn normal(&self, i: usize, j: usize) -> V3 {
        let (i, j) = (i as isize, j as isize);
        norm_or([self.h(i - 1, j) - self.h(i + 1, j), 2.0 * self.s.step, self.h(i, j - 1) - self.h(i, j + 1)], Y)
    }

    fn cell(&self, x: f32, z: f32) -> (usize, usize, f32, f32) {
        let half = self.s.wide() * 0.5;
        let (u, v) = (((x + half) / self.s.step).clamp(0.0, self.s.n as f32), ((z + half) / self.s.step).clamp(0.0, self.s.n as f32));
        let (i, j) = ((u as usize).min(self.s.n - 1), (v as usize).min(self.s.n - 1));
        (i, j, u - i as f32, v - j as f32)
    }

    fn weights(&self, x: f32, z: f32) -> [(usize, usize, f32); 3] {
        let (i, j, u, v) = self.cell(x, z);
        if u + v <= 1.0 { [(i, j, 1.0 - u - v), (i + 1, j, u), (i, j + 1, v)] } else { [(i + 1, j + 1, u + v - 1.0), (i, j + 1, 1.0 - u), (i + 1, j, 1.0 - v)] }
    }

    pub fn at(&self, x: f32, z: f32) -> (f32, V3) {
        let w = self.weights(x, z);
        let y = w.iter().map(|(i, j, k)| self.h(*i as isize, *j as isize) * k).sum();
        (y, norm_or(w.iter().fold([0.0; 3], |s, (i, j, k)| madd(s, self.normal(*i, *j), *k)), Y))
    }

    pub fn range(&self) -> (f32, f32) {
        let n = self.s.n as isize;
        (0..=n).flat_map(|j| (0..=n).map(move |i| (i, j))).map(|(i, j)| self.h(i, j)).fold((f32::MAX, f32::MIN), |(a, b), y| (a.min(y), b.max(y)))
    }

    fn edge(&self, side: usize, k: usize) -> (usize, usize) {
        let n = self.s.n;
        match side { 0 => (k, 0), 1 => (n, k), 2 => (n - k, n), _ => (0, n - k) }
    }

    fn drop(&self, side: usize, k: usize) -> f32 {
        let n = self.s.n;
        let h = |k: usize| { let (i, j) = self.edge(side, k); self.h(i as isize, j as isize) };
        let mut deep = self.s.step * 0.5;
        if k > 0 && k < n {
            deep = deep.max((h(k - 1) - 2.0 * h(k) + h(k + 1)).abs());
        }
        let mut m = 2;
        while m <= n {
            let a = k / m * m;
            let b = (a + m).min(n);
            if b > a {
                let t = (k - a) as f32 / (b - a) as f32;
                deep = deep.max(h(k) - (h(a) + (h(b) - h(a)) * t) + self.s.step * 0.5);
            }
            m *= 2;
        }
        deep
    }

    pub fn mesh(&self, mat: &str, tile: f32, tint: V3) -> Mesh {
        let (s, n) = (self.s, self.s.n);
        let mut m = Mesh::new();
        let mi = m.mat(mat);
        let half = s.wide() * 0.5;
        let shift = [s.origin[0] - half, s.origin[1] - half].map(|x| (x / tile).rem_euclid(1.0));
        let col = |k: usize| { let c = s.c[k]; let f = |d: u32, t: f32| ((c >> d & 255) as f32 * t + 0.5).min(255.0) as u8; [f(16, tint[0]), f(8, tint[1]), f(0, tint[2]), 255] };
        for j in 0..=n {
            for i in 0..=n {
                let (x, z) = (i as f32 * s.step, j as f32 * s.step);
                let k = m.push([x - half, self.h(i as isize, j as isize), z - half], self.normal(i, j), [shift[0] + x / tile, shift[1] + z / tile], col(j * (n + 1) + i));
                let w = n as u32 + 1;
                if i > 0 && j > 0 {
                    m.push_tri(k - w - 1, k - 1, k - w, mi);
                    m.push_tri(k - w, k - 1, k, mi);
                }
            }
        }
        for side in 0..4 {
            let mut last = None;
            for k in 0..=n {
                let (i, j) = self.edge(side, k);
                let top = (j * (n + 1) + i) as u32;
                let (p, c) = (m.pos[top as usize], m.col[top as usize]);
                let low = m.push([p[0], p[1] - self.drop(side, k), p[2]], m.nrm[top as usize], m.uv[top as usize], c);
                if let Some((t0, l0)) = last {
                    m.push_tri(t0, top, l0, mi);
                    m.push_tri(top, low, l0, mi);
                }
                last = Some((top, low));
            }
        }
        m
    }

    pub fn rough(&self) -> f32 {
        let n = self.s.n as isize;
        let mut l: Vec<f32> = Vec::with_capacity((n * n) as usize);
        for j in 0..=n {
            for i in 0..=n {
                let c = self.h(i, j);
                let a = (self.h(i - 1, j) - 2.0 * c + self.h(i + 1, j)).abs();
                l.push(a.max((self.h(i, j - 1) - 2.0 * c + self.h(i, j + 1)).abs()) * 0.25);
            }
        }
        let k = l.len() * 97 / 100;
        *l.select_nth_unstable_by(k, f32::total_cmp).1
    }

    pub fn drape(&self, w: &Way, lift: f32, out: &mut Mesh) {
        let half = self.s.wide() * 0.5;
        let wet = w.water && w.half >= self.s.step;
        let mi = out.mat(&w.mat);
        for l in &w.list {
            for q in l.windows(2) {
                let side = |p: &[f32; 6], k: f32| [p[0] + p[3] * w.half * k, p[1] + p[4] * w.half * k, p[5], (k + 1.0) * w.half, p[2]];
                let quad = [side(&q[0], -1.0), side(&q[1], -1.0), side(&q[1], 1.0), side(&q[0], 1.0)];
                for t in [[0, 1, 2], [0, 2, 3]] {
                    let mut poly: Vec<[f32; 5]> = t.iter().map(|k| quad[*k]).collect();
                    for (axis, sign) in [(0, 1.0), (0, -1.0), (1, 1.0), (1, -1.0)] {
                        poly = clip(&poly, |p| half - p[axis] * sign);
                    }
                    if poly.len() < 3 {
                        continue;
                    }
                    if wet {
                        lay(out, &poly, mi, |p| (p[4], Y));
                        continue;
                    }
                    let lim = |f: fn(f32, f32) -> f32, a: usize| ((poly.iter().map(|p| p[a]).reduce(f).unwrap_or(0.0) + half) / self.s.step).clamp(0.0, self.s.n as f32);
                    for j in lim(f32::min, 1) as usize..(lim(f32::max, 1).ceil() as usize).min(self.s.n) {
                        for i in lim(f32::min, 0) as usize..(lim(f32::max, 0).ceil() as usize).min(self.s.n) {
                            let (x0, z0, s) = (i as f32 * self.s.step - half, j as f32 * self.s.step - half, self.s.step);
                            let mut own = clip(&poly, |p| p[0] - x0);
                            own = clip(&own, |p| x0 + s - p[0]);
                            own = clip(&own, |p| p[1] - z0);
                            own = clip(&own, |p| z0 + s - p[1]);
                            for sign in [1.0, -1.0] {
                                let part = clip(&own, |p| (s - (p[0] - x0) - (p[1] - z0)) * sign);
                                if part.len() >= 3 {
                                    lay(out, &part, mi, |p| { let (y, n) = self.at(p[0], p[1]); (y + lift, n) });
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn clip(p: &[[f32; 5]], f: impl Fn(&[f32; 5]) -> f32) -> Vec<[f32; 5]> {
    let mut out = Vec::with_capacity(p.len() + 2);
    for i in 0..p.len() {
        let (a, b) = (&p[i], &p[(i + 1) % p.len()]);
        let (da, db) = (f(a), f(b));
        if da >= 0.0 {
            out.push(*a);
        }
        if (da > 0.0 && db < 0.0) || (da < 0.0 && db > 0.0) {
            let (a, b, t) = if da > 0.0 { (a, b, da / (da - db)) } else { (b, a, db / (db - da)) };
            out.push(core::array::from_fn(|k| a[k] + (b[k] - a[k]) * t));
        }
    }
    out
}

fn lay(m: &mut Mesh, p: &[[f32; 5]], mat: u16, f: impl Fn(&[f32; 5]) -> (f32, V3)) {
    let first = m.nv() as u32;
    let area: f32 = (0..p.len()).map(|i| { let (a, b) = (p[i], p[(i + 1) % p.len()]); a[0] * b[1] - a[1] * b[0] }).sum();
    if area.abs() < 1e-6 {
        return;
    }
    for q in p {
        let (y, n) = f(q);
        m.push([q[0], y, q[1]], n, [q[3], q[2]], [255; 4]);
    }
    for k in 1..p.len() as u32 - 1 {
        if area < 0.0 { m.push_tri(first, first + k, first + k + 1, mat) } else { m.push_tri(first, first + k + 1, first + k, mat) }
    }
}
