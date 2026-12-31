use crate::vox::{self, Frame};
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, topo};

pub struct Opts {
    pub h: f32,
    pub floor: Option<f32>,
    pub fill: bool,
    pub drop: f32,
    pub thicken: u32,
}

pub struct Out {
    pub pos: Vec<V3>,
    pub tris: Vec<[u32; 3]>,
    pub cavities: usize,
    pub dropped: usize,
    pub parts: usize,
    pub votes_split: f32,
}

pub fn solid_soup(m: &Mesh, thin: f32, out: &mut Vec<[V3; 3]>) -> usize {
    let w = topo::weld(&m.pos, 1e-6);
    let hs = topo::halves(&m.idx, &w.class);
    let (comp, n) = topo::components(&m.idx, &w.class, w.n);
    let mut open = vec![false; n];
    let mut i = 0;
    while i < hs.len() {
        let mut j = i + 1;
        while j < hs.len() && hs[j].lo == hs[i].lo && hs[j].hi == hs[i].hi {
            j += 1;
        }
        if (j - i) % 2 == 1 {
            open[comp[hs[i].tri as usize] as usize] = true;
        }
        i = j;
    }
    let mut vol = vec![0f64; n];
    for t in 0..m.nt() {
        let [a, b, c] = m.tri_pos(t).map(|p| p.map(|x| x as f64));
        vol[comp[t] as usize] += a[0] * (b[1] * c[2] - b[2] * c[1]) + a[1] * (b[2] * c[0] - b[0] * c[2]) + a[2] * (b[0] * c[1] - b[1] * c[0]);
    }
    for t in 0..m.nt() {
        if !open[comp[t] as usize] {
            let [a, b, c] = m.tri_pos(t);
            out.push(if vol[comp[t] as usize] < 0.0 { [a, c, b] } else { [a, b, c] });
        }
    }
    let count = open.iter().filter(|x| **x).count();
    if count > 0 {
        let mut s = m.clone();
        s.keep_tris(&(0..m.nt()).map(|t| open[comp[t] as usize]).collect::<Vec<_>>());
        crate::shell::solidify(&mut s, thin, 40.0);
        out.extend((0..s.nt()).map(|t| s.tri_pos(t)));
    }
    count
}

struct Bits(Vec<u64>);

impl Bits {
    fn new(n: usize) -> Bits {
        Bits(vec![0; n.div_ceil(64)])
    }
    #[inline]
    fn get(&self, i: usize) -> bool {
        self.0[i >> 6] >> (i & 63) & 1 == 1
    }
    #[inline]
    fn set(&mut self, i: usize) {
        self.0[i >> 6] |= 1 << (i & 63);
    }
}

struct Axis {
    start: Vec<u32>,
    cuts: Vec<(u32, f32)>,
    runs: Vec<(u32, u32, u32)>,
}

