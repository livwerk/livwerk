use engine_core_base::fm;
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, topo};
use std::collections::BTreeMap;

fn ways() -> Vec<V3> {
    let mut l = Vec::new();
    for x in -1..=1 {
        for y in -1..=1 {
            for z in -1..=1 {
                if x != 0 || y != 0 || z != 0 {
                    l.push(norm([x as f32, y as f32, z as f32]));
                }
            }
        }
    }
    l
}

fn best(n: V3, dirs: &[V3], bias: impl Fn(usize) -> f32) -> u8 {
    (0..dirs.len()).max_by(|a, b| (dot(n, dirs[*a]) + bias(*a)).total_cmp(&(dot(n, dirs[*b]) + bias(*b)))).unwrap_or(0) as u8
}

type Seam = BTreeMap<(u32, u32), Vec<(u32, f32)>>;

fn fitted(pairs: &[(V2, V2, f32)]) -> ([f32; 2], V2) {
    let all: f32 = pairs.iter().map(|p| p.2).sum::<f32>().max(1e-20);
    let mean = |f: &dyn Fn(&(V2, V2, f32)) -> V2| pairs.iter().fold([0f32; 2], |s, p| { let q = f(p); [s[0] + q[0] * p.2 / all, s[1] + q[1] * p.2 / all] });
    let (a, b) = (mean(&|p| p.0), mean(&|p| p.1));
    let (mut c, mut s) = (0f32, 0f32);
    for (p, q, w) in pairs {
        let (x, y) = ([p[0] - a[0], p[1] - a[1]], [q[0] - b[0], q[1] - b[1]]);
        c += w * (x[0] * y[0] + x[1] * y[1]);
        s += w * (x[0] * y[1] - x[1] * y[0]);
    }
    let l = fm::sqrtf(c * c + s * s);
    let r = if l < 1e-20 { [1.0, 0.0] } else { [c / l, s / l] };
    (r, [b[0] - (a[0] * r[0] - a[1] * r[1]), b[1] - (a[0] * r[1] + a[1] * r[0])])
}

const MANY: usize = 500;

