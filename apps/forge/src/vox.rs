use engine_core_mesh::v::*;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::sync::OnceLock;

#[derive(Default)]
pub struct Fast(u64);

impl Hasher for Fast {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, b: &[u8]) {
        for x in b {
            self.write_u64(*x as u64);
        }
    }
    fn write_u32(&mut self, x: u32) {
        self.write_u64(x as u64);
    }
    fn write_u64(&mut self, x: u64) {
        let h = (self.0 ^ x).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        self.0 = h ^ (h >> 29);
    }
}

pub type FastMap<K, V> = HashMap<K, V, BuildHasherDefault<Fast>>;

const EDGE: [[usize; 2]; 12] = [[0, 1], [2, 3], [4, 5], [6, 7], [0, 2], [1, 3], [4, 6], [5, 7], [0, 4], [1, 5], [2, 6], [3, 7]];
const FACE: [([usize; 4], V3); 6] = [([0, 2, 6, 4], [-1.0, 0.0, 0.0]), ([1, 3, 7, 5], [1.0, 0.0, 0.0]), ([0, 1, 5, 4], [0.0, -1.0, 0.0]), ([2, 3, 7, 6], [0.0, 1.0, 0.0]), ([0, 1, 3, 2], [0.0, 0.0, -1.0]), ([4, 5, 7, 6], [0.0, 0.0, 1.0])];

struct Loop {
    edges: Vec<u8>,
    fan: Option<usize>,
}

fn corner(c: usize) -> V3 {
    [(c & 1) as f32, ((c >> 1) & 1) as f32, ((c >> 2) & 1) as f32]
}

fn edge_of(a: usize, b: usize) -> usize {
    EDGE.iter().position(|e| *e == [a.min(b), a.max(b)]).unwrap_or(0)
}

fn mid(e: usize) -> V3 {
    mul(add(corner(EDGE[e][0]), corner(EDGE[e][1])), 0.5)
}

fn case(bits: usize) -> Vec<Loop> {
    let on = |c: usize| bits >> c & 1 == 1;
    let mut next = [usize::MAX; 12];
    for (cs, nf) in FACE {
        for i in 0..4 {
            let (c, p, n) = (cs[i], cs[(i + 3) % 4], cs[(i + 1) % 4]);
            if !on(c) || on(p) {
                continue;
            }
            let mut last = i;
            while on(cs[(last + 1) % 4]) {
                last += 1;
            }
            let _ = n;
            let (e0, e1) = (edge_of(p, c), edge_of(cs[last % 4], cs[(last + 1) % 4]));
            let inner = (i..=last).fold([0.0; 3], |s, k| add(s, corner(cs[k % 4])));
            let inner = mul(inner, 1.0 / (last - i + 1) as f32);
            let g = sub(mul(add(mid(e0), mid(e1)), 0.5), inner);
            let d = cross(g, nf);
            if dot(sub(mid(e1), mid(e0)), d) > 0.0 { next[e0] = e1 } else { next[e1] = e0 }
        }
    }
    let faces = |e: usize| -> Vec<usize> { (0..6).filter(|f| EDGE[e].iter().all(|c| FACE[*f].0.contains(c))).collect() };
    let mut out = Vec::new();
    let mut seen = [false; 12];
    for s in 0..12 {
        if seen[s] || next[s] == usize::MAX {
            continue;
        }
        let (mut l, mut e) = (Vec::new(), s);
        while !seen[e] {
            seen[e] = true;
            l.push(e as u8);
            e = next[e];
        }
        let n = l.len();
        let fan = (0..n).find(|s| (2..n - 1).all(|k| {
            let (a, b) = (faces(l[*s] as usize), faces(l[(s + k) % n] as usize));
            !a.iter().any(|f| b.contains(f))
        }));
        out.push(Loop { edges: l, fan });
    }
    out
}

fn cases() -> &'static Vec<Vec<Loop>> {
    static T: OnceLock<Vec<Vec<Loop>>> = OnceLock::new();
    T.get_or_init(|| (0..256).map(case).collect())
}