fn scan(soup: &[[V3; 3]], org: V3, h: f32, n: [usize; 3], a: usize) -> Axis {
    let (u, v) = ((a + 1) % 3, (a + 2) % 3);
    const BAND: usize = 16;
    let nb = n[v].div_ceil(BAND);
    let g = |p: V3, k: usize| ((p[k] - org[k]) / h) as f64;
    let mut bands: Vec<Vec<u32>> = vec![Vec::new(); nb];
    for (i, t) in soup.iter().enumerate() {
        let (lo, hi) = (t.iter().map(|p| g(*p, v)).fold(f64::MAX, f64::min), t.iter().map(|p| g(*p, v)).fold(f64::MIN, f64::max));
        let (b0, b1) = (lo.ceil().max(0.0) as usize, hi.floor().max(-1.0));
        if b1 < b0 as f64 {
            continue;
        }
        for b in b0 / BAND..=(b1 as usize).min(n[v] - 1) / BAND {
            bands[b].push(i as u32);
        }
    }
    let done = crate::par::rows(nb as u32, &|b| {
        let (v0, v1) = (b as usize * BAND, ((b as usize + 1) * BAND).min(n[v]));
        let mut hits: Vec<(u32, f32, i8)> = Vec::new();
        for i in &bands[b as usize] {
            let t = soup[*i as usize];
            let p = t.map(|q| [g(q, u), g(q, v), g(q, a)]);
            let area = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0]);
            if area == 0.0 {
                continue;
            }
            let sign: i8 = if area > 0.0 { -1 } else { 1 };
            let r = |k: usize, lo: usize, hi: usize| -> (usize, usize) {
                let (l, h) = (p.iter().map(|q| q[k]).fold(f64::MAX, f64::min), p.iter().map(|q| q[k]).fold(f64::MIN, f64::max));
                ((l.ceil().max(lo as f64)) as usize, ((h.floor() + 1.0).max(0.0) as usize).min(hi))
            };
            let ((x0, x1), (y0, y1)) = (r(0, 0, n[u]), r(1, v0, v1));
            for y in y0..y1 {
                for x in x0..x1 {
                    let q = [x as f64, y as f64];
                    let e = |i: usize, j: usize| -> f64 {
                        let (s, t, f) = if (p[i][0], p[i][1], p[i][2]) < (p[j][0], p[j][1], p[j][2]) { (p[i], p[j], 1.0) } else { (p[j], p[i], -1.0) };
                        let c = (t[0] - s[0]) * (q[1] - s[1]) - (t[1] - s[1]) * (q[0] - s[0]);
                        f * if c == 0.0 { 1e-300 } else { c }
                    };
                    let (e0, e1, e2) = (e(1, 2), e(2, 0), e(0, 1));
                    if (e0 > 0.0) != (e1 > 0.0) || (e1 > 0.0) != (e2 > 0.0) {
                        continue;
                    }
                    let z = (e0 * p[0][2] + e1 * p[1][2] + e2 * p[2][2]) / (e0 + e1 + e2);
                    hits.push(((y * n[u] + x) as u32, z as f32, sign));
                }
            }
        }
        hits.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(b.2.cmp(&a.2)));
        let (mut cuts, mut runs, mut ends) = (Vec::new(), Vec::new(), Vec::new());
        let mut i = 0;
        for col in v0 * n[u]..v1 * n[u] {
            let mut sum = 0i32;
            let mut from: Option<f32> = None;
            while i < hits.len() && hits[i].0 as usize == col {
                let was = sum > 0;
                sum += hits[i].2 as i32;
                let z = hits[i].1;
                if !was && sum > 0 {
                    from = Some(z);
                } else if was && sum <= 0
                    && let Some(z0) = from.take()
                {
                    let (k0, k1) = (z0.ceil().max(0.0) as u32, z.floor().max(-1.0));
                    if k1 >= k0 as f32 && (k1 as usize) < n[a] {
                        let k1 = k1 as u32;
                        runs.push((col as u32, k0, k1));
                        cuts.push((k0.saturating_sub(1), z0 - k0 as f32 + 1.0));
                        cuts.push((k1, z - k1 as f32));
                    }
                }
                i += 1;
            }
            ends.push(cuts.len() as u32);
        }
        (cuts, runs, ends)
    });
    let mut out = Axis { start: vec![0], cuts: Vec::new(), runs: Vec::new() };
    for (c, r, e) in done {
        let base = out.cuts.len() as u32;
        out.start.extend(e.into_iter().map(|x| x + base));
        out.cuts.extend(c);
        out.runs.extend(r);
    }
    out
}

fn grow(s: &Bits, n: [usize; 3]) -> Bits {
    let (w, row, slice) = (n[0] / 64, n[0] / 64, n[0] / 64 * n[1]);
    let mut out = Bits(s.0.clone());
    for (i, x) in s.0.iter().enumerate().filter(|(_, x)| **x != 0) {
        out.0[i] |= x << 1 | x >> 1;
        if x >> 63 == 1 && (i + 1) % w != 0 { out.0[i + 1] |= 1 }
        if x & 1 == 1 && i % w != 0 { out.0[i - 1] |= 1 << 63 }
        for d in [row, slice] {
            if i >= d { out.0[i - d] |= x }
            if i + d < s.0.len() { out.0[i + d] |= x }
        }
    }
    out
}

