use crate::chan::Attr;
use crate::mesh::Mesh;
use crate::normals;
use crate::topo;
use crate::v::*;
use engine_core_base::fm;
use std::collections::BTreeMap;

pub fn group_attr(name: &str) -> String {
    format!("_SEL_{name}")
}

pub fn grow(m: &Mesh, sel: &mut [bool], rings: u32) {
    if rings == 0 {
        return;
    }
    let w = topo::weld(&m.pos, 0.0);
    for _ in 0..rings {
        let mut hit = vec![false; w.n];
        for t in (0..m.nt()).filter(|t| sel[*t]) {
            for v in m.tri(t) {
                hit[w.class[v] as usize] = true;
            }
        }
        for t in 0..m.nt() {
            if !sel[t] && m.tri(t).iter().any(|v| hit[w.class[*v] as usize]) {
                sel[t] = true;
            }
        }
    }
}

pub fn shrink(m: &Mesh, sel: &mut [bool], rings: u32) {
    let mut inv: Vec<bool> = sel.iter().map(|s| !s).collect();
    grow(m, &mut inv, rings);
    for (s, i) in sel.iter_mut().zip(inv) {
        *s = !i;
    }
}

pub fn parts(m: &Mesh) -> (Vec<u32>, usize) {
    let w = topo::weld(&m.pos, 0.0);
    let (comp, n) = topo::components(&m.idx, &w.class, w.n);
    let mut area = vec![0f64; n];
    for t in 0..m.nt() {
        area[comp[t] as usize] += len(m.face_normal(t)) as f64;
    }
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|a, b| area[*b].total_cmp(&area[*a]).then(a.cmp(b)));
    let mut rank = vec![0u32; n];
    for (r, c) in order.iter().enumerate() {
        rank[*c] = r as u32;
    }
    (comp.iter().map(|c| rank[*c as usize]).collect(), n)
}

pub fn weights(m: &Mesh, sel: &[bool], soft: f32) -> Vec<f32> {
    let w = topo::weld(&m.pos, 0.0);
    let mut cw = vec![0f32; w.n];
    for t in (0..m.nt()).filter(|t| sel[*t]) {
        for v in m.tri(t) {
            cw[w.class[v] as usize] = 1.0;
        }
    }
    if soft > 0.0 && soft.is_finite() {
        let at = |c: usize| m.pos[w.rep[c] as usize];
        let cell = |p: V3| [0, 1, 2].map(|k| fm::floorf(p[k] / soft) as i64);
        let mut grid: BTreeMap<[i64; 3], Vec<u32>> = BTreeMap::new();
        for c in (0..w.n).filter(|c| cw[*c] == 1.0) {
            grid.entry(cell(at(c))).or_default().push(c as u32);
        }
        let near: Vec<f32> = (0..w.n).map(|c| {
            if cw[c] == 1.0 {
                return 1.0;
            }
            let (p, k) = (at(c), cell(at(c)));
            let mut best = f32::MAX;
            for d in 0..27i64 {
                if let Some(l) = grid.get(&[k[0] + d % 3 - 1, k[1] + d / 3 % 3 - 1, k[2] + d / 9 - 1]) {
                    for q in l {
                        let s = sub(p, at(*q as usize));
                        best = fm::minf(best, dot(s, s));
                    }
                }
            }
            if best >= soft * soft {
                return 0.0;
            }
            let t = fm::sqrtf(best) / soft;
            1.0 - t * t * (3.0 - 2.0 * t)
        }).collect();
        cw = near;
    }
    (0..m.nv()).map(|v| cw[w.class[v] as usize]).collect()
}

pub fn blend(m: &mut Mesh, moved: &[V3], w: &[f32]) {
    for v in 0..m.nv() {
        if w[v] >= 1.0 {
            m.pos[v] = moved[v];
        } else if w[v] > 0.0 {
            m.pos[v] = lerp(m.pos[v], moved[v], w[v]);
        }
    }
}

pub fn touched(m: &Mesh, w: &[f32]) -> Vec<bool> {
    let mut t: Vec<bool> = (0..m.nt()).map(|t| m.tri(t).iter().any(|v| w[*v] > 0.0)).collect();
    grow(m, &mut t, 1);
    t
}

pub fn renormal(m: &mut Mesh, faces: &[bool]) {
    let w = topo::weld(&m.pos, 0.0);
    let fans = topo::fans(&m.idx, &w.class, w.n);
    let old = m.nrm.clone();
    let mut need = vec![false; m.nv()];
    for t in (0..m.nt()).filter(|t| faces[*t]) {
        for v in m.tri(t) {
            need[v] = true;
        }
    }
    for v in (0..m.nv()).filter(|v| need[*v]) {
        let c = w.class[v] as usize;
        let mut n = [0f32; 3];
        for &corner in &fans.corners[fans.start[c] as usize..fans.start[c + 1] as usize] {
            let (t, k) = (corner as usize / 3, corner as usize % 3);
            let u = m.idx[t * 3 + k] as usize;
            if u == v || dot(old[u], old[v]) > 0.999 {
                n = madd(n, norm(m.face_normal(t)), normals::corner_angles(m.tri_pos(t))[k]);
            }
        }
        m.nrm[v] = norm_or(n, old[v]);
    }
}

pub fn take(m: &Mesh, sel: &[bool]) -> Mesh {
    let mut c = m.clone();
    c.keep_tris(sel);
    c
}

pub fn assign(m: &mut Mesh, sel: &[bool], mat: &str) -> usize {
    let k = m.mat(mat);
    let mut n = 0;
    for t in (0..m.nt()).filter(|t| sel[*t]) {
        if m.tri_mat[t] != k {
            m.tri_mat[t] = k;
            n += 1;
        }
    }
    n
}

pub fn store(m: &mut Mesh, sel: &[bool], name: &str) {
    let mut vals = vec![[0f32; 4]; m.nv()];
    for t in (0..m.nt()).filter(|t| sel[*t]) {
        for v in m.tri(t) {
            vals[v][0] = 1.0;
        }
    }
    let attr = Attr { name: group_attr(name), dim: 1, dir: false, vals };
    match m.attr(&attr.name) {
        Some(i) => m.attrs[i] = attr,
        None => m.attrs.push(attr),
    }
}

pub fn group(m: &Mesh, name: &str) -> Option<Vec<bool>> {
    let a = &m.attrs[m.attr(&group_attr(name))?];
    Some((0..m.nt()).map(|t| m.tri(t).iter().all(|v| a.vals[*v][0] >= 0.5)).collect())
}

pub fn groups(m: &Mesh) -> Vec<String> {
    m.attrs.iter().filter_map(|a| a.name.strip_prefix("_SEL_").map(str::to_string)).collect()
}

pub fn bounds(m: &Mesh, sel: &[bool]) -> (V3, V3) {
    let mut b: Option<(V3, V3)> = None;
    for t in (0..m.nt()).filter(|t| sel[*t]) {
        for p in m.tri_pos(t) {
            b = Some(b.map_or((p, p), |(lo, hi)| (vmin(lo, p), vmax(hi, p))));
        }
    }
    b.unwrap_or_else(|| m.bounds())
}
