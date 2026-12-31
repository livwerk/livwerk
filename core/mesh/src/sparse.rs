#[derive(Clone, Debug, Default)]
pub struct Csr {
    pub n: usize,
    pub ptr: Vec<usize>,
    pub col: Vec<u32>,
    pub val: Vec<f64>,
}

impl Csr {
    pub fn from_triplets(n: usize, t: &[(u32, u32, f64)]) -> Csr {
        let mut o: Vec<usize> = (0..t.len()).collect();
        o.sort_by_key(|k| (t[*k].0, t[*k].1, *k));
        let (mut ptr, mut col, mut val) = (vec![0usize; n + 1], Vec::with_capacity(t.len()), Vec::with_capacity(t.len()));
        let mut last: Option<(u32, u32)> = None;
        for k in o {
            let (r, c, v) = t[k];
            if last == Some((r, c)) {
                *val.last_mut().expect("刚放过") += v;
                continue;
            }
            last = Some((r, c));
            col.push(c);
            val.push(v);
            ptr[r as usize + 1] += 1;
        }
        for r in 0..n {
            ptr[r + 1] += ptr[r];
        }
        Csr { n, ptr, col, val }
    }

    pub fn nnz(&self) -> usize {
        self.val.len()
    }

    pub fn mul(&self, x: &[f64], y: &mut [f64]) {
        for (r, yr) in y.iter_mut().enumerate().take(self.n) {
            let mut s = 0.0;
            for p in self.ptr[r]..self.ptr[r + 1] {
                s += self.val[p] * x[self.col[p] as usize];
            }
            *yr = s;
        }
    }

    pub fn diag(&self) -> Vec<f64> {
        (0..self.n).map(|r| (self.ptr[r]..self.ptr[r + 1]).find(|p| self.col[*p] as usize == r).map_or(0.0, |p| self.val[p])).collect()
    }

    pub fn sub(&self, keep: &[usize]) -> Csr {
        let mut map = vec![u32::MAX; self.n];
        for (k, i) in keep.iter().enumerate() {
            map[*i] = k as u32;
        }
        let mut t = Vec::new();
        for (k, r) in keep.iter().enumerate() {
            for p in self.ptr[*r]..self.ptr[*r + 1] {
                let c = map[self.col[p] as usize];
                if c != u32::MAX {
                    t.push((k as u32, c, self.val[p]));
                }
            }
        }
        Csr::from_triplets(keep.len(), &t)
    }
}

pub fn min_degree(a: &Csr) -> Vec<usize> {
    let n = a.n;
    let mut adj: Vec<Vec<u32>> = (0..n).map(|r| {
        let mut v: Vec<u32> = (a.ptr[r]..a.ptr[r + 1]).map(|p| a.col[p]).filter(|c| *c as usize != r).collect();
        v.sort_unstable();
        v.dedup();
        v
    }).collect();
    let mut extra: Vec<Vec<u32>> = vec![Vec::new(); n];
    for (r, l) in adj.iter().enumerate() {
        for c in l {
            extra[*c as usize].push(r as u32);
        }
    }
    for (l, e) in adj.iter_mut().zip(extra) {
        l.extend(e);
        l.sort_unstable();
        l.dedup();
    }
    let mut heap = std::collections::BTreeSet::new();
    for (i, l) in adj.iter().enumerate() {
        heap.insert((l.len(), i));
    }
    let mut gone = vec![false; n];
    let mut perm = Vec::with_capacity(n);
    while let Some((_, v)) = heap.pop_first() {
        gone[v] = true;
        perm.push(v);
        let nb: Vec<u32> = std::mem::take(&mut adj[v]).into_iter().filter(|u| !gone[*u as usize]).collect();
        for &u in &nb {
            let u = u as usize;
            heap.remove(&(adj[u].len(), u));
            let mut merged = Vec::with_capacity(adj[u].len() + nb.len());
            let (x, y) = (&adj[u], &nb);
            let (mut i, mut j) = (0, 0);
            while i < x.len() || j < y.len() {
                let w = if j >= y.len() || (i < x.len() && x[i] <= y[j]) {
                    let w = x[i];
                    if j < y.len() && y[j] == w {
                        j += 1;
                    }
                    i += 1;
                    w
                } else {
                    j += 1;
                    y[j - 1]
                };
                if w as usize != u && !gone[w as usize] {
                    merged.push(w);
                }
            }
            adj[u] = merged;
            heap.insert((adj[u].len(), u));
        }
    }
    perm
}

#[derive(Clone, Debug)]
pub struct Chol {
    pub n: usize,
    perm: Vec<usize>,
    lp: Vec<usize>,
    li: Vec<u32>,
    lx: Vec<f64>,
    d: Vec<f64>,
}

impl Chol {
    pub fn new(a: &Csr) -> Result<Chol, usize> {
        Chol::with_order(a, min_degree(a))
    }

