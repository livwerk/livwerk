use engine_core_mesh::sparse::{Chol, Csr, pcg};
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, topo};
use std::collections::BTreeMap;

pub struct Opts {
    pub max_edges: usize,
    pub rings: usize,
    pub flat: bool,
    pub mat: Option<String>,
    pub only: Option<Vec<bool>>,
    pub pick: Option<Vec<usize>>,
    pub dry: bool,
}

pub struct Loop {
    pub edges: usize,
    pub center: V3,
    pub length: f32,
    pub filled: bool,
    pub verts: usize,
    pub tris: usize,
}

pub struct Report {
    pub loops: Vec<Loop>,
    pub nv0: usize,
    pub nt0: usize,
    pub solver: &'static str,
}

pub fn loops(m: &Mesh, class: &[u32]) -> Vec<Vec<(u32, u32)>> {
    let hs = topo::halves(&m.idx, class);
    let mut out: BTreeMap<u32, Vec<(u32, u32, u32)>> = BTreeMap::new();
    let mut i = 0;
    while i < hs.len() {
        let mut j = i + 1;
        while j < hs.len() && hs[j].lo == hs[i].lo && hs[j].hi == hs[i].hi {
            j += 1;
        }
        if j - i == 1 {
            let h = hs[i];
            let tri = m.tri(h.tri as usize);
            let (va, vb) = (tri[h.corner as usize], tri[(h.corner as usize + 1) % 3]);
            out.entry(class[vb]).or_default().push((class[va], vb as u32, h.tri));
        }
        i = j;
    }
    let starts: Vec<u32> = out.keys().copied().collect();
    let mut res = Vec::new();
    for s in starts {
        let mut path: Vec<(u32, u32)> = Vec::new();
        let mut seen: BTreeMap<u32, usize> = BTreeMap::new();
        let mut at = s;
        while let Some(e) = out.get_mut(&at).and_then(|l| l.pop()) {
            seen.insert(at, path.len());
            path.push((e.1, e.2));
            at = e.0;
            if let Some(&k) = seen.get(&at) {
                let lp = path.split_off(k);
                seen.retain(|_, i| *i < k);
                if lp.len() >= 3 {
                    res.push(lp);
                }
            }
        }
    }
    res
}

fn strip(m: &mut Mesh, a: &[u32], b: &[u32], mat: u16) {
    let (p, q) = (a.len(), b.len());
    let (mut i, mut j) = (0, 0);
    while i < p || j < q {
        if j >= q || (i < p && (i + 1) * q <= (j + 1) * p) {
            m.push_tri(a[i % p], a[(i + 1) % p], b[j % q], mat);
            i += 1;
        } else {
            m.push_tri(a[i % p], b[(j + 1) % q], b[j % q], mat);
            j += 1;
        }
    }
}

pub fn fill(m: &mut Mesh, o: &Opts) -> Report {
    let w = topo::weld(&m.pos, 0.0);
    let lps = loops(m, &w.class);
    let mut rep = Report { loops: Vec::new(), nv0: m.nv(), nt0: m.nt(), solver: "" };
    for (li, lp) in lps.iter().enumerate() {
        let n = lp.len();
        let l: Vec<u32> = lp.iter().map(|e| e.0).collect();
        let center = mul(l.iter().fold([0f32; 3], |s, v| add(s, m.pos[*v as usize])), 1.0 / n as f32);
        let length: f32 = (0..n).map(|k| dist(m.pos[l[k] as usize], m.pos[l[(k + 1) % n] as usize])).sum();
        let want = n <= o.max_edges && o.only.as_ref().is_none_or(|s| lp.iter().any(|e| s[e.1 as usize])) && o.pick.as_ref().is_none_or(|p| p.contains(&li));
        if o.dry || !want {
            rep.loops.push(Loop { edges: n, center, length, filled: false, verts: 0, tris: 0 });
            continue;
        }
        let mat = match &o.mat {
            Some(name) => m.mat(name),
            None => m.tri_mat[lp[0].1 as usize],
        };
        let (v0, t0) = (m.nv(), m.nt());
        if n == 3 {
            m.push_tri(l[0], l[1], l[2], mat);
        } else {
            let rings = ((n as f32 / 6.2832 + 0.5) as usize).saturating_sub(1).min(o.rings);
            let hub: Vec<u32> = (0..n).step_by(n.div_ceil(16)).map(|i| l[i]).collect();
            let hw = 1.0 / hub.len() as f32;
            let mut prev = l.clone();
            for k in 1..=rings {
                let t = k as f32 / (rings + 1) as f32;
                let cnt = ((n as f32 * (1.0 - t) + 0.5) as usize).max(4);
                let mut ring = Vec::with_capacity(cnt);
                for j in 0..cnt {
                    let u = j as f32 / cnt as f32 * n as f32;
                    let i0 = (u as usize).min(n - 1);
                    let f = u - i0 as f32;
                    let mut parts = vec![(l[i0], (1.0 - t) * (1.0 - f)), (l[(i0 + 1) % n], (1.0 - t) * f)];
                    parts.extend(hub.iter().map(|h| (*h, t * hw)));
                    ring.push(m.push_mix(&parts));
                }
                strip(m, &prev, &ring, mat);
                prev = ring;
            }
            let parts: Vec<(u32, f32)> = hub.iter().map(|h| (*h, hw)).collect();
            let c = m.push_mix(&parts);
            for j in 0..prev.len() {
                m.push_tri(prev[j], prev[(j + 1) % prev.len()], c, mat);
            }
        }
        rep.loops.push(Loop { edges: n, center, length, filled: true, verts: m.nv() - v0, tris: m.nt() - t0 });
    }
    let nu = m.nv() - rep.nv0;
    if nu > 0 {
        rep.solver = if o.flat { "flat" } else { smooth(m, &w, rep.nv0, rep.nt0) };
        let mut acc = vec![[0f32; 3]; nu];
        for t in rep.nt0..m.nt() {
            let (tri, p) = (m.tri(t), m.tri_pos(t));
            let fnrm = cross(sub(p[1], p[0]), sub(p[2], p[0]));
            for v in tri {
                if v >= rep.nv0 {
                    acc[v - rep.nv0] = add(acc[v - rep.nv0], fnrm);
                }
            }
        }
        for (k, a) in acc.iter().enumerate() {
            m.nrm[rep.nv0 + k] = norm_or(*a, m.nrm[rep.nv0 + k]);
        }
    }
    rep
}

