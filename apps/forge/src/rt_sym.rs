use crate::rt_finish::QMesh;
use engine_core_mesh::v::*;
use std::collections::HashMap;

pub fn cut(pos: &[V3], tris: &[[u32; 3]], axis: usize, eps: f32) -> (Vec<V3>, Vec<u32>, Vec<[u32; 3]>, Vec<u32>) {
    let mut p: Vec<V3> = pos.to_vec();
    for v in &mut p {
        if v[axis].abs() <= eps {
            v[axis] = 0.0;
        }
    }
    let mut src: Vec<u32> = (0..pos.len() as u32).collect();
    let mut mid: HashMap<(u32, u32), u32> = HashMap::new();
    let (mut out, mut from) = (Vec::new(), Vec::new());
    for (ti, t) in tris.iter().enumerate() {
        let side = t.map(|v| p[v as usize][axis]);
        if side.iter().all(|x| *x >= 0.0) {
            out.push(*t);
            from.push(ti as u32);
            continue;
        }
        if side.iter().all(|x| *x <= 0.0) {
            continue;
        }
        let mut poly: Vec<u32> = Vec::with_capacity(4);
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            let (xa, xb) = (p[a as usize][axis], p[b as usize][axis]);
            if xa >= 0.0 {
                poly.push(a);
            }
            if (xa > 0.0 && xb < 0.0) || (xa < 0.0 && xb > 0.0) {
                let key = (a.min(b), a.max(b));
                let id = *mid.entry(key).or_insert_with(|| {
                    let (u, w) = (p[key.0 as usize], p[key.1 as usize]);
                    let s = u[axis] / (u[axis] - w[axis]);
                    let mut q = lerp(u, w, s);
                    q[axis] = 0.0;
                    p.push(q);
                    src.push(if s < 0.5 { key.0 } else { key.1 });
                    (p.len() - 1) as u32
                });
                poly.push(id);
            }
        }
        for k in 1..poly.len().saturating_sub(1) {
            out.push([poly[0], poly[k], poly[k + 1]]);
            from.push(ti as u32);
        }
    }
    let mut used = vec![u32::MAX; p.len()];
    let (mut np, mut ns) = (Vec::new(), Vec::new());
    for t in &mut out {
        for v in t.iter_mut() {
            if used[*v as usize] == u32::MAX {
                used[*v as usize] = np.len() as u32;
                np.push(p[*v as usize]);
                ns.push(src[*v as usize]);
            }
            *v = used[*v as usize];
        }
    }
    (np, ns, out, from)
}

pub fn mirror(q: &QMesh, axis: usize) -> QMesh {
    let n = q.pos.len();
    let mut pos = q.pos.clone();
    let mut kind = q.kind.clone();
    let mut twin: Vec<u32> = Vec::with_capacity(n);
    for v in 0..n {
        if q.pos[v][axis] == 0.0 {
            twin.push(v as u32);
        } else {
            let mut p = q.pos[v];
            p[axis] = -p[axis];
            pos.push(p);
            kind.push(q.kind[v]);
            twin.push((pos.len() - 1) as u32);
        }
    }
    let mut quads = q.quads.clone();
    for f in &q.quads {
        if f[3] == u32::MAX {
            let m = [f[0], f[1], f[2]].map(|v| twin[v as usize]);
            quads.push([m[0], m[2], m[1], u32::MAX]);
        } else {
            let m = f.map(|v| twin[v as usize]);
            quads.push([m[0], m[3], m[2], m[1]]);
        }
    }
    QMesh { pos, kind, quads }
}
