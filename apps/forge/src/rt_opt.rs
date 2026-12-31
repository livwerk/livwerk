use engine_core_base::fm;
use engine_core_mesh::v::*;
use std::collections::HashMap;

fn key(a: u32, b: u32) -> (u32, u32) {
    (a.min(b), a.max(b))
}

fn ang(a: V3, b: V3, c: V3) -> f32 {
    let (u, v) = (norm_or(sub(a, b), X), norm_or(sub(c, b), Y));
    fm::acosf(dot(u, v).clamp(-1.0, 1.0)).to_degrees()
}

fn bad(q: [u32; 4], pos: &[V3]) -> f32 {
    let p = q.map(|v| pos[v as usize]);
    (0..4).map(|i| (ang(p[(i + 3) % 4], p[i], p[(i + 1) % 4]) - 90.0).abs()).fold(0f32, f32::max)
}

fn qnorm(q: [u32; 4], pos: &[V3]) -> V3 {
    let p = q.map(|v| pos[v as usize]);
    cross(sub(p[2], p[0]), sub(p[3], p[1]))
}

struct Topo {
    edge: HashMap<(u32, u32), Vec<u32>>,
    val: Vec<i32>,
    border: Vec<bool>,
}

fn topo(n: usize, quads: &[[u32; 4]]) -> Topo {
    let mut edge: HashMap<(u32, u32), Vec<u32>> = HashMap::new();
    for (f, q) in quads.iter().enumerate() {
        if q[0] == u32::MAX {
            continue;
        }
        let k = if q[3] == u32::MAX { 3 } else { 4 };
        for i in 0..k {
            edge.entry(key(q[i], q[(i + 1) % k])).or_default().push(f as u32);
        }
    }
    let (mut val, mut border) = (vec![0i32; n], vec![false; n]);
    for ((a, b), l) in &edge {
        val[*a as usize] += 1;
        val[*b as usize] += 1;
        if l.len() == 1 {
            border[*a as usize] = true;
            border[*b as usize] = true;
        }
    }
    Topo { edge, val, border }
}

