pub struct Cma {
    pub n: usize,
    pub mean: Vec<f64>,
    pub sigma: f64,
    pub lambda: usize,
    weights: Vec<f64>,
    mueff: f64,
    c: Vec<f64>,
    b: Vec<f64>,
    d: Vec<f64>,
    pc: Vec<f64>,
    ps: Vec<f64>,
    gen_no: usize,
    seed: u64,
}

fn next(s: &mut u64) -> f64 {
    *s = s.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *s;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
}

fn jacobi(a: &mut [f64], n: usize) -> (Vec<f64>, Vec<f64>) {
    let mut v = vec![0.0; n * n];
    (0..n).for_each(|i| v[i * n + i] = 1.0);
    for _ in 0..40 {
        let off: f64 = (0..n).flat_map(|i| (0..i).map(move |j| (i, j))).map(|(i, j)| a[i * n + j] * a[i * n + j]).sum();
        if off < 1e-22 {
            break;
        }
        for p in 0..n {
            for q in p + 1..n {
                let x = a[p * n + q];
                if x.abs() < 1e-18 {
                    continue;
                }
                let t = (a[q * n + q] - a[p * n + p]) / (2.0 * x);
                let t = t.signum() / (t.abs() + (t * t + 1.0).sqrt());
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for k in 0..n {
                    let (u, w) = (a[k * n + p], a[k * n + q]);
                    (a[k * n + p], a[k * n + q]) = (c * u - s * w, s * u + c * w);
                }
                for k in 0..n {
                    let (u, w) = (a[p * n + k], a[q * n + k]);
                    (a[p * n + k], a[q * n + k]) = (c * u - s * w, s * u + c * w);
                }
                for k in 0..n {
                    let (u, w) = (v[k * n + p], v[k * n + q]);
                    (v[k * n + p], v[k * n + q]) = (c * u - s * w, s * u + c * w);
                }
            }
        }
    }
    ((0..n).map(|i| a[i * n + i]).collect(), v)
}

impl Cma {
    pub fn new(mean: Vec<f64>, wide: Vec<f64>, sigma: f64, lambda: usize, seed: u64) -> Cma {
        let n = mean.len();
        let mu = lambda / 2;
        let raw: Vec<f64> = (0..mu).map(|i| ((lambda as f64 + 1.0) / 2.0).ln() - ((i + 1) as f64).ln()).collect();
        let sum: f64 = raw.iter().sum();
        let weights: Vec<f64> = raw.iter().map(|w| w / sum).collect();
        let mueff = 1.0 / weights.iter().map(|w| w * w).sum::<f64>();
        let mut c = vec![0.0; n * n];
        (0..n).for_each(|i| c[i * n + i] = wide[i] * wide[i]);
        let mut b = vec![0.0; n * n];
        (0..n).for_each(|i| b[i * n + i] = 1.0);
        Cma { n, mean, sigma, lambda, weights, mueff, c, b, d: wide, pc: vec![0.0; n], ps: vec![0.0; n], gen_no: 0, seed }
    }

    pub fn ask(&mut self) -> Vec<Vec<f64>> {
        let n = self.n;
        (0..self.lambda).map(|_| {
            let z: Vec<f64> = (0..n).map(|_| (-2.0 * next(&mut self.seed).max(1e-300).ln()).sqrt() * (std::f64::consts::TAU * next(&mut self.seed)).cos()).collect();
            (0..n).map(|i| self.mean[i] + self.sigma * (0..n).map(|k| self.b[i * n + k] * self.d[k] * z[k]).sum::<f64>()).collect()
        }).collect()
    }

    pub fn tell(&mut self, mut got: Vec<(f64, Vec<f64>)>) {
        got.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (n, nf) = (self.n, self.n as f64);
        let old = self.mean.clone();
        for i in 0..n {
            self.mean[i] = self.weights.iter().zip(&got).map(|(w, g)| w * g.1[i]).sum();
        }
        let y: Vec<f64> = (0..n).map(|i| (self.mean[i] - old[i]) / self.sigma).collect();
        let cs = (self.mueff + 2.0) / (nf + self.mueff + 5.0);
        let ds = 1.0 + cs + 2.0 * (((self.mueff - 1.0) / (nf + 1.0)).sqrt() - 1.0).max(0.0);
        let cc = (4.0 + self.mueff / nf) / (nf + 4.0 + 2.0 * self.mueff / nf);
        let c1 = 2.0 / ((nf + 1.3).powi(2) + self.mueff);
        let cm = (1.0 - c1).min(2.0 * (self.mueff - 2.0 + 1.0 / self.mueff) / ((nf + 2.0).powi(2) + self.mueff));
        let chi = nf.sqrt() * (1.0 - 1.0 / (4.0 * nf) + 1.0 / (21.0 * nf * nf));
        let u: Vec<f64> = (0..n).map(|k| (0..n).map(|i| self.b[i * n + k] * y[i]).sum::<f64>() / self.d[k].max(1e-12)).collect();
        let k = (cs * (2.0 - cs) * self.mueff).sqrt();
        for i in 0..n {
            self.ps[i] = (1.0 - cs) * self.ps[i] + k * (0..n).map(|j| self.b[i * n + j] * u[j]).sum::<f64>();
        }
        let len = self.ps.iter().map(|x| x * x).sum::<f64>().sqrt();
        self.gen_no += 1;
        let hs = len / (1.0 - (1.0 - cs).powi(2 * self.gen_no as i32)).sqrt() < (1.4 + 2.0 / (nf + 1.0)) * chi;
        let k = if hs { (cc * (2.0 - cc) * self.mueff).sqrt() } else { 0.0 };
        for i in 0..n {
            self.pc[i] = (1.0 - cc) * self.pc[i] + k * y[i];
        }
        for i in 0..n {
            for j in 0..n {
                let rank: f64 = self.weights.iter().zip(&got).map(|(w, g)| w * (g.1[i] - old[i]) * (g.1[j] - old[j]) / (self.sigma * self.sigma)).sum();
                let keep = 1.0 - c1 - cm + if hs { 0.0 } else { c1 * cc * (2.0 - cc) };
                self.c[i * n + j] = keep * self.c[i * n + j] + c1 * self.pc[i] * self.pc[j] + cm * rank;
            }
        }
        self.sigma *= ((cs / ds) * (len / chi - 1.0)).exp().min(1.6);
        let mut a = self.c.clone();
        for i in 0..n {
            for j in 0..i {
                let m = (a[i * n + j] + a[j * n + i]) * 0.5;
                (a[i * n + j], a[j * n + i]) = (m, m);
            }
        }
        let (e, v) = jacobi(&mut a, n);
        self.d = e.iter().map(|x| x.max(1e-14).sqrt()).collect();
        self.b = v;
    }

    pub fn width(&self) -> f64 {
        self.sigma * self.d.iter().copied().fold(0.0, f64::max)
    }
}
