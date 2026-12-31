use crate::carry::nearest_all;
use engine_core_base::fm;
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, topo};
use std::collections::HashMap;

pub struct Stats {
    pub quads: usize,
    pub tris_left: usize,
    pub valence4: f32,
    pub angle_p95: f32,
}

fn ang(a: V3, b: V3, c: V3) -> f32 {
    let (u, v) = (norm_or(sub(a, b), X), norm_or(sub(c, b), Y));
    fm::acosf(dot(u, v).clamp(-1.0, 1.0)).to_degrees()
}

pub fn pair(m: &Mesh, max_angle: f32) -> (Vec<([u32; 4], u16)>, Vec<usize>) {
    let mut edges: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
    for t in 0..m.nt() {
        let [a, b, c] = m.tri(t).map(|x| x as u32);
        for (x, y) in [(a, b), (b, c), (c, a)] {
            edges.entry((x.min(y), x.max(y))).or_default().push(t);
        }
    }
    let mut cand: Vec<(f32, usize, usize, [u32; 4])> = Vec::new();
    let cos_lim = fm::cosf(max_angle.to_radians());
    let mut keys: Vec<&(u32, u32)> = edges.keys().collect();
    keys.sort_unstable();
    for k in keys {
        let l = &edges[k];
        if l.len() != 2 || m.tri_mat[l[0]] != m.tri_mat[l[1]] {
            continue;
        }
        let (ta, tb) = (l[0], l[1]);
        let tri = m.tri(ta).map(|x| x as u32);
        let r = (0..3).find(|i| { let (x, y) = (tri[*i], tri[(*i + 1) % 3]); (x.min(y), x.max(y)) == *k }).unwrap();
        let (a, b, c) = (tri[r], tri[(r + 1) % 3], tri[(r + 2) % 3]);
        let Some(d) = m.tri(tb).map(|x| x as u32).into_iter().find(|v| *v != a && *v != b) else { continue };
        let (na, nb) = (norm_or(m.face_normal(ta), Y), norm_or(m.face_normal(tb), Y));
        if dot(na, nb) < cos_lim {
            continue;
        }
        let q = [a, d, b, c];
        let p = q.map(|v| m.pos[v as usize]);
        let angs: Vec<f32> = (0..4).map(|i| ang(p[(i + 3) % 4], p[i], p[(i + 1) % 4])).collect();
        if angs.iter().any(|x| *x > 170.0 || *x < 10.0) {
            continue;
        }
        let score = angs.iter().map(|x| (x - 90.0).abs()).sum::<f32>() + (1.0 - dot(na, nb)) * 180.0;
        cand.push((score, ta.min(tb), ta.max(tb), q));
    }
    cand.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)).then(x.2.cmp(&y.2)));
    let mut used = vec![false; m.nt()];
    let mut quads = Vec::new();
    for (_, ta, tb, q) in cand {
        if !used[ta] && !used[tb] {
            used[ta] = true;
            used[tb] = true;
            quads.push((q, m.tri_mat[ta]));
        }
    }
    (quads, (0..m.nt()).filter(|t| !used[*t]).collect())
}

