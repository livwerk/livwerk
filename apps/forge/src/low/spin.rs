use crate::ray::Bvh;
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug)]
pub struct Axis {
    pub at: V3,
    pub dir: V3,
    pub u: V3,
    pub v: V3,
}

pub struct Dots(pub Vec<(V3, V3, f32)>);

impl Dots {
    pub fn of(m: &Mesh) -> Dots {
        Dots((0..m.nt()).map(|t| {
            let (p, n) = (m.tri_pos(t), m.face_normal(t));
            (mul(add(add(p[0], p[1]), p[2]), 1.0 / 3.0), norm(n), len(n) * 0.5)
        }).filter(|d| d.2 > 0.0).collect())
    }

    pub fn some(&self, n: usize) -> Vec<(V3, V3)> {
        let all: f64 = self.0.iter().map(|d| d.2 as f64).sum();
        let step = all / n.max(1) as f64;
        let (mut left, mut out) = (step * 0.5, Vec::with_capacity(n));
        for (p, q, w) in &self.0 {
            left -= *w as f64;
            while left <= 0.0 && out.len() < n {
                out.push((*p, *q));
                left += step;
            }
        }
        out
    }

    pub fn each(&self, n: usize) -> Vec<(V3, V3)> {
        self.0.iter().step_by((self.0.len() / n.max(1)).max(1)).map(|d| (d.0, d.1)).collect()
    }

    fn middle(&self) -> V3 {
        let all: f64 = self.0.iter().map(|d| d.2 as f64).sum();
        [0, 1, 2].map(|k| (self.0.iter().map(|d| d.0[k] as f64 * d.2 as f64).sum::<f64>() / all.max(1e-30)) as f32)
    }

    fn spread(&self, mid: V3) -> ([f32; 3], [V3; 3]) {
        let mut a = [[0f64; 3]; 3];
        for (p, _, w) in &self.0 {
            let q = sub(*p, mid);
            (0..3).for_each(|i| (0..3).for_each(|j| a[i][j] += q[i] as f64 * q[j] as f64 * *w as f64));
        }
        let mut v = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0f64]];
        for _ in 0..24 {
            for (p, q) in [(0, 1), (0, 2), (1, 2)] {
                if a[p][q].abs() < 1e-30 {
                    continue;
                }
                let t = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
                let t = t.signum() / (t.abs() + (t * t + 1.0).sqrt());
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for k in 0..3 {
                    (a[k][p], a[k][q]) = (c * a[k][p] - s * a[k][q], s * a[k][p] + c * a[k][q]);
                }
                for k in 0..3 {
                    (a[p][k], a[q][k]) = (c * a[p][k] - s * a[q][k], s * a[p][k] + c * a[q][k]);
                }
                for row in &mut v {
                    (row[p], row[q]) = (c * row[p] - s * row[q], s * row[p] + c * row[q]);
                }
            }
        }
        ([0, 1, 2].map(|k| a[k][k] as f32), [0, 1, 2].map(|k| norm([v[0][k] as f32, v[1][k] as f32, v[2][k] as f32])))
    }

    pub fn frames(&self) -> (V3, [f32; 3], [V3; 3]) {
        let mid = self.middle();
        let (l, d) = self.spread(mid);
        (mid, l, d)
    }
}

fn snapped(d: V3) -> V3 {
    [X, Y, Z].into_iter().find(|a| dot(*a, d).abs() > 0.99998).unwrap_or(d)
}

impl Axis {
    pub fn new(at: V3, dir: V3) -> Axis {
        let dir = norm_or(dir, Y);
        let u = perp(dir);
        Axis { at, dir, u, v: cross(dir, u) }
    }

    pub fn flat(&self, p: V3) -> V3 {
        let q = sub(p, self.at);
        [dot(q, self.u), dot(q, self.v), dot(q, self.dir)]
    }

    pub fn round(&self, p: V3) -> (f32, f32, f32) {
        let q = self.flat(p);
        (q[0].hypot(q[1]), q[2], q[1].atan2(q[0]))
    }

    pub fn out(&self, a: f32) -> V3 {
        add(mul(self.u, a.cos()), mul(self.v, a.sin()))
    }

