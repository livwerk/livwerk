use crate::tree::*;
use engine_core_mesh::{Mesh, chan::Morph, v::V3};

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

pub fn ages(nodes: &[Node], m: &mut Mesh, wood: usize, height: f64, many: u32) {
    let mut deep = vec![0f64; nodes.len()];
    for i in 0..nodes.len() {
        if let Some(u) = nodes[i].up {
            deep[i] = deep[u] + len(sub(nodes[i].p, nodes[u].p));
        }
    }
    let full = nodes.iter().zip(&deep).filter(|(n, _)| !n.off).fold(1e-6, |a: f64, (_, d)| a.max(*d));
    let own: Vec<u32> = { let find = closest(nodes, height * 0.06); crate::par::rows(m.pos.len().div_ceil(1024) as u32, &|y| m.pos[y as usize * 1024..].iter().take(1024).map(|p| find(p.map(|v| v as f64)) as u32).collect::<Vec<_>>()).into_iter().flatten().collect() };
    for k in 0..many {
        let age = (k as f64 + 0.5) / many as f64;
        let front = full * age.powf(0.85);
        let at: Vec<P> = (0..nodes.len()).map(|mut i| {
            while let Some(u) = nodes[i].up.filter(|_| deep[i] > front) {
                if deep[u] <= front {
                    return mix(nodes[u].p, nodes[i].p, (front - deep[u]) / (deep[i] - deep[u]).max(1e-9));
                }
                i = u;
            }
            nodes[i].p
        }).collect();
        let dpos: Vec<V3> = m.pos.iter().zip(&own).enumerate().map(|(j, (p, i))| {
            let (i, v) = (*i as usize, p.map(|v| v as f64));
            let left = (front - deep[i]) / full;
            let (mid, size) = if j < wood {
                (at[i], (left * 2.0).clamp(0.0, 1.0).powf(0.7) * (0.3 + 0.7 * age))
            } else {
                (mix(at[i], nodes[i].p, 0.06 + 0.3 * age), smooth(-0.75, 0.0, left) * (0.3 + 0.5 * age) + smooth(0.0, 0.14, left) * (0.7 - 0.5 * age))
            };
            sub(add(mid, sub(v, nodes[i].p), size), v).map(|x| x as f32)
        }).collect();
        m.morphs.push(Morph { name: format!("grow{k}"), dpos, dnrm: Vec::new(), weight: 0.0 });
    }
}
