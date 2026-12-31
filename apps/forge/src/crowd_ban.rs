use engine_core_mesh::v::*;

const MOST: usize = 1800;

pub struct Ban {
    lo: V2,
    cell: f32,
    n: [usize; 2],
    far: Vec<f32>,
    any: bool,
}

fn seg(a: V2, b: V2) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

fn sweep(row: &mut [f32], v: &mut [usize], z: &mut [f32], old: &mut [f32]) {
    let n = row.len();
    old[..n].copy_from_slice(row);
    let mut k = 0;
    (v[0], z[0], z[1]) = (0, f32::NEG_INFINITY, f32::INFINITY);
    for q in 1..n {
        loop {
            let p = v[k];
            let s = ((old[q] + (q * q) as f32) - (old[p] + (p * p) as f32)) / (2.0 * (q - p) as f32);
            if s > z[k] || k == 0 {
                if s > z[k] {
                    k += 1;
                }
                (v[k], z[k], z[k + 1]) = (q, if k == 0 { f32::NEG_INFINITY } else { s }, f32::INFINITY);
                break;
            }
            k -= 1;
        }
    }
    let mut k = 0;
    for (q, r) in row.iter_mut().enumerate() {
        while z[k + 1] < q as f32 {
            k += 1;
        }
        let d = q as f32 - v[k] as f32;
        *r = d * d + old[v[k]];
    }
}

impl Ban {
    pub fn new(lo: V2, hi: V2) -> Ban {
        let e = [hi[0] - lo[0], hi[1] - lo[1]].map(|x| x.max(0.01));
        let cell = (e[0].max(e[1]) / MOST as f32).max(0.02);
        let n = e.map(|x| (x / cell).ceil() as usize + 1);
        Ban { lo, cell, n, far: vec![1e12; n[0] * n[1]], any: false }
    }

    fn mark(&mut self, p: V2) {
        let c = [0, 1].map(|k| ((p[k] - self.lo[k]) / self.cell).round());
        if c[0] >= 0.0 && c[1] >= 0.0 && (c[0] as usize) < self.n[0] && (c[1] as usize) < self.n[1] {
            self.far[c[1] as usize * self.n[0] + c[0] as usize] = 0.0;
            self.any = true;
        }
    }

    pub fn tri(&mut self, t: [V2; 3]) {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            let n = (seg(a, b) / (self.cell * 0.7)).ceil().min(20_000.0) as usize;
            (0..=n).for_each(|i| { let u = i as f32 / n.max(1) as f32; self.mark([a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u]) });
        }
        let edge = |a: V2, b: V2, p: V2| (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
        let at = |k: usize, f: fn(f32, f32) -> f32| t.iter().map(|p| p[k]).reduce(f).unwrap_or(0.0);
        let from = [0, 1].map(|k| ((at(k, f32::min) - self.lo[k]) / self.cell).floor().max(0.0) as usize);
        let to = [0, 1].map(|k| (((at(k, f32::max) - self.lo[k]) / self.cell).ceil().max(0.0) as usize + 1).min(self.n[k]));
        for y in from[1]..to[1] {
            for x in from[0]..to[0] {
                let p = [self.lo[0] + x as f32 * self.cell, self.lo[1] + y as f32 * self.cell];
                let s = [edge(t[0], t[1], p), edge(t[1], t[2], p), edge(t[2], t[0], p)];
                if s.iter().all(|v| *v >= 0.0) || s.iter().all(|v| *v <= 0.0) {
                    self.far[y * self.n[0] + x] = 0.0;
                    self.any = true;
                }
            }
        }
    }

    pub fn disc(&mut self, c: V2, r: f32) {
        let n = 24;
        let p = |i: usize| { let a = i as f32 / n as f32 * std::f32::consts::TAU; [c[0] + r * engine_core_base::fm::cosf(a), c[1] + r * engine_core_base::fm::sinf(a)] };
        (0..n).for_each(|i| self.tri([c, p(i), p(i + 1)]));
    }

    pub fn strip(&mut self, path: &[V3], half: f32) {
        for s in path.windows(2) {
            let (a, b) = ([s[0][0], s[0][2]], [s[1][0], s[1][2]]);
            let l = seg(a, b).max(1e-6);
            let n = [(b[1] - a[1]) / l * half, -(b[0] - a[0]) / l * half];
            let q = [[a[0] + n[0], a[1] + n[1]], [b[0] + n[0], b[1] + n[1]], [b[0] - n[0], b[1] - n[1]], [a[0] - n[0], a[1] - n[1]]];
            self.tri([q[0], q[1], q[2]]);
            self.tri([q[0], q[2], q[3]]);
            self.disc(b, half);
        }
    }

    pub fn seal(mut self) -> Ban {
        if !self.any {
            return self;
        }
        let (w, h) = (self.n[0], self.n[1]);
        let most = w.max(h) + 1;
        let (mut v, mut z, mut old) = (vec![0usize; most], vec![0f32; most + 1], vec![0f32; most]);
        self.far.chunks_exact_mut(w).for_each(|r| sweep(r, &mut v, &mut z, &mut old));
        let mut col = vec![0f32; h];
        for x in 0..w {
            (0..h).for_each(|y| col[y] = self.far[y * w + x]);
            sweep(&mut col, &mut v, &mut z, &mut old);
            (0..h).for_each(|y| self.far[y * w + x] = col[y]);
        }
        let cell = self.cell;
        self.far.iter_mut().for_each(|d| *d = (d.sqrt() - 0.5).max(0.0) * cell);
        self
    }

    pub fn room(&self, p: V2) -> f32 {
        if !self.any {
            return f32::INFINITY;
        }
        let c = [0, 1].map(|k| ((p[k] - self.lo[k]) / self.cell).round().clamp(0.0, (self.n[k] - 1) as f32) as usize);
        self.far[c[1] * self.n[0] + c[0]]
    }
}
