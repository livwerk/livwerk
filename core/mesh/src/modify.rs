use crate::mesh::Mesh;
use crate::normals;
use crate::topo;
use crate::v::*;
use engine_core_base::fm;

pub fn solidify(m: &mut Mesh, thickness: f32, crease_deg: f32) {
    let w = topo::weld(&m.pos, 0.0);
    let smooth = normals::smooth_by_class(m, &w);
    thicken(m, &w, |c| mul(smooth[c], thickness), thickness, crease_deg);
}

pub fn thicken(m: &mut Mesh, w: &topo::Weld, off: impl Fn(usize) -> V3, thickness: f32, crease_deg: f32) {
    let (nv, nt) = (m.nv(), m.nt());
    let hs = topo::halves(&m.idx, &w.class);
    for v in 0..nv {
        let id = m.push_copy(v as u32) as usize;
        m.pos[id] = sub(m.pos[v], off(w.class[v] as usize));
        m.nrm[id] = mul(m.nrm[v], -1.0);
    }
    for t in 0..nt {
        let [a, b, c] = m.tri(t).map(|i| (i + nv) as u32);
        m.push_tri(a, c, b, m.tri_mat[t]);
    }
    let mut i = 0;
    while i < hs.len() {
        let mut j = i + 1;
        while j < hs.len() && hs[j].lo == hs[i].lo && hs[j].hi == hs[i].hi {
            j += 1;
        }
        if j - i == 1 {
            let (t, k) = (hs[i].tri as usize, hs[i].corner as usize);
            let (a0, b0) = (m.idx[t * 3 + k], m.idx[t * 3 + (k + 1) % 3]);
            let l = dist(m.pos[a0 as usize], m.pos[b0 as usize]);
            let ids = [(a0, [0.0, 0.0]), (b0, [l, 0.0]), (a0 + nv as u32, [0.0, thickness]), (b0 + nv as u32, [l, thickness])].map(|(src, uv)| {
                let id = m.push_copy(src);
                m.uv[id as usize] = uv;
                id
            });
            let [a, b, a2, b2] = ids;
            let mat = m.tri_mat[t];
            m.push_tri(b, a, a2, mat);
            m.push_tri(b, a2, b2, mat);
        }
        i = j;
    }
    normals::auto(m, crease_deg);
}