#[derive(Default)]
pub struct Piece {
    keys: Vec<u64>,
    pos: Vec<V3>,
    tris: Vec<[u32; 3]>,
}

pub struct Frame {
    pub org: V3,
    pub h: f32,
}

pub fn march(fr: &Frame, lo: [u32; 3], n: [u32; 3], inside: &impl Fn([u32; 3]) -> bool, cross_at: &impl Fn(usize, [u32; 3]) -> f32) -> Piece {
    let table = cases();
    let mut out = Piece::default();
    let mut ids: FastMap<u64, u32> = FastMap::default();
    for k in lo[2]..lo[2] + n[2] {
        for j in lo[1]..lo[1] + n[1] {
            let col = |i: u32| (inside([i, j, k]) as usize) | (inside([i, j + 1, k]) as usize) << 2 | (inside([i, j, k + 1]) as usize) << 4 | (inside([i, j + 1, k + 1]) as usize) << 6;
            let mut prev = col(lo[0]);
            for i in lo[0]..lo[0] + n[0] {
                let now = col(i + 1);
                let bits = prev | now << 1;
                prev = now;
                if bits == 0 || bits == 255 {
                    continue;
                }
                for l in &table[bits] {
                    let mut v = [0u32; 12];
                    for (s, e) in l.edges.iter().enumerate() {
                        let c = EDGE[*e as usize][0];
                        let axis = *e as usize / 4;
                        let at = [i + (c & 1) as u32, j + ((c >> 1) & 1) as u32, k + ((c >> 2) & 1) as u32];
                        let key = at[0] as u64 | (at[1] as u64) << 20 | (at[2] as u64) << 40 | (axis as u64) << 60;
                        v[s] = *ids.entry(key).or_insert_with(|| {
                            let mut p = [at[0] as f32, at[1] as f32, at[2] as f32];
                            p[axis] += cross_at(axis, at).clamp(0.03, 0.97);
                            out.keys.push(key);
                            out.pos.push(madd(fr.org, p, fr.h));
                            out.pos.len() as u32 - 1
                        });
                    }
                    let m = l.edges.len();
                    match l.fan {
                        Some(s) => (1..m - 1).for_each(|q| out.tris.push([v[s], v[(s + q) % m], v[(s + q + 1) % m]])),
                        None => {
                            let c = mul(v[..m].iter().fold([0.0; 3], |s, x| add(s, out.pos[*x as usize])), 1.0 / m as f32);
                            out.keys.push(u64::MAX);
                            out.pos.push(c);
                            let id = out.pos.len() as u32 - 1;
                            (0..m).for_each(|q| out.tris.push([id, v[q], v[(q + 1) % m]]));
                        }
                    }
                }
            }
        }
    }
    out
}

pub fn join(parts: Vec<Piece>) -> (Vec<V3>, Vec<[u32; 3]>) {
    let (nv, nt) = parts.iter().fold((0, 0), |(v, t), p| (v + p.pos.len(), t + p.tris.len()));
    let (mut pos, mut tris) = (Vec::with_capacity(nv), Vec::with_capacity(nt));
    let mut ids: FastMap<u64, u32> = FastMap::default();
    ids.reserve(nv);
    for p in parts {
        let map: Vec<u32> = p.keys.iter().zip(&p.pos).map(|(k, q)| {
            let mut put = || {
                pos.push(*q);
                pos.len() as u32 - 1
            };
            if *k == u64::MAX { put() } else { *ids.entry(*k).or_insert_with(put) }
        }).collect();
        tris.extend(p.tris.iter().map(|t| t.map(|v| map[v as usize])));
    }
    (pos, tris)
}

pub const BLOCK: u32 = 16;
const LEAF: u32 = 4;
const HUGE: u32 = 4;

pub trait Shape: Sync {
    type Ctx: Send + Sync;
    fn whole(&self) -> Self::Ctx;
    fn narrow(&self, from: &Self::Ctx, c: V3, rho: f32, pad: f32) -> Result<Self::Ctx, bool>;
    fn at(&self, x: &Self::Ctx, p: V3) -> f32;
}