pub fn quadify(m: &Mesh, max_angle: f32, relax: u32) -> (Mesh, Stats) {
    let (quads, left) = pair(m, max_angle);
    let mut out = m.clone();
    out.idx.clear();
    out.tri_mat.clear();
    let mut mid: HashMap<(u32, u32), u32> = HashMap::new();
    let mut emid = |o: &mut Mesh, a: u32, b: u32| *mid.entry((a.min(b), a.max(b))).or_insert_with(|| o.push_mix(&[(a, 0.5), (b, 0.5)]));
    let mut faces: Vec<([u32; 4], u16)> = Vec::new();
    for (q, mat) in &quads {
        let f = out.push_mix(&q.map(|v| (v, 0.25)));
        let e: Vec<u32> = (0..4).map(|i| emid(&mut out, q[i], q[(i + 1) % 4])).collect();
        for i in 0..4 {
            faces.push(([q[i], e[i], f, e[(i + 3) % 4]], *mat));
        }
    }
    for &t in &left {
        let tri = m.tri(t).map(|x| x as u32);
        let f = out.push_mix(&tri.map(|v| (v, 1.0 / 3.0)));
        let e: Vec<u32> = (0..3).map(|i| emid(&mut out, tri[i], tri[(i + 1) % 3])).collect();
        for i in 0..3 {
            faces.push(([tri[i], e[i], f, e[(i + 2) % 3]], m.tri_mat[t]));
        }
    }
    let w = topo::weld(&out.pos, 0.0);
    let mut copies = vec![0u32; w.n];
    w.class.iter().for_each(|c| copies[*c as usize] += 1);
    let mut nb: Vec<Vec<u32>> = vec![Vec::new(); out.nv()];
    let mut ecount: HashMap<(u32, u32), u32> = HashMap::new();
    for (f, _) in &faces {
        for i in 0..4 {
            let (a, b) = (f[i], f[(i + 1) % 4]);
            nb[a as usize].push(b);
            nb[b as usize].push(a);
            *ecount.entry((a.min(b), a.max(b))).or_default() += 1;
        }
    }
    let mut fixed: Vec<bool> = (0..out.nv()).map(|v| copies[w.class[v] as usize] > 1).collect();
    for ((a, b), n) in &ecount {
        if *n == 1 {
            fixed[*a as usize] = true;
            fixed[*b as usize] = true;
        }
    }
    for _ in 0..relax {
        let next: Vec<V3> = (0..out.nv()).map(|v| {
            if fixed[v] || nb[v].is_empty() {
                return out.pos[v];
            }
            let avg = mul(nb[v].iter().fold([0.0; 3], |s, j| add(s, out.pos[*j as usize])), 1.0 / nb[v].len() as f32);
            lerp(out.pos[v], avg, 0.5)
        }).collect();
        let near = nearest_all(m, &next);
        for v in 0..out.nv() {
            if !fixed[v] {
                if let Some((t, bw, _)) = near[v] {
                    let tp = m.tri_pos(t);
                    out.pos[v] = add(add(mul(tp[0], bw[0]), mul(tp[1], bw[1])), mul(tp[2], bw[2]));
                }
            }
        }
    }
    for (f, mat) in &faces {
        out.push_tri(f[0], f[1], f[2], *mat);
        out.push_tri(f[0], f[2], f[3], *mat);
    }
    out.compact();
    let mut devs: Vec<f32> = Vec::new();
    for t in (0..out.nt()).step_by(2) {
        let [a, b, c] = out.tri(t);
        let d = out.tri(t + 1)[2];
        let p = [a, b, c, d].map(|v| out.pos[v]);
        for i in 0..4 {
            devs.push((ang(p[(i + 3) % 4], p[i], p[(i + 1) % 4]) - 90.0).abs());
        }
    }
    devs.sort_by(f32::total_cmp);
    let p95 = devs.get(devs.len() * 95 / 100).copied().unwrap_or(0.0);
    let valence4 = valence_share(&out);
    (out, Stats { quads: quads.len(), tris_left: left.len(), valence4, angle_p95: p95 })
}

fn valence_share(m: &Mesh) -> f32 {
    let w = topo::weld(&m.pos, 0.0);
    let mut edges: HashMap<(u32, u32), u32> = HashMap::new();
    for t in (0..m.nt()).step_by(2) {
        let [a, b, c] = m.tri(t);
        let d = m.tri(t + 1)[2];
        let q = [a, b, c, d].map(|v| w.class[v]);
        for i in 0..4 {
            let (x, y) = (q[i], q[(i + 1) % 4]);
            *edges.entry((x.min(y), x.max(y))).or_default() += 1;
        }
    }
    let mut deg = vec![0u32; w.n];
    let mut border = vec![false; w.n];
    for ((a, b), n) in &edges {
        deg[*a as usize] += 1;
        deg[*b as usize] += 1;
        if *n == 1 {
            border[*a as usize] = true;
            border[*b as usize] = true;
        }
    }
    let inner: Vec<u32> = (0..w.n).filter(|k| !border[*k] && deg[*k] > 0).map(|k| deg[k]).collect();
    inner.iter().filter(|d| **d == 4).count() as f32 / inner.len().max(1) as f32
}