pub fn subdivide(m: &mut Mesh, smooth: bool, crease_deg: f32) {
    let w = topo::weld(&m.pos, 0.0);
    let hs = topo::halves(&m.idx, &w.class);
    let (nv, nt) = (m.nv(), m.nt());
    let cls_pos: Vec<V3> = w.rep.iter().map(|r| m.pos[*r as usize]).collect();
    let (mut sum, mut cnt, mut bsum, mut bcnt) = (vec![[0f32; 3]; w.n], vec![0u32; w.n], vec![[0f32; 3]; w.n], vec![0u32; w.n]);
    let mut edge_pos: Vec<(u32, u32, V3)> = Vec::new();
    let mut i = 0;
    while i < hs.len() {
        let mut j = i + 1;
        while j < hs.len() && hs[j].lo == hs[i].lo && hs[j].hi == hs[i].hi {
            j += 1;
        }
        let (a, b) = (hs[i].lo as usize, hs[i].hi as usize);
        let mid = mul(add(cls_pos[a], cls_pos[b]), 0.5);
        let inner = j - i == 2;
        let p = if smooth && inner {
            let opp = |h: &topo::Half| cls_pos[w.class[m.idx[h.tri as usize * 3 + (h.corner as usize + 2) % 3] as usize] as usize];
            add(mul(add(cls_pos[a], cls_pos[b]), 0.375), mul(add(opp(&hs[i]), opp(&hs[i + 1])), 0.125))
        } else {
            mid
        };
        edge_pos.push((hs[i].lo, hs[i].hi, p));
        for (x, y) in [(a, b), (b, a)] {
            sum[x] = add(sum[x], cls_pos[y]);
            cnt[x] += 1;
            if !inner {
                bsum[x] = add(bsum[x], cls_pos[y]);
                bcnt[x] += 1;
            }
        }
        i = j;
    }
    if smooth {
        for v in 0..nv {
            let c = w.class[v] as usize;
            m.pos[v] = if bcnt[c] == 2 {
                add(mul(cls_pos[c], 0.75), mul(bsum[c], 0.125))
            } else if bcnt[c] > 0 || cnt[c] < 3 {
                cls_pos[c]
            } else {
                let n = cnt[c] as f32;
                let beta = if cnt[c] == 3 { 3.0 / 16.0 } else { 3.0 / (8.0 * n) };
                add(mul(cls_pos[c], 1.0 - n * beta), mul(sum[c], beta))
            };
        }
    }
    let mut corners = Vec::with_capacity(nt * 3);
    for t in 0..nt {
        for k in 0..3 {
            let (a, b) = (m.idx[t * 3 + k], m.idx[t * 3 + (k + 1) % 3]);
            corners.push((a.min(b), a.max(b)));
        }
    }
    let mut order: Vec<u32> = (0..corners.len() as u32).collect();
    order.sort_by_key(|k| (corners[*k as usize], *k));
    let mut mid_of = vec![0u32; corners.len()];
    for (n, &k) in order.iter().enumerate() {
        let (a, b) = corners[k as usize];
        if n > 0 && corners[order[n - 1] as usize] == (a, b) {
            mid_of[k as usize] = mid_of[order[n - 1] as usize];
            continue;
        }
        let id = m.push_mix(&[(a, 0.5), (b, 0.5)]);
        let (ca, cb) = (w.class[a as usize], w.class[b as usize]);
        let key = (ca.min(cb), ca.max(cb));
        if let Ok(e) = edge_pos.binary_search_by(|e| (e.0, e.1).cmp(&key)) {
            m.pos[id as usize] = edge_pos[e].2;
        }
        mid_of[k as usize] = id;
    }
    let (old_idx, old_mat) = (core::mem::take(&mut m.idx), core::mem::take(&mut m.tri_mat));
    for t in 0..nt {
        let (a, b, c) = (old_idx[t * 3], old_idx[t * 3 + 1], old_idx[t * 3 + 2]);
        let (ab, bc, ca) = (mid_of[t * 3], mid_of[t * 3 + 1], mid_of[t * 3 + 2]);
        for tri in [[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]] {
            m.push_tri(tri[0], tri[1], tri[2], old_mat[t]);
        }
    }
    normals::auto(m, crease_deg);
}

pub fn displace(m: &mut Mesh, f: &dyn Fn(V3) -> f32, crease_deg: f32) {
    m.pos = displace_pos(m, f);
    normals::auto(m, crease_deg);
}

pub fn displace_pos(m: &Mesh, f: &dyn Fn(V3) -> f32) -> Vec<V3> {
    let w = topo::weld(&m.pos, 0.0);
    let smooth = normals::smooth_by_class(m, &w);
    let moved: Vec<V3> = (0..w.n).map(|c| {
        let p = m.pos[w.rep[c] as usize];
        madd(p, smooth[c], f(p))
    }).collect();
    (0..m.nv()).map(|v| moved[w.class[v] as usize]).collect()
}

pub fn relax(m: &mut Mesh, iters: u32, amount: f32, crease_deg: f32) {
    m.pos = relax_pos(m, iters, amount, None);
    normals::auto(m, crease_deg);
}

pub fn relax_pos(m: &Mesh, iters: u32, amount: f32, wts: Option<&[f32]>) -> Vec<V3> {
    let w = topo::weld(&m.pos, 0.0);
    let hs = topo::halves(&m.idx, &w.class);
    let mut edges: Vec<(u32, u32, bool)> = Vec::new();
    let mut i = 0;
    while i < hs.len() {
        let mut j = i + 1;
        while j < hs.len() && hs[j].lo == hs[i].lo && hs[j].hi == hs[i].hi {
            j += 1;
        }
        edges.push((hs[i].lo, hs[i].hi, j - i == 1));
        i = j;
    }
    let mut pinned = vec![false; w.n];
    for e in &edges {
        if e.2 {
            pinned[e.0 as usize] = true;
            pinned[e.1 as usize] = true;
        }
    }
    let mut p: Vec<V3> = w.rep.iter().map(|r| m.pos[*r as usize]).collect();
    let amt: Vec<f32> = (0..w.n).map(|c| wts.map_or(amount, |x| amount * x[w.rep[c] as usize])).collect();
    for c in 0..w.n {
        pinned[c] = pinned[c] || amt[c] <= 0.0;
    }
    for _ in 0..iters {
        let (mut sum, mut cnt) = (vec![[0f32; 3]; w.n], vec![0u32; w.n]);
        for e in &edges {
            let (a, b) = (e.0 as usize, e.1 as usize);
            sum[a] = add(sum[a], p[b]);
            sum[b] = add(sum[b], p[a]);
            cnt[a] += 1;
            cnt[b] += 1;
        }
        for c in 0..w.n {
            if !pinned[c] && cnt[c] > 0 {
                p[c] = lerp(p[c], mul(sum[c], 1.0 / cnt[c] as f32), amt[c]);
            }
        }
    }
    (0..m.nv()).map(|v| p[w.class[v] as usize]).collect()
}

