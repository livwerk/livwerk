use crate::tree::*;
use engine_core_mesh::{Mesh, chan::Morph, v, v::V3};

fn closest(nodes: &[Node], cell: f64) -> impl Fn(P) -> usize + Sync + '_ {
    let key = move |p: P| p.map(|v| (v / cell).floor() as i64);
    let mut map = std::collections::HashMap::<[i64; 3], Vec<usize>>::new();
    nodes.iter().enumerate().filter(|(_, n)| !n.off).for_each(|(i, n)| map.entry(key(n.p)).or_default().push(i));
    move |p| {
        let k = key(p);
        let gap = |i: usize| len(sub(p, nodes[i].p)) - nodes[i].r;
        let pick = |all: &mut dyn Iterator<Item = usize>| all.map(|i| (i, gap(i))).reduce(|a, b| if b.1 < a.1 { b } else { a }).map(|x| x.0);
        pick(&mut (0..27).flat_map(|n| map.get(&[k[0] + n / 9 - 1, k[1] + n / 3 % 3 - 1, k[2] + n % 3 - 1]).into_iter().flatten().copied())).or_else(|| pick(&mut (0..nodes.len()).filter(|i| !nodes[*i].off))).unwrap_or(0)
    }
}

pub fn outward(pos: &[V3], of: impl Fn(usize) -> f32) -> Vec<V3> {
    let (sum, all) = pos.iter().enumerate().fold(([0.0; 3], 1e-9), |(s, n), (i, p)| (v::add(s, v::mul(*p, of(i))), n + of(i)));
    let mid = v::mul(sum, 1.0 / all);
    pos.iter().map(|p| v::norm_or(v::sub(*p, mid), v::Y)).collect()
}

pub fn ages(nodes: &[Node], m: &mut Mesh, leaf: std::ops::Range<usize>, round: f32, height: f64, many: u32) {
    let mut deep = vec![0f64; nodes.len()];
    for i in 0..nodes.len() {
        if let Some(u) = nodes[i].up {
            deep[i] = deep[u] + len(sub(nodes[i].p, nodes[u].p));
        }
    }
    let full = nodes.iter().zip(&deep).filter(|(n, _)| !n.off).fold(1e-6, |a: f64, (_, d)| a.max(*d));
    let mut head: Vec<u32> = (0..m.pos.len() as u32).collect();
    for t in (0..m.nt()).map(|t| m.tri(t)).filter(|t| leaf.contains(&t[0])) {
        let first = t.iter().map(|k| head[*k]).min().unwrap_or(0);
        t.iter().for_each(|k| head[*k] = first);
    }
    let own: Vec<u32> = { let find = closest(nodes, height * 0.06); crate::par::rows(head.len().div_ceil(1024) as u32, &|y| head[y as usize * 1024..].iter().take(1024).map(|k| find(m.pos[*k as usize].map(|v| v as f64)) as u32).collect::<Vec<_>>()).into_iter().flatten().collect() };
    let was = outward(&m.pos[leaf.clone()], |_| 1.0);
    for k in 0..many {
        let age = (k as f64 + 0.5) / many as f64;
        let (front, young) = (full * (0.45 + 0.55 * age.powf(0.85)), 0.2 + 0.8 * age);
        let at: Vec<P> = (0..nodes.len()).map(|mut i| {
            while let Some(u) = nodes[i].up.filter(|_| deep[i] > front) {
                if deep[u] <= front {
                    return mix(nodes[u].p, nodes[i].p, (front - deep[u]) / (deep[i] - deep[u]).max(1e-9));
                }
                i = u;
            }
            nodes[i].p
        }).collect();
        let size: Vec<f64> = own.iter().enumerate().map(|(j, i)| {
            let left = (front - deep[*i as usize]) / full;
            if !leaf.contains(&j) {
                (left * 3.0).clamp(0.0, 1.0).powf(0.7) * (0.4 + 0.6 * age)
            } else if crate::grow::rnd(head[j], 7) as f64 > 0.3 + 0.7 * age {
                0.0
            } else {
                smooth(-0.5, 0.02, left) / young.sqrt()
            }
        }).collect();
        let pos: Vec<V3> = m.pos.iter().zip(&own).zip(&size).enumerate().map(|(j, ((p, i), size))| {
            let node = nodes[*i as usize].p;
            let mid = mix(at[*i as usize], node, if leaf.contains(&j) { 0.15 } else { 0.0 });
            mul(add(mid, sub(p.map(|v| v as f64), node), *size), young).map(|x| x as f32)
        }).collect();
        let mut dnrm = vec![[0.0; 3]; pos.len()];
        for ((j, now), was) in leaf.clone().zip(outward(&pos[leaf.clone()], |j| size[leaf.start + j] as f32)).zip(&was) {
            let n = m.nrm[j];
            dnrm[j] = v::sub(v::norm_or(v::add(n, v::mul(v::sub(now, *was), round)), n), n);
        }
        let dpos = pos.iter().zip(&m.pos).map(|(a, b)| v::sub(*a, *b)).collect();
        m.morphs.push(Morph { name: format!("grow{k}"), dpos, dnrm, weight: 0.0 });
    }
}