pub fn optimize(pos: &mut [V3], kind: &[u8], quads: &mut Vec<[u32; 4]>, passes: u32) -> (usize, usize) {
    let n = pos.len();
    let (mut turned, mut collapsed) = (0, 0);
    for _ in 0..passes {
        let mut changed = false;
        let t = topo(n, quads);
        let (mut val, border) = (t.val, t.border);
        let mut edge = t.edge;
        let want = |v: u32| if border[v as usize] { 3 } else { 4 };
        let cost = |v: u32, d: i32, val: &[i32]| { let x = val[v as usize] + d - want(v); x * x };
        let mut keys: Vec<(u32, u32)> = edge.iter().filter(|(_, l)| l.len() == 2).map(|(k, _)| *k).collect();
        keys.sort_unstable();
        for k in keys {
            let Some(l) = edge.get(&k).filter(|l| l.len() == 2).cloned() else { continue };
            let (u, v) = k;
            if kind[u as usize] > 0 || kind[v as usize] > 0 {
                continue;
            }
            let (f1, f2) = (l[0] as usize, l[1] as usize);
            let (q1, q2) = (quads[f1], quads[f2]);
            if q1[3] == u32::MAX || q2[3] == u32::MAX {
                continue;
            }
            let Some(i) = (0..4).find(|i| key(q1[*i], q1[(i + 1) % 4]) == k) else { continue };
            let (x, y, a, b) = (q1[i], q1[(i + 1) % 4], q1[(i + 2) % 4], q1[(i + 3) % 4]);
            let Some(j) = (0..4).find(|j| q2[*j] == y && q2[(j + 1) % 4] == x) else { continue };
            let (c, d) = (q2[(j + 2) % 4], q2[(j + 3) % 4]);
            if [a, b, c, d].iter().any(|z| *z == x || *z == y) || a == c || b == d {
                continue;
            }
            let old = cost(x, 0, &val) + cost(y, 0, &val) + cost(a, 0, &val) + cost(b, 0, &val) + cost(c, 0, &val) + cost(d, 0, &val);
            let n0 = add(qnorm(q1, pos), qnorm(q2, pos));
            let worst = bad(q1, pos).max(bad(q2, pos)).max(60.0);
            let mut best: Option<(i32, [[u32; 4]; 2], (u32, u32))> = None;
            for (na, nb, diag) in [([a, b, x, c], [c, d, y, a], (a, c)), ([b, x, c, d], [d, y, a, b], (b, d))] {
                if edge.contains_key(&key(diag.0, diag.1)) || val[x as usize] <= 3 || val[y as usize] <= 3 {
                    continue;
                }
                let e = cost(x, -1, &val) + cost(y, -1, &val) + cost(diag.0, 1, &val) + cost(diag.1, 1, &val)
                    + [a, b, c, d].iter().filter(|z| **z != diag.0 && **z != diag.1).map(|z| cost(*z, 0, &val)).sum::<i32>();
                if e >= old || bad(na, pos) > worst || bad(nb, pos) > worst || dot(qnorm(na, pos), n0) <= 0.0 || dot(qnorm(nb, pos), n0) <= 0.0 {
                    continue;
                }
                if best.as_ref().is_none_or(|b| e < b.0) {
                    best = Some((e, [na, nb], diag));
                }
            }
            if let Some((_, [na, nb], diag)) = best {
                edge.remove(&k);
                for (f, q) in [(f1, na), (f2, nb)] {
                    let old_q = quads[f];
                    for i in 0..4 {
                        if let Some(l) = edge.get_mut(&key(old_q[i], old_q[(i + 1) % 4])) {
                            l.retain(|z| *z as usize != f);
                        }
                    }
                    quads[f] = q;
                }
                for (f, q) in [(f1, na), (f2, nb)] {
                    for i in 0..4 {
                        edge.entry(key(q[i], q[(i + 1) % 4])).or_default().push(f as u32);
                    }
                }
                edge.retain(|_, l| !l.is_empty());
                val[x as usize] -= 1;
                val[y as usize] -= 1;
                val[diag.0 as usize] += 1;
                val[diag.1 as usize] += 1;
                turned += 1;
                changed = true;
            }
        }
        let mut dead = vec![false; quads.len()];
        let mut remap: Vec<u32> = (0..n as u32).collect();
        let mut touched = vec![false; n];
        for f in 0..quads.len() {
            let q = quads[f];
            if q[3] == u32::MAX || q.iter().any(|v| touched[*v as usize]) {
                continue;
            }
            for s in 0..2 {
                let (p0, p1, p2, p3) = (q[s], q[s + 1], q[(s + 2) % 4], q[(s + 3) % 4]);
                if val[p0 as usize] != 3 || val[p2 as usize] != 3 || border[p0 as usize] || border[p2 as usize] || kind[p0 as usize] > 0 || kind[p2 as usize] > 0 {
                    continue;
                }
                let old = cost(p0, 0, &val) + cost(p2, 0, &val) + cost(p1, 0, &val) + cost(p3, 0, &val);
                let new = cost(p0, 1, &val) + cost(p1, -1, &val) + cost(p3, -1, &val);
                if new >= old || val[p1 as usize] <= 3 || val[p3 as usize] <= 3 {
                    continue;
                }
                pos[p0 as usize] = lerp(pos[p0 as usize], pos[p2 as usize], 0.5);
                remap[p2 as usize] = p0;
                val[p0 as usize] = 4;
                val[p1 as usize] -= 1;
                val[p3 as usize] -= 1;
                dead[f] = true;
                for v in q {
                    touched[v as usize] = true;
                }
                collapsed += 1;
                changed = true;
                break;
            }
        }
        if dead.iter().any(|d| *d) {
            let mut i = 0;
            quads.retain(|_| {
                i += 1;
                !dead[i - 1]
            });
            for q in quads.iter_mut() {
                for v in q.iter_mut() {
                    if *v != u32::MAX {
                        *v = remap[*v as usize];
                    }
                }
                let k = if q[3] == u32::MAX { 3 } else { 4 };
                let mut d: Vec<u32> = Vec::new();
                for v in &q[..k] {
                    if !d.contains(v) {
                        d.push(*v);
                    }
                }
                if d.len() < k {
                    *q = if d.len() == 3 { [d[0], d[1], d[2], u32::MAX] } else { [u32::MAX; 4] };
                }
            }
            quads.retain(|q| q[0] != u32::MAX);
        }
        if !changed {
            break;
        }
    }
    (turned, collapsed)
}
