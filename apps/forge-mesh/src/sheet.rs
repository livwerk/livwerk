use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;

#[derive(Clone)]
pub struct Sheet {
    pub net: Vec<Vec<V3>>,
    pub load: Vec<Vec<f32>>,
    pub shut: [bool; 2],
    pub kinks: Vec<Kink>,
}

#[derive(Clone)]
pub struct Kink {
    pub v: f32,
    pub wide: f32,
    pub from: f32,
    pub to: f32,
    pub coef: Vec<V3>,
    pub soft: Vec<f32>,
}

impl Kink {
    fn add(&self, u: f32, v: f32, s: &mut Spot) {
        let (x, t) = ((v - self.v) / self.wide, (u - self.from) / (self.to - self.from));
        if x.abs() >= 1.0 || !(0.0..=1.0).contains(&t) {
            return;
        }
        let (id, b, d) = basis(self.coef.len(), false, t);
        let sum = |w: &[f32; 4]| (0..4).fold([0f32; 3], |s, k| madd(s, self.coef[id[k]], w[k]));
        let (f, g) = (sum(&b), mul(sum(&d), 1.0 / (self.to - self.from)));
        let at = |t: f32| along_list(&self.soft, t).max(1e-4);
        let (e, h) = (at(t), 0.01);
        let de = (at((t + h).min(1.0)) - at((t - h).max(0.0))) / (2.0 * h * (self.to - self.from));
        let r = (x * x + e * e).sqrt();
        let k = (1.0 - r).max(0.0);
        let slope = -3.0 * k * k / r;
        s.p = madd(s.p, f, k * k * k);
        s.du = add(s.du, madd(mul(g, k * k * k), f, slope * e * de));
        s.dv = madd(s.dv, f, slope * x / self.wide);
    }
}

pub struct Spot {
    pub p: V3,
    pub du: V3,
    pub dv: V3,
}

impl Spot {
    pub fn n(&self) -> V3 {
        norm_or(cross(self.du, self.dv), Y)
    }
}

fn basis(n: usize, shut: bool, t: f32) -> ([usize; 4], [f32; 4], [f32; 4]) {
    let deg = if shut { 3 } else { 3.min(n - 1) };
    let spans = if shut { n } else { n - deg };
    let x = t.clamp(0.0, 1.0) * spans as f32;
    let s = (x as usize).min(spans - 1);
    let knot = |i: i64| -> f32 { if shut { i as f32 - deg as f32 } else { (i - deg as i64).clamp(0, spans as i64) as f32 } };
    let k = s + deg;
    let run = |d: usize| {
        let mut b = [0f32; 4];
        b[0] = 1.0;
        for j in 1..=d {
            let mut old = 0f32;
            for r in 0..j {
                let (hi, lo) = (knot((k + r + 1) as i64), knot((k + r + 1) as i64 - j as i64));
                let w = if hi > lo { b[r] / (hi - lo) } else { 0.0 };
                b[r] = old + (hi - x) * w;
                old = (x - lo) * w;
            }
            b[j] = old;
        }
        b
    };
    let b = run(deg);
    let low = if deg > 0 { run(deg - 1) } else { [0.0; 4] };
    let mut d = [0f32; 4];
    for r in 0..=deg {
        let i = (k - deg + r) as i64;
        let left = knot(i + deg as i64) - knot(i);
        let right = knot(i + deg as i64 + 1) - knot(i + 1);
        let a = if r > 0 && left > 0.0 { low[r - 1] / left } else { 0.0 };
        let c = if r < deg && right > 0.0 { low[r] / right } else { 0.0 };
        d[r] = deg as f32 * (a - c) * spans as f32;
    }
    (core::array::from_fn(|r| if shut { (s + r) % n } else { (s + r).min(n - 1) }), b, d)
}

fn solve(rows: &[Vec<f32>], rhs: &mut [Vec<V3>]) {
    let n = rows.len();
    let mut a: Vec<Vec<f64>> = rows.iter().map(|r| r.iter().map(|x| *x as f64).collect()).collect();
    let mut b: Vec<Vec<[f64; 3]>> = rhs.iter().map(|r| r.iter().map(|p| p.map(f64::from)).collect()).collect();
    for i in 0..n {
        let p = (i..n).max_by(|x, y| a[*x][i].abs().total_cmp(&a[*y][i].abs())).unwrap_or(i);
        a.swap(i, p);
        b.swap(i, p);
        for j in i + 1..n {
            let k = a[j][i] / a[i][i];
            if k == 0.0 {
                continue;
            }
            for c in i..n {
                a[j][c] -= k * a[i][c];
            }
            for c in 0..b[j].len() {
                for q in 0..3 {
                    b[j][c][q] -= k * b[i][c][q];
                }
            }
        }
    }
    for i in (0..n).rev() {
        for c in 0..b[i].len() {
            for q in 0..3 {
                let s: f64 = (i + 1..n).map(|j| a[i][j] * b[j][c][q]).sum();
                b[i][c][q] = (b[i][c][q] - s) / a[i][i];
            }
        }
    }
    rhs.iter_mut().zip(b).for_each(|(r, b)| r.iter_mut().zip(b).for_each(|(p, q)| *p = q.map(|x| x as f32)));
}