fn smooth(m: &mut Mesh, w: &topo::Weld, nv0: usize, nt0: usize) -> &'static str {
    let nu = m.nv() - nv0;
    let nc = w.n;
    let cls = |v: usize| if v < nv0 { w.class[v] as usize } else { nc + (v - nv0) };
    let mut need = vec![false; nc + nu];
    for t in nt0..m.nt() {
        for v in m.tri(t) {
            need[cls(v)] = true;
        }
    }
    let mut adj: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for t in 0..m.nt() {
        let tri = m.tri(t);
        for k in 0..3 {
            let (a, b) = (cls(tri[k]), cls(tri[(k + 1) % 3]));
            if a != b {
                if need[a] {
                    adj.entry(a).or_default().push(b);
                }
                if need[b] {
                    adj.entry(b).or_default().push(a);
                }
            }
        }
    }
    for l in adj.values_mut() {
        l.sort_unstable();
        l.dedup();
    }
    let pos_of = |c: usize| -> V3 { if c < nc { m.pos[w.rep[c] as usize] } else { m.pos[nv0 + (c - nc)] } };
    let mut trips: Vec<(u32, u32, f64)> = Vec::new();
    let mut rhs = [vec![0f64; nu], vec![0f64; nu], vec![0f64; nu]];
    let empty: Vec<usize> = Vec::new();
    for u in 0..nu {
        let nb = adj.get(&(nc + u)).unwrap_or(&empty);
        let mut row: BTreeMap<usize, f64> = BTreeMap::new();
        let add_row = |j: usize, k: f64, row: &mut BTreeMap<usize, f64>| {
            let nj = adj.get(&j).unwrap_or(&empty);
            *row.entry(j).or_default() += k * nj.len() as f64;
            for x in nj {
                *row.entry(*x).or_default() -= k;
            }
        };
        add_row(nc + u, nb.len() as f64, &mut row);
        for j in nb {
            add_row(*j, -1.0, &mut row);
        }
        for (c, val) in row {
            if c >= nc {
                trips.push((u as u32, (c - nc) as u32, val));
            } else {
                let p = pos_of(c);
                for k in 0..3 {
                    rhs[k][u] -= val * p[k] as f64;
                }
            }
        }
        trips.push((u as u32, u as u32, 1e-9));
    }
    let a = Csr::from_triplets(nu, &trips);
    let chol = if nu <= 60000 { Chol::new(&a).ok() } else { None };
    let x: Vec<Vec<f64>> = (0..3).map(|k| match &chol {
        Some(c) => c.solve(&rhs[k]),
        None => {
            let x0: Vec<f64> = (0..nu).map(|u| m.pos[nv0 + u][k] as f64).collect();
            pcg(&a, &rhs[k], &x0, 1e-9, 20000).x
        }
    }).collect();
    for u in 0..nu {
        let p = [x[0][u] as f32, x[1][u] as f32, x[2][u] as f32];
        if p.iter().all(|c| c.is_finite()) {
            m.pos[nv0 + u] = p;
        }
    }
    if chol.is_some() { "chol" } else { "cg" }
}