pub struct Iso<C> {
    pub pos: Vec<V3>,
    pub tris: Vec<[u32; 3]>,
    pub h: f32,
    org: V3,
    block: FastMap<u64, C>,
    leaf: FastMap<u64, C>,
}

fn block_key(b: [u32; 3]) -> u64 {
    b[0] as u64 | (b[1] as u64) << 20 | (b[2] as u64) << 40
}

impl<C> Iso<C> {
    pub fn ctx(&self, p: V3) -> Option<&C> {
        let at = |n: u32| block_key([0, 1, 2].map(|k| ((p[k] - self.org[k]) / (self.h * n as f32)).max(0.0) as u32));
        self.leaf.get(&at(LEAF)).or_else(|| self.block.get(&at(BLOCK)))
    }
}

struct Made<C> {
    piece: Piece,
    at: u64,
    ctx: C,
    leaves: Vec<(u64, C)>,
}

fn fill<S: Shape>(s: &S, fr: &Frame, b: [u32; 3], x: S::Ctx, at_key: u64) -> Option<Made<S::Ctx>> {
    let n = BLOCK as usize + 1;
    let mut v = vec![f32::NAN; n * n * n];
    let slot = |q: [u32; 3]| (q[2] as usize * n + q[1] as usize) * n + q[0] as usize;
    let half = LEAF as f32 * fr.h * 0.5;
    let side = BLOCK / LEAF;
    let mut leaves = Vec::new();
    let mut flat: Vec<([u32; 3], f32)> = Vec::new();
    let mut mix = 0u8;
    let corners = || (0..(LEAF + 1).pow(3)).map(|k| [k % (LEAF + 1), k / (LEAF + 1) % (LEAF + 1), k / (LEAF + 1) / (LEAF + 1)]);
    for k in 0..side.pow(3) {
        let l = [k % side, k / side % side, k / side / side];
        let o = [0, 1, 2].map(|a| l[a] * LEAF);
        let c = add(madd(fr.org, [0, 1, 2].map(|a| (b[a] + o[a]) as f32), fr.h), [half; 3]);
        match s.narrow(&x, c, half * 1.7321, fr.h * 2.0) {
            Err(inside) => flat.push((o, if inside { -1.0 } else { 1.0 })),
            Ok(y) => {
                for q in corners() {
                    let q = [0, 1, 2].map(|a| o[a] + q[a]);
                    let at = &mut v[slot(q)];
                    if at.is_nan() {
                        *at = s.at(&y, madd(fr.org, [0, 1, 2].map(|a| (b[a] + q[a]) as f32), fr.h));
                        mix |= if *at < 0.0 { 1 } else { 2 };
                    }
                }
                leaves.push((block_key([0, 1, 2].map(|a| b[a] / LEAF + l[a])), y));
            }
        }
    }
    if mix != 3 {
        return None;
    }
    for (o, sign) in flat {
        for q in corners() {
            let at = &mut v[slot([0, 1, 2].map(|a| o[a] + q[a]))];
            if at.is_nan() {
                *at = sign;
            }
        }
    }
    let at = |p: [u32; 3]| v[slot([0, 1, 2].map(|a| p[a] - b[a]))];
    let cut = |axis: usize, p: [u32; 3]| {
        let mut q = p;
        q[axis] += 1;
        let (a, b) = (at(p), at(q));
        a / (a - b)
    };
    Some(Made { piece: march(fr, b, [BLOCK; 3], &|p| at(p) < 0.0, &cut), at: at_key, ctx: x, leaves })
}