fn turned(m: &[Vec<V3>]) -> Vec<Vec<V3>> {
    (0..m[0].len()).map(|i| m.iter().map(|r| r[i]).collect()).collect()
}

impl Sheet {
    pub fn through(pts: &[Vec<V3>], shut: [bool; 2]) -> Sheet {
        let fit = |m: &[Vec<V3>], shut: bool| {
            let n = m.len();
            let at = |i: usize| if shut { i as f32 / n as f32 } else { i as f32 / (n - 1) as f32 };
            let rows: Vec<Vec<f32>> = (0..n).map(|i| {
                let (id, b, _) = basis(n, shut, at(i));
                let mut r = vec![0f32; n];
                (0..4).for_each(|k| r[id[k]] += b[k]);
                r
            }).collect();
            let mut out = m.to_vec();
            solve(&rows, &mut out);
            out
        };
        let v = fit(pts, shut[1]);
        let net = turned(&fit(&turned(&v), shut[0]));
        Sheet { load: net.iter().map(|r| vec![1.0; r.len()]).collect(), net, shut, kinks: Vec::new() }
    }

    pub fn at(&self, u: f32, v: f32) -> Spot {
        let mut s = self.calm(u, v);
        self.kinks.iter().for_each(|k| k.add(u, v, &mut s));
        s
    }

    fn calm(&self, u: f32, v: f32) -> Spot {
        let ((iu, bu, du), (iv, bv, dv)) = (basis(self.net[0].len(), self.shut[0], u), basis(self.net.len(), self.shut[1], v));
        let (mut p, mut pu, mut pv) = ([0f32; 4], [0f32; 4], [0f32; 4]);
        for j in 0..4 {
            for i in 0..4 {
                let (q, w) = (self.net[iv[j]][iu[i]], self.load[iv[j]][iu[i]]);
                let h = [q[0] * w, q[1] * w, q[2] * w, w];
                for k in 0..4 {
                    p[k] += h[k] * bu[i] * bv[j];
                    pu[k] += h[k] * du[i] * bv[j];
                    pv[k] += h[k] * bu[i] * dv[j];
                }
            }
        }
        let w = p[3].max(1e-9);
        let x = [p[0] / w, p[1] / w, p[2] / w];
        let rate = |d: [f32; 4]| [0, 1, 2].map(|k| (d[k] - x[k] * d[3]) / w);
        Spot { p: x, du: rate(pu), dv: rate(pv) }
    }

    pub fn grid(&self, slack: f32, least: f32) -> (Vec<Vec<Spot>>, [usize; 2]) {
        let stops = |along: usize| -> Vec<f32> {
            let spans = if self.shut[along] { [self.net[0].len(), self.net.len()][along] } else { [self.net[0].len(), self.net.len()][along].saturating_sub(3).max(1) };
            let probe = |t: f32, s: f32| if along == 0 { self.calm(t, s).p } else { self.calm(s, t).p };
            let count = spans * 4;
            let mut need = vec![least; count];
            for s in 0..=8 {
                for (i, n) in need.iter_mut().enumerate() {
                    let h = 1.0 / count as f32;
                    let (a, b, c) = (probe(i as f32 * h, s as f32 / 8.0), probe((i as f32 + 0.5) * h, s as f32 / 8.0), probe((i as f32 + 1.0) * h, s as f32 / 8.0));
                    *n = n.max(dist(b, mul(add(a, c), 0.5)) / slack.max(1e-7));
                }
            }
            let need: Vec<f32> = need.into_iter().map(|n| n.sqrt().min(24.0)).collect();
            if least >= 1.0 {
                let n = ((count as f32 * need.iter().copied().fold(1f32, f32::max)).ceil() as usize).clamp(4, 400);
                return (0..=n).map(|i| i as f32 / n as f32).collect();
            }
            let dense: Vec<f32> = (0..count).map(|i| need[i.saturating_sub(1)..(i + 2).min(count)].iter().copied().fold(0f32, f32::max)).collect();
            let all = dense.iter().sum::<f32>();
            let n = (all.ceil() as usize).clamp(4, 400);
            let (mut far, mut i) = (0f32, 0);
            let inner = (1..n).map(|k| {
                let want = all * k as f32 / n as f32;
                while i + 1 < count && far + dense[i] < want {
                    far += dense[i];
                    i += 1;
                }
                (i as f32 + ((want - far) / dense[i]).clamp(0.0, 1.0)) / count as f32
            });
            std::iter::once(0.0).chain(inner).chain([1.0]).collect()
        };
        let us = stops(0);
        let mut rows = stops(1);
        for k in &self.kinks {
            let e = k.soft.iter().sum::<f32>() / k.soft.len() as f32;
            rows.extend([-6.0, -3.5, -2.0, -1.2, -0.6, -0.25, 0.0, 0.25, 0.6, 1.2, 2.0, 3.5, 6.0].map(|x| k.v + k.wide * e * x).into_iter().filter(|v| (0.0..=1.0).contains(v)));
        }
        rows.sort_by(f32::total_cmp);
        rows.dedup_by(|a, b| *a - *b < 1e-6);
        (rows.iter().map(|v| us.iter().map(|u| self.at(*u, *v)).collect()).collect(), [us.len() - 1, rows.len() - 1])
    }
}