fn smear(open: u64, s: u64) -> u64 {
    let (mut p, mut g) = (open, s & open);
    for k in [1, 2, 4, 8, 16, 32] {
        g |= p & (g << k);
        p &= p << k;
    }
    p = open;
    for k in [1, 2, 4, 8, 16, 32] {
        g |= p & (g >> k);
        p &= p >> k;
    }
    g
}

fn outside(solid: &Bits, n: [usize; 3]) -> Bits {
    let (w, ny) = (n[0] / 64, n[1]);
    let mut seen = Bits::new(n[0] * n[1] * n[2]);
    seen.0[0] = 1;
    loop {
        let mut changed = false;
        for back in [false, true] {
            for q in 0..ny * n[2] {
                let r = if back { ny * n[2] - 1 - q } else { q };
                let (y, z) = (r % ny, r / ny);
                let near = if back { [(y + 1 < ny).then_some(r + 1), (z + 1 < n[2]).then_some(r + ny)] } else { [(y > 0).then(|| r - 1), (z > 0).then(|| r - ny)] };
                let before = changed;
                for i in 0..w {
                    let (open, was) = (!solid.0[r * w + i], seen.0[r * w + i]);
                    let mut s = near.iter().flatten().fold(was, |s, o| s | seen.0[o * w + i]);
                    if i > 0 {
                        s |= seen.0[r * w + i - 1] >> 63;
                    }
                    let s = smear(open, s);
                    if s != was {
                        seen.0[r * w + i] = s;
                        changed = true;
                    }
                }
                if changed || before {
                    for i in (0..w.saturating_sub(1)).rev() {
                        let s = smear(!solid.0[r * w + i], seen.0[r * w + i] | seen.0[r * w + i + 1] << 63);
                        if s != seen.0[r * w + i] {
                            seen.0[r * w + i] = s;
                            changed = true;
                        }
                    }
                }
            }
        }
        if !changed {
            return seen;
        }
    }
}

pub fn ease(pos: &mut [V3], tris: &[[u32; 3]], times: usize, most: f32, free: &dyn Fn(V3) -> bool) {
    let was = pos.to_vec();
    let free: Vec<bool> = pos.iter().map(|p| free(*p)).collect();
    for _ in 0..times {
        let mut sum = vec![([0.0f32; 3], 0.0f32); pos.len()];
        for t in tris {
            for k in 0..3 {
                let (a, b) = (t[k] as usize, t[(k + 1) % 3]);
                sum[a] = (add(sum[a].0, sub(pos[b as usize], was[a])), sum[a].1 + 1.0);
            }
        }
        for i in (0..pos.len()).filter(|i| free[*i] && sum[*i].1 > 0.0) {
            let to = mul(sum[i].0, 1.0 / sum[i].1);
            let d = lerp(sub(pos[i], was[i]), to, 0.6);
            pos[i] = add(was[i], d.map(|x| x.clamp(-most, most)));
        }
    }
}