    pub fn with_order(a: &Csr, perm: Vec<usize>) -> Result<Chol, usize> {
        let n = a.n;
        let mut pinv = vec![0usize; n];
        for (k, p) in perm.iter().enumerate() {
            pinv[*p] = k;
        }
        let (mut parent, mut flag, mut lnz) = (vec![usize::MAX; n], vec![usize::MAX; n], vec![0usize; n]);
        for k in 0..n {
            flag[k] = k;
            let kk = perm[k];
            for p in a.ptr[kk]..a.ptr[kk + 1] {
                let mut i = pinv[a.col[p] as usize];
                if i < k {
                    while flag[i] != k {
                        if parent[i] == usize::MAX {
                            parent[i] = k;
                        }
                        lnz[i] += 1;
                        flag[i] = k;
                        i = parent[i];
                    }
                }
            }
        }
        let mut lp = vec![0usize; n + 1];
        for k in 0..n {
            lp[k + 1] = lp[k] + lnz[k];
        }
        let (mut li, mut lx, mut d) = (vec![0u32; lp[n]], vec![0f64; lp[n]], vec![0f64; n]);
        let (mut y, mut pattern) = (vec![0f64; n], vec![0usize; n]);
        lnz.iter_mut().for_each(|x| *x = 0);
        flag.iter_mut().for_each(|x| *x = usize::MAX);
        for k in 0..n {
            y[k] = 0.0;
            let mut top = n;
            flag[k] = k;
            let kk = perm[k];
            for p in a.ptr[kk]..a.ptr[kk + 1] {
                let mut i = pinv[a.col[p] as usize];
                if i <= k {
                    y[i] += a.val[p];
                    let mut len = 0;
                    while flag[i] != k {
                        pattern[len] = i;
                        len += 1;
                        flag[i] = k;
                        i = parent[i];
                    }
                    while len > 0 {
                        top -= 1;
                        len -= 1;
                        pattern[top] = pattern[len];
                    }
                }
            }
            d[k] = y[k];
            y[k] = 0.0;
            for &i in &pattern[top..n] {
                let yi = y[i];
                y[i] = 0.0;
                let p2 = lp[i] + lnz[i];
                for p in lp[i]..p2 {
                    y[li[p] as usize] -= lx[p] * yi;
                }
                let l = yi / d[i];
                d[k] -= l * yi;
                li[p2] = k as u32;
                lx[p2] = l;
                lnz[i] += 1;
            }
            if d[k] <= 0.0 || d[k].is_nan() {
                return Err(perm[k]);
            }
        }
        Ok(Chol { n, perm, lp, li, lx, d })
    }

    pub fn fill(&self) -> usize {
        self.lx.len()
    }

    pub fn solve(&self, b: &[f64]) -> Vec<f64> {
        let n = self.n;
        let mut x: Vec<f64> = (0..n).map(|k| b[self.perm[k]]).collect();
        for j in 0..n {
            let xj = x[j];
            for p in self.lp[j]..self.lp[j + 1] {
                x[self.li[p] as usize] -= self.lx[p] * xj;
            }
        }
        for j in 0..n {
            x[j] /= self.d[j];
        }
        for j in (0..n).rev() {
            let mut s = x[j];
            for p in self.lp[j]..self.lp[j + 1] {
                s -= self.lx[p] * x[self.li[p] as usize];
            }
            x[j] = s;
        }
        let mut out = vec![0f64; n];
        for k in 0..n {
            out[self.perm[k]] = x[k];
        }
        out
    }
}

#[derive(Clone, Debug)]
pub struct Cg {
    pub x: Vec<f64>,
    pub iters: usize,
    pub rel: f64,
}

pub fn pcg(a: &Csr, b: &[f64], x0: &[f64], tol: f64, max_iter: usize) -> Cg {
    let n = a.n;
    let dot = |u: &[f64], v: &[f64]| u.iter().zip(v).map(|(p, q)| p * q).sum::<f64>();
    let inv: Vec<f64> = a.diag().iter().map(|d| if *d != 0.0 { 1.0 / d } else { 1.0 }).collect();
    let mut x = if x0.len() == n { x0.to_vec() } else { vec![0.0; n] };
    let mut r = vec![0.0; n];
    a.mul(&x, &mut r);
    r.iter_mut().zip(b).for_each(|(ri, bi)| *ri = bi - *ri);
    let bn = dot(b, b).sqrt().max(1e-300);
    let mut z: Vec<f64> = r.iter().zip(&inv).map(|(ri, s)| ri * s).collect();
    let mut p = z.clone();
    let mut rz = dot(&r, &z);
    let mut q = vec![0.0; n];
    let mut it = 0;
    let mut rel = dot(&r, &r).sqrt() / bn;
    while it < max_iter && rel > tol {
        a.mul(&p, &mut q);
        let pq = dot(&p, &q);
        if pq <= 0.0 {
            break;
        }
        let al = rz / pq;
        for i in 0..n {
            x[i] += al * p[i];
            r[i] -= al * q[i];
        }
        it += 1;
        rel = dot(&r, &r).sqrt() / bn;
        for i in 0..n {
            z[i] = r[i] * inv[i];
        }
        let rz2 = dot(&r, &z);
        let be = rz2 / rz.max(1e-300);
        rz = rz2;
        for i in 0..n {
            p[i] = z[i] + be * p[i];
        }
    }
    Cg { x, iters: it, rel }
}
