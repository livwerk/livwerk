use crate::cam::Cam;
use engine_core_mesh::v::*;

type D3 = [f64; 3];

fn d(v: V3) -> D3 {
    v.map(|x| x as f64)
}
fn dt(a: D3, b: D3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cr(a: D3, b: D3) -> D3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn nz(a: D3) -> D3 {
    let l = dt(a, a).sqrt().max(1e-300);
    a.map(|x| x / l)
}

#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub eye: D3,
    pub fwd: D3,
    pub up: D3,
    pub f: f64,
}

impl Pose {
    pub fn look(eye: V3, target: V3, up: V3, fov: f32, h: f64) -> Pose {
        let c = Cam::look(eye, target, up, fov);
        Pose { eye: d(eye), fwd: d(c.fwd), up: d(c.up), f: h * 0.5 / c.tan_half as f64 }
    }

    pub fn project(&self, p: D3, w: f64, h: f64) -> Option<[f64; 2]> {
        let q = [p[0] - self.eye[0], p[1] - self.eye[1], p[2] - self.eye[2]];
        let z = dt(q, self.fwd);
        let r = cr(self.up, self.fwd);
        (z > 1e-9).then(|| [w * 0.5 + self.f * dt(q, r) / z, h * 0.5 - self.f * dt(q, self.up) / z])
    }

    fn step(&self, x: &[f64; 7]) -> Pose {
        let r = cr(self.up, self.fwd);
        let ax = [0, 1, 2].map(|k| r[k] * x[0] + self.up[k] * x[1] + self.fwd[k] * x[2]);
        let a = dt(ax, ax).sqrt();
        let turn = |v: D3| -> D3 {
            if a < 1e-14 {
                return v;
            }
            let k = ax.map(|q| q / a);
            let (s, c) = a.sin_cos();
            let (kv, kd) = (cr(k, v), dt(k, v) * (1.0 - c));
            [0, 1, 2].map(|i| v[i] * c + kv[i] * s + k[i] * kd)
        };
        let fwd = nz(turn(self.fwd));
        let up = turn(self.up);
        let up = nz([0, 1, 2].map(|k| up[k] - fwd[k] * dt(up, fwd)));
        Pose { eye: [0, 1, 2].map(|k| self.eye[k] + r[k] * x[3] + self.up[k] * x[4] + self.fwd[k] * x[5]), fwd, up, f: self.f * x[6].clamp(-0.5, 0.5).exp() }
    }

    pub fn cam(&self, h: f64) -> Cam {
        let f = self.fwd.map(|x| x as f32);
        let up = self.up.map(|x| x as f32);
        Cam { pos: self.eye.map(|x| x as f32), fwd: f, right: cross(up, f), up, tan_half: (h * 0.5 / self.f) as f32, ortho: None }
    }
}

fn cost(p: &Pose, pts: &[(D3, [f64; 2])], w: f64, h: f64, out: &mut Vec<f64>) -> f64 {
    out.clear();
    let mut s = 0.0;
    for (q, px) in pts {
        let e = match p.project(*q, w, h) {
            Some(u) => [(u[0] - px[0]).clamp(-1e5, 1e5), (u[1] - px[1]).clamp(-1e5, 1e5)],
            None => [h * 20.0, h * 20.0],
        };
        s += e[0] * e[0] + e[1] * e[1];
        out.extend(e);
    }
    s
}

fn solve7(mut a: [[f64; 8]; 7], n: usize) -> Option<[f64; 7]> {
    for i in 0..n {
        let p = (i..n).max_by(|x, y| a[*x][i].abs().total_cmp(&a[*y][i].abs()))?;
        if a[p][i].abs() < 1e-300 {
            return None;
        }
        a.swap(i, p);
        for j in 0..n {
            if j != i {
                let k = a[j][i] / a[i][i];
                for c in i..8 {
                    a[j][c] -= k * a[i][c];
                }
            }
        }
    }
    let mut x = [0.0; 7];
    (0..n).for_each(|i| x[i] = a[i][7] / a[i][i]);
    Some(x)
}

