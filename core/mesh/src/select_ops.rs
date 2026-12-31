use crate::mesh::Mesh;
use crate::normals;
use crate::select;
use crate::topo;
use crate::v::*;
use std::collections::BTreeMap;

fn rim(m: &Mesh, sel: &[bool], class: &[u32]) -> Vec<(u32, u32, usize)> {
    let hs = topo::halves(&m.idx, class);
    let mut out = Vec::new();
    let mut i = 0;
    while i < hs.len() {
        let mut j = i + 1;
        while j < hs.len() && hs[j].lo == hs[i].lo && hs[j].hi == hs[i].hi {
            j += 1;
        }
        let mine: Vec<&topo::Half> = hs[i..j].iter().filter(|h| sel[h.tri as usize]).collect();
        if mine.len() == 1 {
            let (t, k) = (mine[0].tri as usize, mine[0].corner as usize);
            out.push((m.idx[t * 3 + k], m.idx[t * 3 + (k + 1) % 3], t));
        }
        i = j;
    }
    out
}

fn walls(m: &mut Mesh, edges: &[(u32, u32, usize)], to: &dyn Fn(u32) -> u32, flip: bool) {
    for &(a, b, t) in edges {
        let (a2, b2) = (to(a), to(b));
        let (l, h) = (dist(m.pos[a as usize], m.pos[b as usize]), dist(m.pos[a as usize], m.pos[a2 as usize]));
        let ids = [(a, [0.0, 0.0]), (b, [l, 0.0]), (a2, [0.0, h]), (b2, [l, h])].map(|(src, uv)| {
            let id = m.push_copy(src);
            m.uv[id as usize] = uv;
            id
        });
        let [a, b, a2, b2] = ids;
        let mat = m.tri_mat[t];
        let n = if flip {
            m.push_tri(a, b2, b, mat);
            m.push_tri(a, a2, b2, mat);
            cross(sub(m.pos[a2 as usize], m.pos[a as usize]), sub(m.pos[b as usize], m.pos[a as usize]))
        } else {
            m.push_tri(a, b, b2, mat);
            m.push_tri(a, b2, a2, mat);
            cross(sub(m.pos[b as usize], m.pos[a as usize]), sub(m.pos[a2 as usize], m.pos[a as usize]))
        };
        let n = norm_or(n, norm(m.face_normal(t)));
        for v in ids {
            m.nrm[v as usize] = n;
        }
    }
}

fn sel_normals(m: &Mesh, sel: &[bool], w: &topo::Weld) -> Vec<V3> {
    let mut acc = vec![[0f32; 3]; w.n];
    for t in (0..m.nt()).filter(|t| sel[*t]) {
        let (n, ang) = (norm(m.face_normal(t)), normals::corner_angles(m.tri_pos(t)));
        for (k, v) in m.tri(t).into_iter().enumerate() {
            let c = w.class[v] as usize;
            acc[c] = madd(acc[c], n, ang[k]);
        }
    }
    acc.into_iter().map(|n| norm_or(n, Y)).collect()
}

fn dup(m: &mut Mesh, sel: &[bool], class: &[u32], at: &dyn Fn(&Mesh, usize, usize) -> V3) -> Vec<u32> {
    let mut to = vec![u32::MAX; m.nv()];
    for t in (0..m.nt()).filter(|t| sel[*t]) {
        for v in m.tri(t) {
            if to[v] == u32::MAX {
                let p = at(m, v, class[v] as usize);
                let id = m.push_copy(v as u32);
                m.pos[id as usize] = p;
                to[v] = id;
            }
        }
    }
    to
}

pub fn pull(m: &mut Mesh, sel: &[bool], dist: f32, dir: Option<V3>) -> usize {
    let w = topo::weld(&m.pos, 0.0);
    let sn = sel_normals(m, sel, &w);
    let edges = rim(m, sel, &w.class);
    let mut ring = sel.to_vec();
    select::grow(m, &mut ring, 1);
    let d = dir.map(|d| norm_or(d, Y));
    let to = dup(m, sel, &w.class, &|m, v, c| madd(m.pos[v], d.unwrap_or(sn[c]), dist));
    let nt = m.nt();
    for t in (0..nt).filter(|t| sel[*t]) {
        for k in 0..3 {
            m.idx[t * 3 + k] = to[m.idx[t * 3 + k] as usize];
        }
    }
    walls(m, &edges, &|v| to[v as usize], false);
    let faces: Vec<bool> = (0..m.nt()).map(|t| t < nt && ring[t]).collect();
    select::renormal(m, &faces);
    edges.len()
}

