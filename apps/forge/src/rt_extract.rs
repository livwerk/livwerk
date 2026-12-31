use crate::rt_field::{Cons, compat_idx, compat_o};
use crate::rt_graph::Level;
use engine_core_base::fm;
use engine_core_mesh::v::*;

pub struct Graph {
    pub pos: Vec<V3>,
    pub nrm: Vec<V3>,
    pub kind: Vec<u8>,
    pub open: Vec<bool>,
    pub edges: Vec<[u32; 2]>,
}

fn find(uf: &mut [u32], mut a: u32) -> u32 {
    while uf[a as usize] != a {
        uf[a as usize] = uf[uf[a as usize] as usize];
        a = uf[a as usize];
    }
    a
}

pub fn graph(l: &Level, o: &[V3], q: &[V3], cons: &[Cons], s: f32, fixed: Option<&std::collections::BTreeMap<(u32, u32), u8>>) -> Graph {
    let n = l.len();
    let mut uf: Vec<u32> = (0..n as u32).collect();
    let mut links: Vec<(u32, u32)> = Vec::new();
    for i in 0..n {
        for &(j, _) in l.adj(i) {
            let j = j as usize;
            if j <= i {
                continue;
            }
            let step = match fixed {
                Some(m) => m.get(&(i as u32, j as u32)).copied().unwrap_or(2) as i32,
                None => {
                    let (oi, oj) = compat_o(o[i], l.n[i], o[j], l.n[j]);
                    let (a, b, _) = compat_idx(l.p[i], l.n[i], q[i], oi, l.p[j], l.n[j], q[j], oj, s);
                    (a[0] - b[0]).abs() + (a[1] - b[1]).abs()
                }
            };
            match step {
                0 => {
                    let (ra, rb) = (find(&mut uf, i as u32), find(&mut uf, j as u32));
                    if ra != rb {
                        uf[ra.max(rb) as usize] = ra.min(rb);
                    }
                }
                1 => links.push((i as u32, j as u32)),
                _ => {}
            }
        }
    }
    let mut id = vec![u32::MAX; n];
    let mut class = vec![0u32; n];
    let mut count = 0u32;
    for i in 0..n {
        let r = find(&mut uf, i as u32) as usize;
        if id[r] == u32::MAX {
            id[r] = count;
            count += 1;
        }
        class[i] = id[r];
    }
    let m = count as usize;
    let mut kind = vec![0u8; m];
    let mut open = vec![false; m];
    for i in 0..n {
        let c = class[i] as usize;
        kind[c] = kind[c].max(cons[i].kind);
        open[c] |= cons[i].open;
    }
    let (mut sp, mut sw, mut sn) = (vec![[0f32; 3]; m], vec![0f32; m], vec![[0f32; 3]; m]);
    for i in 0..n {
        let c = class[i] as usize;
        let w = l.a[i].max(1e-30);
        sn[c] = madd(sn[c], l.n[i], w);
        if cons[i].kind == kind[c] {
            sp[c] = madd(sp[c], q[i], w);
            sw[c] += w;
        }
    }
    let pos: Vec<V3> = (0..m).map(|c| mul(sp[c], 1.0 / sw[c])).collect();
    let nrm: Vec<V3> = sn.iter().map(|v| norm_or(*v, Y)).collect();
    let mut edges: Vec<[u32; 2]> = links
        .iter()
        .map(|(i, j)| (class[*i as usize], class[*j as usize]))
        .filter(|(a, b)| a != b)
        .map(|(a, b)| [a.min(b), a.max(b)])
        .collect();
    edges.sort_unstable();
    edges.dedup();
    Graph { pos, nrm, kind, open, edges }
}

pub fn rings(g: &Graph) -> Vec<Vec<u32>> {
    let mut nb: Vec<Vec<(f32, u32)>> = vec![Vec::new(); g.pos.len()];
    for e in &g.edges {
        for (a, b) in [(e[0], e[1]), (e[1], e[0])] {
            let n = g.nrm[a as usize];
            let (t1, d) = (perp(n), sub(g.pos[b as usize], g.pos[a as usize]));
            let t2 = cross(n, t1);
            nb[a as usize].push((fm::atan2f(dot(d, t2), dot(d, t1)), b));
        }
    }
    nb.into_iter()
        .map(|mut v| {
            v.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)));
            v.into_iter().map(|x| x.1).collect()
        })
        .collect()
}

pub fn faces(rings: &[Vec<u32>], max_len: usize) -> Vec<Vec<u32>> {
    let start: Vec<usize> = rings.iter().scan(0usize, |s, r| { let x = *s; *s += r.len(); Some(x) }).collect();
    let total: usize = rings.iter().map(|r| r.len()).sum();
    let mut used = vec![false; total];
    let slot = |a: u32, b: u32| -> Option<usize> { rings[a as usize].iter().position(|x| *x == b).map(|k| start[a as usize] + k) };
    let mut out: Vec<Vec<u32>> = Vec::new();
    for a in 0..rings.len() as u32 {
        for k in 0..rings[a as usize].len() {
            if used[start[a as usize] + k] {
                continue;
            }
            let b = rings[a as usize][k];
            let mut face = vec![a];
            let mut path = vec![start[a as usize] + k];
            let (mut prev, mut cur) = (a, b);
            let mut closed = false;
            while face.len() <= max_len {
                face.push(cur);
                let r = &rings[cur as usize];
                let Some(back) = r.iter().position(|x| *x == prev) else { break };
                let next = r[(back + r.len() - 1) % r.len()];
                let Some(sl) = slot(cur, next) else { break };
                if used[sl] {
                    break;
                }
                path.push(sl);
                if next == a {
                    closed = true;
                    break;
                }
                (prev, cur) = (cur, next);
            }
            if closed && face.len() >= 3 && face.len() <= max_len && !face[1..].contains(&a) {
                let mut uniq = face.clone();
                uniq.sort_unstable();
                uniq.dedup();
                if uniq.len() == face.len() {
                    for sl in path {
                        used[sl] = true;
                    }
                    out.push(face);
                }
            }
        }
    }
    out
}
