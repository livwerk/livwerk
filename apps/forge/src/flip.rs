use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use std::collections::HashMap;

fn angle(o: V3, a: V3, b: V3) -> f32 {
    let (p, q) = (sub(a, o), sub(b, o));
    engine_core_base::fm::atan2f(len(cross(p, q)), dot(p, q))
}

fn even(m: &Mesh, big: [u32; 3], other: u32, n: V3) -> bool {
    let [a, b, c] = big.map(|v| m.pos[v as usize]);
    let p = m.pos[other as usize];
    let whole = dot(cross(sub(b, a), sub(c, a)), n);
    let share = [dot(cross(sub(b, p), sub(c, p)), n), dot(cross(sub(c, p), sub(a, p)), n), dot(cross(sub(a, p), sub(b, p)), n)].map(|x| x / whole);
    let uv = [0, 1].map(|k| (0..3).map(|i| m.uv[big[i] as usize][k] * share[i]).sum::<f32>());
    let own = m.uv[other as usize];
    (uv[0] - own[0]).abs() < 2e-4 && (uv[1] - own[1]).abs() < 2e-4 && big.iter().chain([&other]).all(|v| dot(m.nrm[*v as usize], n) > 0.9995 && m.col[*v as usize] == m.col[big[0] as usize])
}

pub fn flip(m: &mut Mesh) {
    if m.skinned() || !(m.uv2.is_empty() && m.morphs.is_empty() && m.attrs.is_empty()) {
        return;
    }
    for _ in 0..16 {
        let mut by: HashMap<(u32, u32), [u32; 2]> = HashMap::with_capacity(m.nt() * 2);
        for t in 0..m.nt() {
            for k in 0..3 {
                let (a, b) = (m.idx[t * 3 + k], m.idx[t * 3 + (k + 1) % 3]);
                let e = by.entry((a.min(b), a.max(b))).or_insert([u32::MAX; 2]);
                if e[0] == u32::MAX { e[0] = t as u32 } else { e[1] = t as u32 }
            }
        }
        let mut edges: Vec<((u32, u32), [u32; 2])> = by.iter().filter(|x| x.1[1] != u32::MAX).map(|(k, v)| (*k, *v)).collect();
        edges.sort_unstable();
        let mut done = vec![false; m.nt()];
        let mut many = 0;
        for ((a, b), [s, t]) in edges {
            let (s, t) = (s as usize, t as usize);
            if done[s] || done[t] || m.tri_mat[s] != m.tri_mat[t] {
                continue;
            }
            let own = |t: usize| [m.idx[t * 3], m.idx[t * 3 + 1], m.idx[t * 3 + 2]];
            let turn = |v: [u32; 3]| { let k = (0..3).find(|k| v[*k] != a && v[*k] != b).unwrap_or(0); (v[(k + 1) % 3], v[(k + 2) % 3], v[k]) };
            let ((x, y, p), (_, _, q)) = (turn(own(s)), turn(own(t)));
            let at = |v: u32| m.pos[v as usize];
            if p == q || by.contains_key(&(p.min(q), p.max(q))) || angle(at(p), at(x), at(y)) + angle(at(q), at(x), at(y)) < std::f32::consts::PI + 1e-3 {
                continue;
            }
            let face = |a: u32, b: u32, c: u32| cross(sub(at(b), at(a)), sub(at(c), at(a)));
            let (n1, n2) = (face(x, y, p), face(y, x, q));
            let (n, big, other) = if len(n1) >= len(n2) { (n1, [x, y, p], q) } else { (n2, [y, x, q], p) };
            let area = len(n);
            if area < 1e-14 {
                continue;
            }
            let n = mul(n, 1.0 / area);
            let wide = dist(at(x), at(y)).max(dist(at(p), at(q)));
            if dot(sub(at(other), at(big[0])), n).abs() > wide * 1e-4 || dot(face(x, q, p), n) < area * 1e-6 || dot(face(q, y, p), n) < area * 1e-6 || !even(m, big, other, n) {
                continue;
            }
            m.idx[s * 3..s * 3 + 3].copy_from_slice(&[x, q, p]);
            m.idx[t * 3..t * 3 + 3].copy_from_slice(&[q, y, p]);
            (done[s], done[t]) = (true, true);
            many += 1;
        }
        if many == 0 {
            break;
        }
    }
}