pub fn refine(p0: Pose, pts: &[(D3, [f64; 2])], w: f64, h: f64, fixed_f: bool, iters: usize) -> (Pose, f64) {
    let n = if fixed_f { 6 } else { 7 };
    let (mut p, mut lam) = (p0, 1e-2);
    let (mut r, mut r2) = (Vec::new(), Vec::new());
    let mut s = cost(&p, pts, w, h, &mut r);
    let c = pts.iter().fold([0.0; 3], |c, q| [c[0] + q.0[0], c[1] + q.0[1], c[2] + q.0[2]]).map(|x| x / pts.len() as f64);
    for _ in 0..iters {
        let dist = { let q = [c[0] - p.eye[0], c[1] - p.eye[1], c[2] - p.eye[2]]; dt(q, q).sqrt().max(1e-6) };
        let eps = [1e-6, 1e-6, 1e-6, dist * 1e-6, dist * 1e-6, dist * 1e-6, 1e-6];
        let mut jac = Vec::with_capacity(n);
        for k in 0..n {
            let mut x = [0.0; 7];
            x[k] = eps[k];
            cost(&p.step(&x), pts, w, h, &mut r2);
            jac.push(r2.iter().zip(&r).map(|(a, b)| (a - b) / eps[k]).collect::<Vec<f64>>());
        }
        let mut a = [[0.0; 8]; 7];
        for i in 0..n {
            for j in 0..n {
                a[i][j] = jac[i].iter().zip(&jac[j]).map(|(x, y)| x * y).sum();
            }
            a[i][7] = -jac[i].iter().zip(&r).map(|(x, y)| x * y).sum::<f64>();
        }
        let mut better = false;
        for _ in 0..8 {
            let mut m = a;
            (0..n).for_each(|i| m[i][i] += lam * a[i][i].max(1e-9));
            let Some(x) = solve7(m, n) else { lam *= 10.0; continue };
            let q = p.step(&x);
            let s2 = cost(&q, pts, w, h, &mut r2);
            if s2 < s {
                better = s - s2 > s * 1e-10;
                (p, s, lam) = (q, s2, (lam * 0.2).max(1e-12));
                std::mem::swap(&mut r, &mut r2);
                break;
            }
            lam *= 6.0;
        }
        if !better {
            break;
        }
    }
    (p, s)
}

pub fn solve(pts: &[(V3, [f64; 2])], w: f64, h: f64, fov: Option<f32>, guess: Option<Pose>) -> Pose {
    let q: Vec<(D3, [f64; 2])> = pts.iter().map(|(p, u)| (d(*p), *u)).collect();
    let (lo, hi) = pts.iter().fold((pts[0].0, pts[0].0), |(l, h), p| (vmin(l, p.0), vmax(h, p.0)));
    let (c, r) = (mul(add(lo, hi), 0.5), (dist(lo, hi) * 0.5).max(1e-4));
    let mut starts: Vec<Pose> = guess.into_iter().collect();
    let span = { let f = |k: usize| q.iter().map(|x| x.1[k]).fold(f64::MIN, f64::max) - q.iter().map(|x| x.1[k]).fold(f64::MAX, f64::min); f(0).hypot(f(1)).max(1.0) };
    if starts.is_empty() {
        let fovs: Vec<f32> = fov.map_or(vec![25.0, 45.0, 70.0], |f| vec![f]);
        for f in fovs {
            for el in [-35.0f32, -8.0, 12.0, 40.0, 75.0] {
                for az in 0..16 {
                    let (a, e) = (rad(az as f32 * 22.5), rad(el));
                    let dir = [a.sin() * e.cos(), e.sin(), a.cos() * e.cos()];
                    let fp = h * 0.5 / (rad(f) * 0.5).tan() as f64;
                    let away = (2.0 * r as f64 * fp / span) as f32;
                    starts.push(Pose::look(madd(c, dir, away.max(r * 1.05)), c, Y, f, h));
                }
            }
        }
    }
    let first = crate::par::rows(starts.len() as u32, &|i| refine(starts[i as usize], &q, w, h, true, 25));
    let mut order: Vec<usize> = (0..first.len()).collect();
    order.sort_by(|a, b| first[*a].1.total_cmp(&first[*b].1));
    let best = crate::par::rows(order.len().min(12) as u32, &|i| refine(first[order[i as usize]].0, &q, w, h, fov.is_some(), 300));
    best.into_iter().min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0).unwrap_or(starts[0])
}
