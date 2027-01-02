use crate::ray::Bvh;
use crate::rt_feat::Segs;
use engine_core_mesh::v::*;
use std::collections::HashMap;

pub struct Surf<'a> {
    pub bvh: &'a Bvh,
    pub segs: &'a Segs,
    pub reach: f32,
    pub seg_reach: f32,
}

impl Surf<'_> {
    pub fn snap(&self, p: V3, kind: u8) -> V3 {
        match kind {
            2 => p,
            1 => match self.segs.nearest(p, self.seg_reach) {
                Some((q, _)) => q,
                None => self.face(p),
            },
            _ => self.face(p),
        }
    }
    fn face(&self, p: V3) -> V3 {
        self.bvh.nearest(p, self.reach).map(|x| x.1).unwrap_or(p)
    }
    fn on_crease(&self, m: V3, a: V3, b: V3) -> bool {
        !self.segs.is_empty() && self.segs.nearest(m, dist(a, b) * 0.25 + 1e-7).is_some()
    }
}

pub struct QMesh {
    pub pos: Vec<V3>,
    pub kind: Vec<u8>,
    pub quads: Vec<[u32; 4]>,
}

pub fn from_polys(pos: &[V3], kind: &[u8], polys: &[Vec<u32>]) -> QMesh {
    let quads = polys.iter().filter(|f| f.len() == 3 || f.len() == 4).map(|f| [f[0], f[1], f[2], f.get(3).copied().unwrap_or(u32::MAX)]).collect();
    QMesh { pos: pos.to_vec(), kind: kind.to_vec(), quads }
}

pub fn split(pos: &[V3], kind: &[u8], polys: &[Vec<u32>], surf: &Surf) -> QMesh {
    let (mut p, mut k) = (pos.to_vec(), kind.to_vec());
    let mut mid: HashMap<(u32, u32), u32> = HashMap::new();
    let mut quads: Vec<[u32; 4]> = Vec::with_capacity(polys.len() * 4);
    for f in polys {
        let n = f.len();
        let mut e = Vec::with_capacity(n);
        for i in 0..n {
            let (a, b) = (f[i], f[(i + 1) % n]);
            let id = *mid.entry((a.min(b), a.max(b))).or_insert_with(|| {
                let m = mul(add(p[a as usize], p[b as usize]), 0.5);
                let kk = if k[a as usize] > 0 && k[b as usize] > 0 && surf.on_crease(m, p[a as usize], p[b as usize]) { 1 } else { 0 };
                p.push(surf.snap(m, kk));
                k.push(kk);
                (p.len() - 1) as u32
            });
            e.push(id);
        }
        let c = mul(f.iter().fold([0f32; 3], |s, v| add(s, p[*v as usize])), 1.0 / n as f32);
        p.push(surf.snap(c, 0));
        k.push(0);
        let ci = (p.len() - 1) as u32;
        for i in 0..n {
            quads.push([f[i], e[i], ci, e[(i + n - 1) % n]]);
        }
    }
    QMesh { pos: p, kind: k, quads }
}

fn neighbors(q: &QMesh) -> Vec<Vec<u32>> {
    let mut nb: Vec<Vec<u32>> = vec![Vec::new(); q.pos.len()];
    for f in &q.quads {
        let k = if f[3] == u32::MAX { 3 } else { 4 };
        for i in 0..k {
            let (a, b) = (f[i], f[(i + 1) % k]);
            if !nb[a as usize].contains(&b) {
                nb[a as usize].push(b);
            }
            if !nb[b as usize].contains(&a) {
                nb[b as usize].push(a);
            }
        }
    }
    nb
}

pub fn unstack(q: &mut QMesh, surf: &Surf) -> usize {
    let key: Vec<[u32; 3]> = q.pos.iter().map(|p| p.map(|x| x.to_bits())).collect();
    let mut order: Vec<u32> = (0..q.pos.len() as u32).collect();
    order.sort_by_key(|v| (key[*v as usize], *v));
    let nb = neighbors(q);
    let mut moved = 0;
    for w in order.windows(2) {
        let v = w[1] as usize;
        if key[w[0] as usize] != key[v] || nb[v].is_empty() {
            continue;
        }
        let avg = mul(nb[v].iter().fold([0f32; 3], |s, u| add(s, q.pos[*u as usize])), 1.0 / nb[v].len() as f32);
        q.kind[v] = 0;
        q.pos[v] = surf.face(lerp(q.pos[v], avg, 0.5));
        moved += 1;
    }
    moved
}

pub fn relax(q: &mut QMesh, surf: &Surf, iters: u32) {
    let n = q.pos.len();
    let mut nb = neighbors(q);
    for v in 0..n {
        if q.kind[v] == 1 {
            let pv = q.pos[v];
            let keep: Vec<u32> = nb[v].iter().copied().filter(|w| q.kind[*w as usize] > 0 && surf.on_crease(mul(add(pv, q.pos[*w as usize]), 0.5), pv, q.pos[*w as usize])).collect();
            nb[v] = keep;
        }
    }
    for _ in 0..iters {
        let cur = &q.pos;
        let next: Vec<V3> = crate::par::rows(n as u32, &|v| {
            let v = v as usize;
            if q.kind[v] == 2 || nb[v].is_empty() {
                return cur[v];
            }
            let avg = mul(nb[v].iter().fold([0f32; 3], |s, w| add(s, cur[*w as usize])), 1.0 / nb[v].len() as f32);
            surf.snap(lerp(cur[v], avg, 0.5), q.kind[v])
        });
        q.pos = next;
    }
}