pub fn twist_pos(m: &Mesh, axis: usize, deg_per_m: f32, pivot: V3) -> Vec<V3> {
    let k = [X, Y, Z][axis % 3];
    m.pos.iter().map(|p| add(pivot, rotate(sub(*p, pivot), k, (p[axis % 3] - pivot[axis % 3]) * deg_per_m))).collect()
}

pub fn taper_pos(m: &Mesh, axis: usize, k0: f32, k1: f32, (lo, hi): (V3, V3), pivot: V3) -> Vec<V3> {
    let a = axis % 3;
    let span = fm::maxf(hi[a] - lo[a], 1e-9);
    m.pos.iter().map(|p| {
        let k = k0 + (k1 - k0) * (p[a] - lo[a]) / span;
        core::array::from_fn(|i| if i == a { p[i] } else { pivot[i] + (p[i] - pivot[i]) * k })
    }).collect()
}

pub fn bend_pos(m: &Mesh, axis: usize, toward: usize, deg: f32, (lo, hi): (V3, V3), pivot: V3) -> Vec<V3> {
    let (a, b) = (axis % 3, toward % 3);
    let k = rad(deg) / fm::maxf(hi[a] - lo[a], 1e-9);
    if a == b || fm::absf(k) < 1e-9 {
        return m.pos.clone();
    }
    let r = 1.0 / k;
    m.pos.iter().map(|p| {
        let (s, h) = (p[a] - lo[a], p[b] - pivot[b]);
        let mut q = *p;
        q[a] = lo[a] + fm::sinf(k * s) * (r - h);
        q[b] = pivot[b] + r - fm::cosf(k * s) * (r - h);
        q
    }).collect()
}

pub fn twist(m: &mut Mesh, axis: usize, deg_per_m: f32) {
    let k = [X, Y, Z][axis % 3];
    for v in 0..m.nv() {
        let a = m.pos[v][axis % 3] * deg_per_m;
        m.pos[v] = rotate(m.pos[v], k, a);
        m.nrm[v] = rotate(m.nrm[v], k, a);
    }
}

pub fn taper(m: &mut Mesh, axis: usize, k0: f32, k1: f32, crease_deg: f32) {
    let a = axis % 3;
    let (lo, hi) = m.bounds();
    let span = fm::maxf(hi[a] - lo[a], 1e-9);
    for p in &mut m.pos {
        let k = k0 + (k1 - k0) * (p[a] - lo[a]) / span;
        for i in 0..3 {
            if i != a {
                p[i] *= k;
            }
        }
    }
    normals::auto(m, crease_deg);
}

pub fn bend(m: &mut Mesh, axis: usize, toward: usize, deg: f32) {
    let (a, b) = (axis % 3, toward % 3);
    if a == b {
        return;
    }
    let (lo, hi) = m.bounds();
    let span = hi[a] - lo[a];
    let k = rad(deg) / fm::maxf(span, 1e-9);
    if fm::absf(k) < 1e-9 {
        return;
    }
    let r = 1.0 / k;
    for v in 0..m.nv() {
        let (s, h) = (m.pos[v][a] - lo[a], m.pos[v][b]);
        let (sn, cs) = (fm::sinf(k * s), fm::cosf(k * s));
        m.pos[v][a] = lo[a] + sn * (r - h);
        m.pos[v][b] = r - cs * (r - h);
        let (na, nb) = (m.nrm[v][a], m.nrm[v][b]);
        m.nrm[v][a] = na * cs - nb * sn;
        m.nrm[v][b] = na * sn + nb * cs;
    }
}