pub fn iso<S: Shape>(lo: V3, hi: V3, h: f32, s: &S) -> Iso<S::Ctx> {
    let org = sub(lo, [h * 1.5; 3]);
    let fr = Frame { org, h };
    let nb: [u32; 3] = [0, 1, 2].map(|a| (((hi[a] - lo[a]) / h + 3.0).ceil() as u32).div_ceil(BLOCK).max(1));
    let nh = nb.map(|n| n.div_ceil(HUGE));
    let all = s.whole();
    let half = BLOCK as f32 * h * 0.5;
    let found = crate::par::rows(nh[0] * nh[1] * nh[2], &|i| {
        let g = [i % nh[0], i / nh[0] % nh[1], i / nh[0] / nh[1]];
        let mut out = Vec::new();
        let mid = add(madd(org, g.map(|x| (x * HUGE * BLOCK) as f32), h), [half * HUGE as f32; 3]);
        let Ok(x) = s.narrow(&all, mid, half * HUGE as f32 * 1.7321, h * 2.0) else { return out };
        for k in 0..HUGE.pow(3) {
            let b = [g[0] * HUGE + k % HUGE, g[1] * HUGE + k / HUGE % HUGE, g[2] * HUGE + k / HUGE / HUGE];
            if (0..3).any(|a| b[a] >= nb[a]) {
                continue;
            }
            let c = add(madd(org, b.map(|x| (x * BLOCK) as f32), h), [half; 3]);
            if let Ok(y) = s.narrow(&x, c, half * 1.7321, h * 2.0) {
                out.push((b, std::sync::Mutex::new(Some(y))));
            }
        }
        out
    });
    let mut todo: Vec<_> = found.into_iter().flatten().collect();
    todo.sort_by_key(|(b, _)| (b[2], b[1], b[0]));
    let done = crate::par::rows(todo.len() as u32, &|i| {
        let (b, x) = &todo[i as usize];
        let x = x.lock().ok().and_then(|mut x| x.take())?;
        fill(s, &fr, b.map(|x| x * BLOCK), x, block_key(*b))
    });
    let (mut block, mut leaf): (FastMap<u64, S::Ctx>, FastMap<u64, S::Ctx>) = Default::default();
    let parts: Vec<Piece> = done.into_iter().flatten().map(|m| {
        block.insert(m.at, m.ctx);
        leaf.extend(m.leaves);
        m.piece
    }).collect();
    let (pos, tris) = join(parts);
    Iso { pos, tris, h, org, block, leaf }
}

pub fn neighbors(nv: usize, tris: &[[u32; 3]]) -> (Vec<u32>, Vec<u32>) {
    let mut start = vec![0u32; nv + 1];
    for t in tris {
        for v in t {
            start[*v as usize + 1] += 1;
        }
    }
    for v in 0..nv {
        start[v + 1] += start[v];
    }
    let mut fill = start.clone();
    let mut nb = vec![0u32; tris.len() * 3];
    for t in tris {
        for k in 0..3 {
            let v = t[k] as usize;
            nb[fill[v] as usize] = t[(k + 1) % 3];
            fill[v] += 1;
        }
    }
    (start, nb)
}

pub fn settle<S: Shape>(s: &mut Iso<S::Ctx>, rounds: u32, shape: &S) {
    let (start, nb) = neighbors(s.pos.len(), &s.tris);
    let e = s.h * 0.25;
    let chunk = 8192usize;
    for _ in 0..rounds {
        let (pos, it) = (&s.pos, &*s);
        let done = crate::par::rows(pos.len().div_ceil(chunk) as u32, &|r| {
            (r as usize * chunk..((r as usize + 1) * chunk).min(pos.len())).map(|v| {
                let l = &nb[start[v] as usize..start[v + 1] as usize];
                let mut p = pos[v];
                if !l.is_empty() {
                    let c = mul(l.iter().fold([0.0; 3], |s, x| add(s, pos[*x as usize])), 1.0 / l.len() as f32);
                    p = lerp(p, c, 0.6);
                }
                let Some(x) = it.ctx(p) else { return pos[v] };
                let f = |q: V3| shape.at(x, q);
                let g = [0, 1, 2].map(|k| {
                    let (mut a, mut b) = (p, p);
                    (a[k], b[k]) = (p[k] - e, p[k] + e);
                    (f(b) - f(a)) / (2.0 * e)
                });
                let g2 = dot(g, g);
                if g2 > 1e-4 { let d = (f(p) / g2).clamp(-it.h, it.h); madd(p, g, -d) } else { p }
            }).collect::<Vec<_>>()
        });
        s.pos = done.into_iter().flatten().collect();
    }
}