pub fn solidify(m: &mut Mesh, sel: &[bool], thickness: f32) -> usize {
    let w = topo::weld(&m.pos, 0.0);
    let sn = sel_normals(m, sel, &w);
    let edges = rim(m, sel, &w.class);
    let to = dup(m, sel, &w.class, &|m, v, c| madd(m.pos[v], sn[c], -thickness));
    let nt = m.nt();
    for t in (0..nt).filter(|t| sel[*t]) {
        let [a, b, c] = m.tri(t).map(|v| to[v]);
        m.push_tri(a, c, b, m.tri_mat[t]);
    }
    let inner = m.nt();
    for v in to.iter().filter(|v| **v != u32::MAX) {
        m.nrm[*v as usize] = mul(m.nrm[*v as usize], -1.0);
    }
    walls(m, &edges, &|v| to[v as usize], true);
    let faces: Vec<bool> = (0..m.nt()).map(|t| t >= nt && t < inner).collect();
    select::renormal(m, &faces);
    edges.len()
}

pub fn subdivide(m: &mut Mesh, sel: &[bool]) -> Vec<bool> {
    let w = topo::weld(&m.pos, 0.0);
    let key = |a: u32, b: u32| {
        let (x, y) = (w.class[a as usize], w.class[b as usize]);
        (x.min(y), x.max(y))
    };
    let nt = m.nt();
    let mut split = std::collections::BTreeSet::new();
    for t in (0..nt).filter(|t| sel[*t]) {
        for k in 0..3 {
            split.insert(key(m.idx[t * 3 + k], m.idx[t * 3 + (k + 1) % 3]));
        }
    }
    let mut mids: BTreeMap<(u32, u32), u32> = BTreeMap::new();
    let (old_idx, old_mat) = (core::mem::take(&mut m.idx), core::mem::take(&mut m.tri_mat));
    let mut out = Vec::new();
    for t in 0..nt {
        let c = [old_idx[t * 3], old_idx[t * 3 + 1], old_idx[t * 3 + 2]];
        let mut mid = [u32::MAX; 3];
        for k in 0..3 {
            let (a, b) = (c[k], c[(k + 1) % 3]);
            if split.contains(&key(a, b)) {
                mid[k] = *mids.entry((a.min(b), a.max(b))).or_insert_with(|| m.push_mix(&[(a.min(b), 0.5), (a.max(b), 0.5)]));
            }
        }
        let n = mid.iter().filter(|x| **x != u32::MAX).count();
        let tris: Vec<[u32; 3]> = match n {
            3 => vec![[c[0], mid[0], mid[2]], [c[1], mid[1], mid[0]], [c[2], mid[2], mid[1]], [mid[0], mid[1], mid[2]]],
            1 => {
                let k = (0..3).find(|k| mid[*k] != u32::MAX).unwrap_or(0);
                let (a, b, cc, ab) = (c[k], c[(k + 1) % 3], c[(k + 2) % 3], mid[k]);
                vec![[a, ab, cc], [ab, b, cc]]
            }
            2 => {
                let k = (0..3).find(|k| mid[*k] != u32::MAX && mid[(*k + 1) % 3] != u32::MAX).unwrap_or(0);
                let (a, b, cc, ab, bc) = (c[k], c[(k + 1) % 3], c[(k + 2) % 3], mid[k], mid[(k + 1) % 3]);
                vec![[ab, b, bc], [a, ab, bc], [a, bc, cc]]
            }
            _ => vec![c],
        };
        for tri in tris {
            m.push_tri(tri[0], tri[1], tri[2], old_mat[t]);
            out.push(sel[t]);
        }
    }
    out
}
