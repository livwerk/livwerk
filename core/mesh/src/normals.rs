use crate::mesh::Mesh;
use crate::topo;
use crate::v::*;
use engine_core_base::fm;

pub fn corner_angles(p: [V3; 3]) -> [f32; 3] {
    core::array::from_fn(|k| {
        let (a, b) = (sub(p[(k + 1) % 3], p[k]), sub(p[(k + 2) % 3], p[k]));
        fm::atan2f(len(cross(a, b)), dot(a, b))
    })
}

pub fn smooth_by_class(m: &Mesh, w: &topo::Weld) -> Vec<V3> {
    let mut acc = vec![[0f32; 3]; w.n];
    for t in 0..m.nt() {
        let p = m.tri_pos(t);
        let n = norm(m.face_normal(t));
        let ang = corner_angles(p);
        for (k, v) in m.tri(t).into_iter().enumerate() {
            let c = w.class[v] as usize;
            acc[c] = madd(acc[c], n, ang[k]);
        }
    }
    acc.into_iter().map(|n| norm_or(n, Y)).collect()
}

fn plains(m: &Mesh, w: &topo::Weld, face: &[V3]) -> Vec<f32> {
    let mut up: Vec<u32> = (0..m.nt() as u32).collect();
    fn top(up: &mut [u32], mut t: u32) -> u32 {
        while up[t as usize] != t {
            up[t as usize] = up[up[t as usize] as usize];
            t = up[t as usize];
        }
        t
    }
    let mut seen: std::collections::HashMap<(u32, u32), u32> = std::collections::HashMap::new();
    for t in 0..m.nt() {
        let v = m.tri(t).map(|v| w.class[v]);
        for k in 0..3 {
            let (a, b) = (v[k], v[(k + 1) % 3]);
            let o = *seen.entry((a.min(b), a.max(b))).or_insert(t as u32);
            if o != t as u32 && dot(face[o as usize], face[t]) > 0.999_99 {
                let (x, y) = (top(&mut up, o), top(&mut up, t as u32));
                up[x.max(y) as usize] = x.min(y);
            }
        }
    }
    let mut area = vec![0f32; m.nt()];
    let root: Vec<usize> = (0..m.nt()).map(|t| top(&mut up, t as u32) as usize).collect();
    root.iter().enumerate().for_each(|(t, r)| area[*r] += len(m.face_normal(t)));
    root.iter().map(|r| area[*r]).collect()
}

pub fn auto(m: &mut Mesh, crease_deg: f32) {
    remake(m, crease_deg, false);
}

pub fn even(m: &mut Mesh, crease_deg: f32) {
    remake(m, crease_deg, true);
}

fn remake(m: &mut Mesh, crease_deg: f32, broad: bool) {
    let w = topo::weld(&m.pos, 0.0);
    let fans = topo::fans(&m.idx, &w.class, w.n);
    let nt = m.nt();
    let face: Vec<V3> = (0..nt).map(|t| norm(m.face_normal(t))).collect();
    let wide = if broad { plains(m, &w, &face) } else { Vec::new() };
    let ang: Vec<[f32; 3]> = (0..nt).map(|t| corner_angles(m.tri_pos(t))).collect();
    let cos_lim = fm::cosf(rad(crease_deg.clamp(0.0, 180.0))) - 1e-4;
    let mut out = Mesh { mats: m.mats.clone(), tri_mat: m.tri_mat.clone(), ..Mesh::default() };
    if m.skinned() {
        out.joints.reserve(m.nv());
    }
    let mut made: Vec<Vec<([i32; 3], u32)>> = vec![Vec::new(); m.nv()];
    let mut src: Vec<u32> = Vec::new();
    let mut idx = Vec::with_capacity(m.idx.len());
    for t in 0..nt {
        for k in 0..3 {
            let v = m.idx[t * 3 + k] as usize;
            let c = w.class[v] as usize;
            let mut n = [0f32; 3];
            let mine = &fans.corners[fans.start[c] as usize..fans.start[c + 1] as usize];
            let least = if broad { mine.iter().map(|x| *x as usize / 3).filter(|t2| dot(face[t], face[*t2]) >= cos_lim).map(|t2| wide[t2]).fold(0f32, f32::max) / 8.0 } else { 0.0 };
            for &corner in mine {
                let (t2, k2) = (corner as usize / 3, corner as usize % 3);
                if dot(face[t], face[t2]) >= cos_lim && (!broad || wide[t2] >= least) {
                    n = madd(n, face[t2], ang[t2][k2]);
                }
            }
            let n = norm_or(n, norm_or(face[t], m.nrm[v]));
            let key = [0, 1, 2].map(|i| fm::roundf(n[i] * 8192.0) as i32);
            let id = match made[v].iter().find(|e| e.0 == key) {
                Some(e) => e.1,
                None => {
                    let id = out.pos.len() as u32;
                    out.pos.push(m.pos[v]);
                    out.nrm.push(n);
                    out.uv.push(m.uv[v]);
                    out.col.push(m.col[v]);
                    if m.skinned() {
                        out.joints.push(m.joints[v]);
                        out.weights.push(m.weights[v]);
                    }
                    made[v].push((key, id));
                    src.push(v as u32);
                    id
                }
            };
            idx.push(id);
        }
    }
    out.idx = idx;
    if m.has_extra() {
        out.extra_gather(m, &src);
    }
    *m = out;
}

pub fn merge_same(m: &mut Mesh) -> usize {
    let n = m.nv();
    let key = |i: usize| -> ([u32; 8], [u8; 4], [u16; 4], [u32; 4], u64) {
        let (p, nn, uv) = (m.pos[i], m.nrm[i], m.uv[i]);
        let b = |x: f32| (x + 0.0).to_bits();
        let (j, w) = if m.skinned() { (m.joints[i], m.weights[i].map(b)) } else { ([0; 4], [0; 4]) };
        ([b(p[0]), b(p[1]), b(p[2]), b(nn[0]), b(nn[1]), b(nn[2]), b(uv[0]), b(uv[1])], m.col[i], j, w, m.extra_key(i))
    };
    let mut order: Vec<u32> = (0..n as u32).collect();
    order.sort_by_key(|i| (key(*i as usize), *i));
    let mut to = vec![0u32; n];
    let mut lead = 0u32;
    for (k, &i) in order.iter().enumerate() {
        if k == 0 || key(order[k - 1] as usize) != key(i as usize) {
            lead = i;
        }
        to[i as usize] = lead;
    }
    for i in &mut m.idx {
        *i = to[*i as usize];
    }
    m.compact();
    n - m.nv()
}