    pub fn put(&self, r: f32, y: f32, a: f32) -> V3 {
        madd(madd(self.at, self.out(a), r), self.dir, y)
    }

    pub fn turn(&self, a: f32) -> Xf {
        let r = Xf::rotate(self.dir, a.to_degrees());
        Xf::translate(self.at).mul(r).mul(Xf::translate(mul(self.at, -1.0)))
    }

    pub fn same(&self, o: &Axis, tol: f32) -> bool {
        let d = sub(o.at, self.at);
        dot(self.dir, o.dir).abs() > 0.99996 && len(madd(d, self.dir, -dot(d, self.dir))) < tol
    }

    pub fn guess(m: &Mesh, d: &Dots) -> Vec<Axis> {
        let (mid, l, v) = d.frames();
        let top = l.iter().copied().fold(0f32, f32::max).max(1e-30);
        let near = |i: usize, j: usize| (l[i] - l[j]).abs() < 0.035 * l[i].max(l[j]).max(top * 1e-4);
        let pairs = [(0, 1, 2), (0, 2, 1), (1, 2, 0)];
        let mut out: Vec<Axis> = pairs.iter().filter(|(i, j, _)| near(*i, *j)).map(|(_, _, k)| Axis::new(mid, snapped(v[*k]))).collect();
        if out.len() == 3 {
            out.extend([X, Y, Z].map(|a| Axis::new(mid, a)));
        }
        out.iter_mut().for_each(|a| a.center(m));
        out
    }

    fn center(&mut self, m: &Mesh) {
        const N: usize = 72;
        for _ in 0..3 {
            let mut far = [0f32; N];
            for p in &m.pos {
                let (r, _, a) = self.round(*p);
                let k = ((a / TAU).rem_euclid(1.0) * N as f32) as usize % N;
                far[k] = far[k].max(r);
            }
            if far.contains(&0.0) {
                return;
            }
            let both: Vec<f32> = (0..N / 2).map(|k| (far[k] - far[k + N / 2]) * 0.5).collect();
            let wave = |f: &dyn Fn(f32) -> f32| both.iter().enumerate().map(|(k, x)| x * f((k as f32 + 0.5) / N as f32 * TAU)).sum::<f32>() * 4.0 / N as f32;
            let (c, s) = (wave(&f32::cos), wave(&f32::sin));
            self.at = madd(madd(self.at, self.u, c), self.v, s);
        }
    }

    pub fn folds(&self, near: &Bvh, some: &[(V3, V3)], tol: f32) -> Option<(usize, f32)> {
        let far = some.iter().map(|p| self.round(p.0).0).fold(0f32, f32::max);
        [64, 60, 56, 54, 50, 48, 45, 44, 42, 40, 36, 35, 34, 33, 32, 31, 30, 29, 28, 27, 26, 25, 24, 23, 22, 21, 20, 19, 18, 17, 16, 15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2].into_iter().filter(|n| far * TAU / *n as f32 > tol * 6.0).find_map(|n| {
            let x = self.turn(TAU / n as f32);
            let share = agree(near, some, &x, tol);
            (share >= 0.965).then_some((n, 1.0 - share))
        })
    }
}

pub fn agree(near: &Bvh, some: &[(V3, V3)], x: &Xf, tol: f32) -> f32 {
    let mut miss = 0;
    let most = (some.len() as f32 * 0.06) as usize + 1;
    for (p, _) in some {
        if near.nearest(x.point(*p), tol).is_none() {
            miss += 1;
            if miss > most {
                return 0.0;
            }
        }
    }
    1.0 - miss as f32 / some.len().max(1) as f32
}

pub fn mirrors(d: &Dots, near: &Bvh, some: &[(V3, V3)], tol: f32) -> Option<(V3, V3, f32)> {
    let (mid, _, v) = d.frames();
    v.into_iter().map(snapped).chain([X, Y, Z]).find_map(|n| {
        let x = flip(mid, n);
        let share = agree(near, some, &x, tol);
        (share >= 0.985).then_some((mid, n, 1.0 - share))
    })
}

pub fn flip(at: V3, n: V3) -> Xf {
    let f = |a: V3| madd(a, n, -2.0 * dot(a, n));
    Xf { x: f(X), y: f(Y), z: f(Z), t: mul(n, 2.0 * dot(at, n)) }
}
