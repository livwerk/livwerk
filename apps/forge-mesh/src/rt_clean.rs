use crate::rt_extract::Graph;
use engine_core_base::fm;
use engine_core_mesh::v::*;

fn find(uf: &mut [u32], mut a: u32) -> u32 {
    while uf[a as usize] != a {
        uf[a as usize] = uf[uf[a as usize] as usize];
        a = uf[a as usize];
    }
    a
}

pub fn graph(g: &Graph, s: f32) -> Graph {
    let n = g.pos.len();
    let mut uf: Vec<u32> = (0..n as u32).collect();
    let mut short: Vec<(f32, u32, u32)> = g.edges.iter().map(|e| (dist(g.pos[e[0] as usize], g.pos[e[1] as usize]), e[0], e[1])).filter(|x| x.0 < 0.35 * s).collect();
    short.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)).then(x.2.cmp(&y.2)));
    for (_, a, b) in short {
        let (ra, rb) = (find(&mut uf, a), find(&mut uf, b));
        if ra != rb {
            uf[ra.max(rb) as usize] = ra.min(rb);
        }
    }
    let mut id = vec![u32::MAX; n];
    let mut m = 0u32;
    let mut class = vec![0u32; n];
    for i in 0..n {
        let r = find(&mut uf, i as u32) as usize;
        if id[r] == u32::MAX {
            id[r] = m;
            m += 1;
        }
        class[i] = id[r];
    }
    let m = m as usize;
    let mut kind = vec![0u8; m];
    let mut open = vec![false; m];
    for i in 0..n {
        kind[class[i] as usize] = kind[class[i] as usize].max(g.kind[i]);
        open[class[i] as usize] |= g.open[i];
    }
    let (mut sp, mut sc, mut sn) = (vec![[0f32; 3]; m], vec![0f32; m], vec![[0f32; 3]; m]);
    for i in 0..n {
        let c = class[i] as usize;
        sn[c] = add(sn[c], g.nrm[i]);
        if g.kind[i] == kind[c] {
            sp[c] = add(sp[c], g.pos[i]);
            sc[c] += 1.0;
        }
    }
    let mut pos: Vec<V3> = (0..m).map(|c| mul(sp[c], 1.0 / sc[c])).collect();
    let mut nrm: Vec<V3> = sn.iter().map(|v| norm_or(*v, Y)).collect();
    let mut nb: Vec<Vec<u32>> = vec![Vec::new(); m];
    for e in &g.edges {
        let (a, b) = (class[e[0] as usize], class[e[1] as usize]);
        if a != b && !nb[a as usize].contains(&b) {
            nb[a as usize].push(b);
            nb[b as usize].push(a);
        }
    }
    let mut alive = vec![true; m];
    let mut queue: Vec<u32> = (0..m as u32).collect();
    while let Some(v) = queue.pop() {
        let v = v as usize;
        if !alive[v] || kind[v] == 2 {
            continue;
        }
        match nb[v].len() {
            0 => alive[v] = false,
            1 => {
                let w = nb[v][0];
                nb[w as usize].retain(|x| *x as usize != v);
                nb[v].clear();
                alive[v] = false;
                queue.push(w);
            }
            2 => {
                let (a, b) = (nb[v][0], nb[v][1]);
                nb[a as usize].retain(|x| *x as usize != v);
                nb[b as usize].retain(|x| *x as usize != v);
                if !nb[a as usize].contains(&b) {
                    nb[a as usize].push(b);
                    nb[b as usize].push(a);
                }
                nb[v].clear();
                alive[v] = false;
                queue.push(a);
                queue.push(b);
            }
            _ => {}
        }
    }
    let mut map = vec![u32::MAX; m];
    let mut k = 0u32;
    for v in 0..m {
        if alive[v] {
            map[v] = k;
            k += 1;
        }
    }
    let mut edges: Vec<[u32; 2]> = Vec::new();
    for v in 0..m {
        for &w in &nb[v] {
            if alive[v] && alive[w as usize] && (v as u32) < w {
                edges.push([map[v], map[w as usize]]);
            }
        }
    }
    edges.sort_unstable();
    edges.dedup();
    let keep = |x: &mut Vec<V3>| {
        let mut i = 0;
        x.retain(|_| {
            i += 1;
            alive[i - 1]
        })
    };
    keep(&mut pos);
    keep(&mut nrm);
    let mut i = 0;
    kind.retain(|_| {
        i += 1;
        alive[i - 1]
    });
    let mut i = 0;
    open.retain(|_| {
        i += 1;
        alive[i - 1]
    });
    Graph { pos, nrm, kind, open, edges }
}