pub fn shell(pts: &[Vec<(V3, V3)>], shut: [bool; 2], thick: f32) -> Mesh {
    let mut m = Mesh::new();
    let mat = m.mat("default");
    let (nv, nu) = (pts.len(), pts[0].len());
    let far = |a: V3, b: V3| dist(a, b);
    let u: Vec<f32> = (0..nu).scan(0f32, |s, i| { if i > 0 { *s += (0..nv).map(|j| far(pts[j][i].0, pts[j][i - 1].0)).sum::<f32>() / nv as f32 } Some(*s) }).collect();
    let v: Vec<f32> = (0..nv).scan(0f32, |s, j| { if j > 0 { *s += (0..nu).map(|i| far(pts[j][i].0, pts[j - 1][i].0)).sum::<f32>() / nu as f32 } Some(*s) }).collect();
    let layer = |m: &mut Mesh, off: f32, flip: bool| {
        let base = m.nv() as u32;
        for (j, r) in pts.iter().enumerate() {
            for (i, (p, n)) in r.iter().enumerate() {
                m.push(madd(*p, *n, -off), if flip { mul(*n, -1.0) } else { *n }, [u[i], v[j]], [255; 4]);
            }
        }
        for j in 0..nv as u32 - 1 {
            for i in 0..nu as u32 - 1 {
                let w = nu as u32;
                let (a, b, c, d) = (base + j * w + i, base + j * w + i + 1, base + (j + 1) * w + i + 1, base + (j + 1) * w + i);
                for t in [[a, b, c], [a, c, d]] {
                    let p = t.map(|k| m.pos[k as usize]);
                    if len(cross(sub(p[1], p[0]), sub(p[2], p[0]))) < 1e-13 {
                        continue;
                    }
                    let t = if flip { [t[0], t[2], t[1]] } else { t };
                    m.push_tri(t[0], t[1], t[2], mat);
                }
            }
        }
    };
    layer(&mut m, 0.0, false);
    if thick <= 0.0 {
        return m;
    }
    layer(&mut m, thick, true);
    let mut wall = |line: Vec<(V3, V3)>, flip: bool| {
        let mut along = 0f32;
        for w in line.windows(2) {
            let [(a, na), (b, nb)] = [w[0], w[1]];
            if dist(a, b) < 1e-7 {
                continue;
            }
            let (c, d) = (madd(b, nb, -thick), madd(a, na, -thick));
            let n = norm(cross(sub(b, a), sub(d, a)));
            let n = if flip { mul(n, -1.0) } else { n };
            let next = along + dist(a, b);
            let q = [m.push(a, n, [along, 0.0], [255; 4]), m.push(b, n, [next, 0.0], [255; 4]), m.push(c, n, [next, thick], [255; 4]), m.push(d, n, [along, thick], [255; 4])];
            for t in [[0, 1, 2], [0, 2, 3]] {
                let t = if flip { [t[0], t[2], t[1]] } else { t };
                m.push_tri(q[t[0]], q[t[1]], q[t[2]], mat);
            }
            along = next;
        }
    };
    if !shut[1] {
        wall(pts[0].clone(), true);
        wall(pts[nv - 1].clone(), false);
    }
    if !shut[0] {
        wall(pts.iter().map(|r| r[0]).collect(), false);
        wall(pts.iter().map(|r| r[nu - 1]).collect(), true);
    }
    m
}

pub fn along_list(l: &[f32], t: f32) -> f32 {
    glide(&l.iter().map(|x| [*x; 2]).collect::<Vec<_>>(), t)[0]
}

pub fn glide(l: &[V2], t: f32) -> V2 {
    if l.len() < 2 {
        return l.first().copied().unwrap_or([1.0; 2]);
    }
    let x = t.clamp(0.0, 1.0) * (l.len() - 1) as f32;
    let i = (x as usize).min(l.len() - 2);
    let at = |k: i64| l[k.clamp(0, l.len() as i64 - 1) as usize];
    let (p, q, r, s, u) = (at(i as i64 - 1), at(i as i64), at(i as i64 + 1), at(i as i64 + 2), x - i as f32);
    if l.len() == 2 {
        return [0, 1].map(|k| q[k] + (r[k] - q[k]) * u);
    }
    [0, 1].map(|k| (q[k] + 0.5 * u * (r[k] - p[k] + u * (2.0 * p[k] - 5.0 * q[k] + 4.0 * r[k] - s[k] + u * (3.0 * (q[k] - r[k]) + s[k] - p[k])))).max(0.0))
}
