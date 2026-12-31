use crate::blend_ikm::V;
use std::f64::consts::FRAC_PI_4;

pub struct Jac {
    dof: usize,
    task: usize,
    j: Vec<f64>,
    beta: Vec<f64>,
    pub d_theta: Vec<f64>,
    d_norm_weight: Vec<f64>,
    weight: Vec<f64>,
    weight_sqrt: Vec<f64>,
}

fn svd_tall(a: &[f64], p: usize, q: usize) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
    let mut u = a.to_vec();
    let mut v = vec![0.0; q * q];
    for i in 0..q {
        v[i * q + i] = 1.0;
    }
    for _ in 0..80 {
        let mut moved = false;
        for i in 0..q {
            for j in i + 1..q {
                let (mut al, mut be, mut ga) = (0.0, 0.0, 0.0);
                for k in 0..p {
                    let (x, y) = (u[k * q + i], u[k * q + j]);
                    al += x * x;
                    be += y * y;
                    ga += x * y;
                }
                if ga.abs() <= 1e-15 * (al * be).sqrt() || ga == 0.0 {
                    continue;
                }
                moved = true;
                let zeta = (be - al) / (2.0 * ga);
                let t = zeta.signum() / (zeta.abs() + (1.0 + zeta * zeta).sqrt());
                let c = 1.0 / (1.0 + t * t).sqrt();
                let s = c * t;
                for k in 0..p {
                    let (x, y) = (u[k * q + i], u[k * q + j]);
                    (u[k * q + i], u[k * q + j]) = (c * x - s * y, s * x + c * y);
                }
                for k in 0..q {
                    let (x, y) = (v[k * q + i], v[k * q + j]);
                    (v[k * q + i], v[k * q + j]) = (c * x - s * y, s * x + c * y);
                }
            }
        }
        if !moved {
            break;
        }
    }
    let mut w = vec![0.0; q];
    for j in 0..q {
        let n = (0..p).map(|k| u[k * q + j] * u[k * q + j]).sum::<f64>().sqrt();
        w[j] = n;
        if n > 0.0 {
            for k in 0..p {
                u[k * q + j] /= n;
            }
        }
    }
    (u, w, v)
}

impl Jac {
    pub fn new(dof: usize, task: usize) -> Jac {
        Jac { dof, task, j: vec![0.0; task * dof], beta: vec![0.0; task], d_theta: vec![0.0; dof], d_norm_weight: vec![0.0; dof], weight: vec![1.0; dof], weight_sqrt: vec![1.0; dof] }
    }

    pub fn set_dof_weight(&mut self, dof: usize, w: f64) {
        (self.weight[dof], self.weight_sqrt[dof]) = (w, w.sqrt());
    }

    pub fn set_betas(&mut self, id: usize, v: V) {
        self.beta[id..id + 3].copy_from_slice(&v);
    }

    pub fn set_derivatives(&mut self, id: usize, dof: usize, v: V, norm_weight: f64) {
        for k in 0..3 {
            self.j[(id + k) * self.dof + dof] = v[k] * self.weight_sqrt[dof];
        }
        self.d_norm_weight[dof] = norm_weight;
    }

    pub fn lock(&mut self, dof: usize, delta: f64) {
        for i in 0..self.task {
            self.beta[i] -= self.j[i * self.dof + dof] * delta;
            self.j[i * self.dof + dof] = 0.0;
        }
        self.d_theta[dof] = 0.0;
    }

    pub fn angle_update_norm(&self) -> f64 {
        (0..self.dof).map(|i| (self.d_theta[i] * self.d_norm_weight[i]).abs()).fold(0.0, f64::max)
    }

    pub fn invert(&mut self) {
        let (m, n) = (self.task, self.dof);
        let (u, w, v, r) = if m >= n {
            let (u, w, v) = svd_tall(&self.j, m, n);
            (u, w, v, n)
        } else {
            let mut t = vec![0.0; n * m];
            for i in 0..m {
                for k in 0..n {
                    t[k * m + i] = self.j[i * n + k];
                }
            }
            let (u2, w, v2) = svd_tall(&t, n, m);
            (v2, w, u2, m)
        };
        let max_change = FRAC_PI_4;
        self.d_theta.iter_mut().for_each(|x| *x = 0.0);
        let mut norm = vec![0.0; n];
        for (i, nm) in norm.iter_mut().enumerate() {
            for j in (0..m).step_by(3) {
                let s: f64 = (0..3).map(|k| self.j[(j + k) * n + i] * self.j[(j + k) * n + i]).sum();
                *nm += s.sqrt();
            }
        }
        let mut tmp = vec![0.0; n];
        for i in 0..r {
            if w[i] <= 1e-10 {
                continue;
            }
            let winv = 1.0 / w[i];
            let (mut alpha, mut nn) = (0.0, 0.0);
            for j in (0..m).step_by(3) {
                let mut s = 0.0;
                for k in 0..3 {
                    let x = u[(j + k) * r + i];
                    alpha += x * self.beta[j + k];
                    s += x * x;
                }
                nn += s.sqrt();
            }
            alpha *= winv;
            let (mut mm, mut max_d) = (0.0f64, 0.0f64);
            for j in 0..n {
                let x = v[j * r + i];
                mm += x.abs() * norm[j];
                tmp[j] = x * alpha;
                max_d = max_d.max(tmp[j].abs() * self.weight_sqrt[j]);
            }
            mm *= winv;
            let mut gamma = max_change;
            if nn < mm {
                gamma *= nn / mm;
            }
            let damp = if gamma < max_d { gamma / max_d } else { 1.0 };
            for j in 0..n {
                let dd = (damp / self.weight[j]).min(1.0);
                self.d_theta[j] += 0.80 * dd * tmp[j];
            }
        }
        let mut max_angle = 0.0f64;
        for j in 0..n {
            self.d_theta[j] *= self.weight[j];
            max_angle = max_angle.max(self.d_theta[j].abs());
        }
        if max_angle > max_change {
            let damp = max_change / (max_change + max_angle);
            self.d_theta.iter_mut().for_each(|x| *x *= damp);
        }
    }
}