pub fn fix_faces(polys: &mut Vec<Vec<u32>>, g: &Graph, open: &[bool]) -> (usize, usize) {
    let newell = |f: &[u32]| {
        let mut n = [0f32; 3];
        for i in 0..f.len() {
            let (a, b) = (g.pos[f[i] as usize], g.pos[f[(i + 1) % f.len()] as usize]);
            n = add(n, cross(a, b));
        }
        n
    };
    let before = polys.len();
    polys.retain(|f| {
        let vn = f.iter().fold([0f32; 3], |s, v| add(s, g.nrm[*v as usize]));
        dot(newell(f), vn) > 0.0
    });
    let dropped = before - polys.len();
    let mut half: Vec<(u32, u32)> = Vec::new();
    for f in polys.iter() {
        for i in 0..f.len() {
            half.push((f[i], f[(i + 1) % f.len()]));
        }
    }
    half.sort_unstable();
    let has = |a: u32, b: u32| half.binary_search(&(a, b)).is_ok();
    let mut next: Vec<(u32, u32)> = half.iter().filter(|(a, b)| !has(*b, *a)).map(|(a, b)| (*b, *a)).collect();
    next.sort_unstable();
    let mut used = vec![false; next.len()];
    let mut filled = 0;
    for s in 0..next.len() {
        if used[s] {
            continue;
        }
        let mut loop_v = vec![next[s].0];
        let mut cur = s;
        let mut ok = false;
        while loop_v.len() <= 64 {
            used[cur] = true;
            let b = next[cur].1;
            if b == loop_v[0] {
                ok = true;
                break;
            }
            loop_v.push(b);
            let k = next.partition_point(|x| x.0 < b);
            match (k..next.len()).take_while(|i| next[*i].0 == b).find(|i| !used[*i]) {
                Some(i) => cur = i,
                None => break,
            }
        }
        if !ok || loop_v.len() < 3 {
            continue;
        }
        let on_open = loop_v.iter().filter(|v| open[**v as usize]).count();
        if on_open * 2 > loop_v.len() {
            continue;
        }
        let mut uniq = loop_v.clone();
        uniq.sort_unstable();
        uniq.dedup();
        if uniq.len() == loop_v.len() {
            polys.push(loop_v);
            filled += 1;
        }
    }
    (dropped, filled)
}

fn corner(a: V3, b: V3, c: V3) -> f32 {
    let (u, v) = (norm_or(sub(a, b), X), norm_or(sub(c, b), Y));
    fm::acosf(dot(u, v).clamp(-1.0, 1.0)).to_degrees()
}

pub fn pair_tris(polys: &mut Vec<Vec<u32>>, pos: &[V3]) -> usize {
    let mut half: Vec<(u32, u32, u32)> = Vec::new();
    for (f, p) in polys.iter().enumerate() {
        if p.len() == 3 {
            for i in 0..3 {
                half.push((p[i], p[(i + 1) % 3], f as u32));
            }
        }
    }
    half.sort_unstable();
    let mut cand: Vec<(f32, u32, u32, [u32; 4])> = Vec::new();
    for &(a, b, f) in &half {
        let Ok(k) = half.binary_search_by(|x| (x.0, x.1).cmp(&(b, a))) else { continue };
        let g = half[k].2;
        if g <= f {
            continue;
        }
        let u = *polys[f as usize].iter().find(|x| **x != a && **x != b).unwrap();
        let w = *polys[g as usize].iter().find(|x| **x != a && **x != b).unwrap();
        if u == w {
            continue;
        }
        let q = [u, a, w, b];
        let p = q.map(|v| pos[v as usize]);
        let angs: Vec<f32> = (0..4).map(|i| corner(p[(i + 3) % 4], p[i], p[(i + 1) % 4])).collect();
        if angs.iter().any(|x| !(35.0..=145.0).contains(x)) {
            continue;
        }
        cand.push((angs.iter().map(|x| (x - 90.0).abs()).fold(0f32, f32::max), f, g, q));
    }
    cand.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)).then(x.2.cmp(&y.2)));
    let mut used = vec![false; polys.len()];
    let mut merged: Vec<Vec<u32>> = Vec::new();
    for (_, f, g, q) in cand {
        if !used[f as usize] && !used[g as usize] {
            used[f as usize] = true;
            used[g as usize] = true;
            merged.push(q.to_vec());
        }
    }
    let n = merged.len();
    let mut i = 0;
    polys.retain(|_| {
        i += 1;
        !used[i - 1]
    });
    polys.extend(merged);
    n
}