pub fn fuse(soup: &[[V3; 3]], o: &Opts) -> Out {
    let h = o.h;
    let (mut lo, hi) = soup.iter().flatten().fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| (vmin(l, *p), vmax(h, *p)));
    if let Some(y) = o.floor {
        lo[1] = lo[1].max(y);
    }
    let more = o.thicken as f32 * h;
    let org = [lo[0] - h * 2.317 - more, lo[1] - h * 2.291 - more, lo[2] - h * 2.343 - more];
    let mut n: [usize; 3] = [0, 1, 2].map(|k| ((hi[k] - org[k]) / h) as usize + 4 + o.thicken as usize);
    n[0] = n[0].div_ceil(64) * 64;
    let total = n[0] * n[1] * n[2];
    let step = [1usize, n[0], n[0] * n[1]];
    let axes: Vec<Axis> = (0..3).map(|a| scan(soup, org, h, n, a)).collect();
    let (mut one, mut two, mut three) = (Bits::new(total), Bits::new(total), Bits::new(total));
    for (a, ax) in axes.iter().enumerate() {
        let (u, v) = ((a + 1) % 3, (a + 2) % 3);
        for &(col, k0, k1) in &ax.runs {
            let base = (col as usize % n[u]) * step[u] + (col as usize / n[u]) * step[v];
            for k in k0..=k1 {
                let i = base + k as usize * step[a];
                if two.get(i) { three.set(i) } else if one.get(i) { two.set(i) } else { one.set(i) }
            }
        }
    }
    let count = |b: &Bits| b.0.iter().map(|x| x.count_ones() as usize).sum::<usize>();
    let votes_split = 1.0 - count(&three) as f32 / count(&one).max(1) as f32;
    let floor_k = o.floor.map(|y| (y - org[1]) / h);
    let mut solid = two;
    for _ in 0..o.thicken {
        solid = grow(&solid, n);
    }
    if let Some(f) = floor_k {
        for k in 0..=(f.max(0.0) as usize).min(n[1] - 1) {
            for z in 0..n[2] {
                for x in 0..n[0] {
                    let i = x + k * step[1] + z * step[2];
                    solid.0[i >> 6] &= !(1 << (i & 63));
                }
            }
        }
    }
    drop((one, three));
    let mut cavities = 0;
    if o.fill {
        let seen = outside(&solid, n);
        for (s, v) in solid.0.iter_mut().zip(&seen.0) {
            let add = !*s & !*v;
            cavities += add.count_ones() as usize;
            *s |= add;
        }
    }
    let fr = Frame { org, h };
    let inside = |p: [u32; 3]| {
        let i = p[0] as usize + p[1] as usize * step[1] + p[2] as usize * step[2];
        i < total && p[0] < n[0] as u32 && p[1] < n[1] as u32 && solid.get(i)
    };
    let cut = |a: usize, p: [u32; 3]| {
        if let Some(f) = floor_k.filter(|_| a == 1)
            && f >= p[1] as f32 && f <= p[1] as f32 + 1.0
        {
            return f - p[1] as f32;
        }
        if o.thicken > 0 {
            return 0.5;
        }
        let ax = &axes[a];
        let (u, v) = ((a + 1) % 3, (a + 2) % 3);
        let col = p[v] as usize * n[u] + p[u] as usize;
        let l = &ax.cuts[ax.start[col] as usize..ax.start[col + 1] as usize];
        l.iter().find(|c| c.0 == p[a]).map_or(0.5, |c| c.1)
    };
    const SLAB: usize = 8;
    let slabs = (n[2] - 1).div_ceil(SLAB);
    let parts = crate::par::rows(slabs as u32, &|s| {
        let z = s as usize * SLAB;
        vox::march(&fr, [0, 0, z as u32], [n[0] as u32 - 1, n[1] as u32 - 1, SLAB.min(n[2] - 1 - z) as u32], &inside, &cut)
    });
    let (mut pos, mut tris) = vox::join(parts);
    let idx: Vec<u32> = tris.iter().flatten().copied().collect();
    let class: Vec<u32> = (0..pos.len() as u32).collect();
    let (comp, nc) = topo::components(&idx, &class, pos.len());
    let mut vol = vec![0f64; nc];
    for (t, tri) in tris.iter().enumerate() {
        let [a, b, c] = tri.map(|v| sub(pos[v as usize], org).map(|x| x as f64));
        vol[comp[t] as usize] += (a[0] * (b[1] * c[2] - b[2] * c[1]) + a[1] * (b[2] * c[0] - b[0] * c[2]) + a[2] * (b[0] * c[1] - b[1] * c[0])) / 6.0;
    }
    let most = vol.iter().copied().fold(0f64, f64::max);
    let keep: Vec<bool> = vol.iter().map(|v| *v < 0.0 || *v >= most * o.drop as f64).collect();
    let mut k = 0;
    tris.retain(|_| {
        k += 1;
        keep[comp[k - 1] as usize]
    });
    if o.thicken > 0 {
        ease(&mut pos, &tris, 2, h * 0.48, &|p| floor_k.is_none_or(|_| p[1] > o.floor.unwrap_or(0.0) + h * 0.02));
    }
    Out { pos, tris, cavities, dropped: keep.iter().filter(|k| !**k).count(), parts: vol.iter().zip(&keep).filter(|(v, k)| **k && **v > 0.0).count(), votes_split }
}
