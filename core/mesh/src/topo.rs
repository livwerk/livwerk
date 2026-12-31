use crate::v::*;
use engine_core_base::fm;

pub struct Weld {
    pub class: Vec<u32>,
    pub n: usize,
    pub rep: Vec<u32>,
}

struct Uf(Vec<u32>);
impl Uf {
    fn find(&mut self, mut a: u32) -> u32 {
        while self.0[a as usize] != a {
            self.0[a as usize] = self.0[self.0[a as usize] as usize];
            a = self.0[a as usize];
        }
        a
    }
    fn union(&mut self, a: u32, b: u32) {
        let (a, b) = (self.find(a), self.find(b));
        if a < b {
            self.0[b as usize] = a;
        } else if b < a {
            self.0[a as usize] = b;
        }
    }
    fn finish(mut self) -> (Vec<u32>, usize, Vec<u32>) {
        let n = self.0.len();
        let (mut id, mut rep) = (vec![u32::MAX; n], Vec::new());
        let mut class = vec![0u32; n];
        for i in 0..n as u32 {
            let r = self.find(i) as usize;
            if id[r] == u32::MAX {
                id[r] = rep.len() as u32;
                rep.push(r as u32);
            }
            class[i as usize] = id[r];
        }
        let k = rep.len();
        (class, k, rep)
    }
}

pub fn weld(pos: &[V3], tol: f32) -> Weld {
    let n = pos.len();
    let mut uf = Uf((0..n as u32).collect());
    let cell = |p: V3| -> [i64; 3] {
        if tol > 0.0 {
            [0, 1, 2].map(|k| fm::floorf(p[k] / tol) as i64)
        } else {
            [0, 1, 2].map(|k| (p[k] + 0.0).to_bits() as i64)
        }
    };
    let keys: Vec<[i64; 3]> = pos.iter().map(|p| cell(*p)).collect();
    let mut order: Vec<u32> = (0..n as u32).collect();
    order.sort_by_key(|i| (keys[*i as usize], *i));
    if tol <= 0.0 {
        for w in order.windows(2) {
            if keys[w[0] as usize] == keys[w[1] as usize] {
                uf.union(w[0], w[1]);
            }
        }
    } else {
        let sorted: Vec<[i64; 3]> = order.iter().map(|i| keys[*i as usize]).collect();
        let tol2 = tol * tol;
        for &i in &order {
            let k = keys[i as usize];
            for dx in -1..=1i64 {
                for dy in -1..=1i64 {
                    for dz in -1..=1i64 {
                        let q = [k[0] + dx, k[1] + dy, k[2] + dz];
                        let mut at = sorted.partition_point(|s| *s < q);
                        while at < n && sorted[at] == q {
                            let j = order[at];
                            let d = sub(pos[i as usize], pos[j as usize]);
                            if j < i && dot(d, d) <= tol2 {
                                uf.union(i, j);
                            }
                            at += 1;
                        }
                    }
                }
            }
        }
    }
    let (class, n, rep) = uf.finish();
    Weld { class, n, rep }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Half {
    pub lo: u32,
    pub hi: u32,
    pub tri: u32,
    pub corner: u8,
    pub fwd: bool,
}

pub fn halves(idx: &[u32], class: &[u32]) -> Vec<Half> {
    let mut out = Vec::with_capacity(idx.len());
    for (t, tri) in idx.chunks_exact(3).enumerate() {
        for k in 0..3 {
            let (a, b) = (class[tri[k] as usize], class[tri[(k + 1) % 3] as usize]);
            if a != b {
                out.push(Half { lo: a.min(b), hi: a.max(b), tri: t as u32, corner: k as u8, fwd: a < b });
            }
        }
    }
    out.sort();
    out
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EdgeStats {
    pub edges: usize,
    pub boundary: usize,
    pub nonmanifold: usize,
    pub flipped: usize,
}

pub fn edge_stats(h: &[Half]) -> EdgeStats {
    let mut s = EdgeStats::default();
    let mut i = 0;
    while i < h.len() {
        let mut j = i + 1;
        while j < h.len() && h[j].lo == h[i].lo && h[j].hi == h[i].hi {
            j += 1;
        }
        s.edges += 1;
        match j - i {
            1 => s.boundary += 1,
            2 => {
                if h[i].fwd == h[i + 1].fwd {
                    s.flipped += 1;
                }
            }
            _ => s.nonmanifold += 1,
        }
        i = j;
    }
    s
}

pub fn neighbors(nt: usize, h: &[Half]) -> Vec<[u32; 3]> {
    let mut out = vec![[u32::MAX; 3]; nt];
    let mut i = 0;
    while i < h.len() {
        let mut j = i + 1;
        while j < h.len() && h[j].lo == h[i].lo && h[j].hi == h[i].hi {
            j += 1;
        }
        if j - i == 2 {
            out[h[i].tri as usize][h[i].corner as usize] = h[i + 1].tri;
            out[h[i + 1].tri as usize][h[i + 1].corner as usize] = h[i].tri;
        }
        i = j;
    }
    out
}

pub fn components(idx: &[u32], class: &[u32], classes: usize) -> (Vec<u32>, usize) {
    let nt = idx.len() / 3;
    let mut uf = Uf((0..nt as u32).collect());
    let mut first = vec![u32::MAX; classes];
    for (t, tri) in idx.chunks_exact(3).enumerate() {
        for v in tri {
            let c = class[*v as usize] as usize;
            if first[c] == u32::MAX {
                first[c] = t as u32;
            } else {
                uf.union(first[c], t as u32);
            }
        }
    }
    let (comp, n, _) = uf.finish();
    (comp, n)
}

pub struct Fans {
    pub start: Vec<u32>,
    pub corners: Vec<u32>,
}

pub fn fans(idx: &[u32], class: &[u32], classes: usize) -> Fans {
    let mut start = vec![0u32; classes + 1];
    for v in idx {
        start[class[*v as usize] as usize + 1] += 1;
    }
    for c in 0..classes {
        start[c + 1] += start[c];
    }
    let mut fill = start.clone();
    let mut corners = vec![0u32; idx.len()];
    for (k, v) in idx.iter().enumerate() {
        let c = class[*v as usize] as usize;
        corners[fill[c] as usize] = k as u32;
        fill[c] += 1;
    }
    Fans { start, corners }
}