pub fn lay(m: &Mesh, from: V2) -> Option<Vec<[V2; 3]>> {
    let (dirs, nt) = (ways(), m.nt());
    let w = crate::solid::joined(&m.pos);
    let face: Vec<V3> = (0..nt).map(|t| m.face_normal(t)).collect();
    let mut around = vec![[0f32; 3]; w.n];
    (0..nt).for_each(|t| m.tri(t).into_iter().for_each(|v| { let c = w.class[v] as usize; around[c] = add(around[c], face[t]); }));
    let own: Vec<V3> = (0..nt).map(|t| {
        let n = norm_or(face[t], Y);
        let soft = norm_or(m.tri(t).into_iter().fold([0f32; 3], |s, v| add(s, norm_or(around[w.class[v] as usize], Y))), n);
        if dot(n, soft) > 0.9 { soft } else { n }
    }).collect();
    let halves = topo::halves(&m.idx, &w.class);
    let near = topo::neighbors(nt, &halves);
    let mut label: Vec<u8> = own.iter().map(|n| best(*n, &dirs, |_| 0.0)).collect();
    for _ in 0..6 {
        label = (0..nt).map(|t| best(own[t], &dirs, |k| near[t].iter().filter(|j| **j != u32::MAX && label[**j as usize] as usize == k).count() as f32 * 0.02)).collect();
    }
    let mut up: Vec<u32> = (0..nt as u32).collect();
    fn root(up: &mut [u32], mut t: u32) -> u32 {
        while up[t as usize] != t {
            up[t as usize] = up[up[t as usize] as usize];
            t = up[t as usize];
        }
        t
    }
    let pairs: Vec<&[topo::Half]> = halves.chunk_by(|a, b| a.lo == b.lo && a.hi == b.hi).filter(|g| g.len() == 2).collect();
    for g in &pairs {
        let (a, b) = (g[0].tri, g[1].tri);
        if label[a as usize] == label[b as usize] {
            let (a, b) = (root(&mut up, a), root(&mut up, b));
            up[a.max(b) as usize] = a.min(b);
        }
    }
    let of: Vec<u32> = (0..nt as u32).map(|t| root(&mut up, t)).collect();
    if of.iter().enumerate().filter(|(t, r)| *t as u32 == **r).count() > MANY {
        return None;
    }
    let frames: Vec<(V3, V3)> = dirs.iter().map(|d| { let u = if d[1].abs() > 0.99 { X } else { norm(cross(Y, *d)) }; (u, cross(*d, u)) }).collect();
    let flat = |c: u32, p: V3| -> V2 { let (u, v) = frames[label[c as usize] as usize]; [dot(p, u), dot(p, v)] };
    let mut at = vec![[0f32; 3]; w.n];
    (0..m.nv()).for_each(|v| at[w.class[v] as usize] = m.pos[v]);
    let mut seams: BTreeMap<u32, Seam> = BTreeMap::new();
    for g in &pairs {
        let (a, b) = (of[g[0].tri as usize], of[g[1].tri as usize]);
        if a != b && dot(own[g[0].tri as usize], own[g[1].tri as usize]) > 0.5 {
            let long = dist(at[g[0].lo as usize], at[g[0].hi as usize]);
            for (x, y) in [(a, b), (b, a)] {
                seams.entry(x).or_default().entry((x, y)).or_default().extend([(g[0].lo, long), (g[0].hi, long)]);
            }
        }
    }
    let mut size: BTreeMap<u32, f32> = BTreeMap::new();
    (0..nt).for_each(|t| *size.entry(of[t]).or_default() += len(face[t]));
    let mut order: Vec<(u32, f32)> = size.into_iter().collect();
    order.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let mut put: BTreeMap<u32, ([f32; 2], V2)> = BTreeMap::new();
    let go = |c: u32, p: V3, put: &BTreeMap<u32, ([f32; 2], V2)>| -> V2 { let (q, (r, s)) = (flat(c, p), put[&c]); [q[0] * r[0] - q[1] * r[1] + s[0], q[0] * r[1] + q[1] * r[0] + s[1]] };
    for (first, _) in &order {
        if put.contains_key(first) {
            continue;
        }
        put.insert(*first, ([1.0, 0.0], from));
        loop {
            let mut open: BTreeMap<u32, (f32, Vec<(u32, u32, f32)>)> = BTreeMap::new();
            for (c, l) in seams.iter().filter(|x| put.contains_key(x.0)) {
                for ((_, to), edge) in l.iter().filter(|x| !put.contains_key(&x.0.1)) {
                    let e = open.entry(*to).or_default();
                    e.0 += edge.iter().map(|x| x.1).sum::<f32>();
                    e.1.extend(edge.iter().map(|x| (*c, x.0, x.1)));
                }
            }
            let Some((to, (_, edge))) = open.into_iter().max_by(|a, b| a.1.0.total_cmp(&b.1.0).then(b.0.cmp(&a.0))) else { break };
            let pairs: Vec<(V2, V2, f32)> = edge.iter().map(|(c, v, l)| (flat(to, at[*v as usize]), go(*c, at[*v as usize], &put), *l)).collect();
            put.insert(to, fitted(&pairs));
        }
    }
    Some((0..nt).map(|t| m.tri_pos(t).map(|p| go(of[t], p, &put))).collect())
}

pub fn bent(m: &Mesh) -> bool {
    let (mut all, mut off) = (0f32, 0f32);
    for t in 0..m.nt() {
        let n = m.face_normal(t);
        let l = len(n);
        all += l;
        if n.iter().fold(0f32, |s, x| s.max(x.abs())) < l * 0.93 {
            off += l;
        }
    }
    off > all * 0.12
}
