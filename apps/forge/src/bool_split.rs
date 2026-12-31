use crate::bool_isect::{P3, Points, axis, dot, lerp, sub, to2};
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub struct Piece {
    pub tris: Vec<[u32; 3]>,
    pub cuts: Vec<[u32; 2]>,
    pub dangling: usize,
}

fn ekey(a: u32, b: u32) -> (u32, u32) {
    if a < b { (a, b) } else { (b, a) }
}

fn on_seg(pts: &Points, a: u32, b: u32, p: u32) -> Option<f64> {
    let (pa, pb, pp) = (pts.p[a as usize], pts.p[b as usize], pts.p[p as usize]);
    let ev = sub(pb, pa);
    let l2 = dot(ev, ev);
    if l2 == 0.0 {
        return None;
    }
    let d = sub(pp, pa);
    let t = dot(d, ev) / l2;
    let tol = pts.eps * 4.0;
    let along = t * l2.sqrt();
    if along <= tol || along >= l2.sqrt() - tol {
        return None;
    }
    let off = sub(d, [ev[0] * t, ev[1] * t, ev[2] * t]);
    (dot(off, off) <= tol * tol).then_some(t)
}

pub fn edge_points(pts: &Points, tris: &[[u32; 3]], segs: &[Vec<[u32; 2]>]) -> HashMap<(u32, u32), Vec<u32>> {
    let mut out: HashMap<(u32, u32), Vec<u32>> = HashMap::new();
    for (t, c) in tris.iter().enumerate() {
        for s in &segs[t] {
            for &p in s {
                if c.contains(&p) {
                    continue;
                }
                for k in 0..3 {
                    let (a, b) = ekey(c[k], c[(k + 1) % 3]);
                    if on_seg(pts, a, b, p).is_some() {
                        let list = out.entry((a, b)).or_default();
                        if !list.contains(&p) {
                            list.push(p);
                        }
                        break;
                    }
                }
            }
        }
    }
    out
}

fn cr(o: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}

fn ang_cmp(d1: [f64; 2], d2: [f64; 2]) -> std::cmp::Ordering {
    let half = |d: [f64; 2]| if d[1] > 0.0 || (d[1] == 0.0 && d[0] > 0.0) { 0 } else { 1 };
    half(d1).cmp(&half(d2)).then_with(|| 0.0f64.total_cmp(&(d1[0] * d2[1] - d1[1] * d2[0])))
}

fn point_in(p: &[[f64; 2]], ring: &[u32], q: [f64; 2]) -> bool {
    let n = ring.len();
    let mut inside = false;
    for i in 0..n {
        let (a, b) = (p[ring[i] as usize], p[ring[(i + 1) % n] as usize]);
        if (a[1] > q[1]) != (b[1] > q[1]) && q[0] < a[0] + (q[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
            inside = !inside;
        }
    }
    inside
}

pub fn split(pts: &mut Points, c: [u32; 3], n: P3, segs: &[[u32; 2]], edge_pts: &HashMap<(u32, u32), Vec<u32>>) -> Piece {
    let on_edges: Vec<&Vec<u32>> = (0..3).filter_map(|k| edge_pts.get(&ekey(c[k], c[(k + 1) % 3]))).collect();
    if segs.is_empty() && on_edges.is_empty() {
        return Piece { tris: vec![c], cuts: Vec::new(), dangling: 0 };
    }
    let ax = axis(n);
    let flip = n[ax] < 0.0;
    let mut segs: Vec<[u32; 2]> = segs.iter().filter(|s| s[0] != s[1]).map(|s| if s[0] < s[1] { *s } else { [s[1], s[0]] }).collect();
    segs.sort_unstable();
    segs.dedup();
    let mut extra: Vec<u32> = Vec::new();
    for i in 0..segs.len() {
        for j in i + 1..segs.len() {
            let [a, b] = segs[i];
            let [cc, d] = segs[j];
            if a == cc || a == d || b == cc || b == d {
                continue;
            }
            let [pa, pb, pc, pd] = [a, b, cc, d].map(|x| to2(pts.p[x as usize], ax, flip));
            let (d1, d2, d3, d4) = (cr(pc, pd, pa), cr(pc, pd, pb), cr(pa, pb, pc), cr(pa, pb, pd));
            if d1 * d2 < 0.0 && d3 * d4 < 0.0 {
                let q = lerp(pts.p[a as usize], pts.p[b as usize], d1 / (d1 - d2));
                extra.push(pts.add(q));
            }
        }
    }
    let mut all: Vec<u32> = c.to_vec();
    for l in &on_edges {
        all.extend(l.iter().copied());
    }
    for s in &segs {
        all.extend(s.iter().copied());
    }
    all.extend(extra.iter().copied());
    all.sort_unstable();
    all.dedup();
    let mut edges: BTreeSet<(u32, u32)> = BTreeSet::new();
    let mut cuts: BTreeSet<(u32, u32)> = BTreeSet::new();
    for k in 0..3 {
        let (a, b) = (c[k], c[(k + 1) % 3]);
        let mut on: Vec<(f64, u32)> = all.iter().filter(|p| !c.contains(p)).filter_map(|&p| on_seg(pts, a, b, p).map(|t| (t, p))).collect();
        on.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)));
        let mut chain = vec![a];
        chain.extend(on.iter().map(|x| x.1));
        chain.push(b);
        for w in chain.windows(2) {
            if w[0] != w[1] {
                edges.insert(ekey(w[0], w[1]));
            }
        }
    }
    for s in &segs {
        let mut on: Vec<(f64, u32)> = all.iter().filter_map(|&p| on_seg(pts, s[0], s[1], p).map(|t| (t, p))).collect();
        on.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)));
        let mut chain = vec![s[0]];
        chain.extend(on.iter().map(|x| x.1));
        chain.push(s[1]);
        for w in chain.windows(2) {
            if w[0] != w[1] {
                edges.insert(ekey(w[0], w[1]));
                cuts.insert(ekey(w[0], w[1]));
            }
        }
    }
    let mut deg: BTreeMap<u32, u32> = BTreeMap::new();
    for &(a, b) in &edges {
        *deg.entry(a).or_default() += 1;
        *deg.entry(b).or_default() += 1;
    }
    let mut removed = 0;
    loop {
        let dangling: Vec<(u32, u32)> = edges.iter().copied().filter(|(a, b)| deg[a] < 2 || deg[b] < 2).collect();
        if dangling.is_empty() {
            break;
        }
        for e in dangling {
            removed += 1;
            edges.remove(&e);
            *deg.get_mut(&e.0).unwrap() -= 1;
            *deg.get_mut(&e.1).unwrap() -= 1;
        }
    }
    cuts.retain(|e| edges.contains(e));
    let ids: Vec<u32> = deg.iter().filter(|(_, d)| **d > 0).map(|(v, _)| *v).collect();
    let local: HashMap<u32, u32> = ids.iter().enumerate().map(|(i, v)| (*v, i as u32)).collect();
    let p2: Vec<[f64; 2]> = ids.iter().map(|v| to2(pts.p[*v as usize], ax, flip)).collect();
    let mut nb: Vec<Vec<u32>> = vec![Vec::new(); ids.len()];
    for &(a, b) in &edges {
        let (la, lb) = (local[&a], local[&b]);
        nb[la as usize].push(lb);
        nb[lb as usize].push(la);
    }
    for (v, list) in nb.iter_mut().enumerate() {
        let o = p2[v];
        list.sort_by(|x, y| ang_cmp(sub2(p2[*x as usize], o), sub2(p2[*y as usize], o)).then(x.cmp(y)));
    }
    let mut seen: BTreeSet<(u32, u32)> = BTreeSet::new();
    let mut cycles: Vec<Vec<u32>> = Vec::new();
    for u0 in 0..ids.len() as u32 {
        for &v0 in &nb[u0 as usize] {
            if seen.contains(&(u0, v0)) {
                continue;
            }
            let (mut u, mut v) = (u0, v0);
            let mut cyc = Vec::new();
            for _ in 0..4 * edges.len() + 8 {
                seen.insert((u, v));
                cyc.push(u);
                let list = &nb[v as usize];
                let at = list.iter().position(|x| *x == u).unwrap_or(0);
                let w = list[(at + list.len() - 1) % list.len()];
                (u, v) = (v, w);
                if (u, v) == (u0, v0) {
                    break;
                }
            }
            cycles.push(cyc);
        }
    }
    let area = |r: &[u32]| -> f64 {
        let n = r.len();
        (0..n).map(|i| {
            let (a, b) = (p2[r[i] as usize], p2[r[(i + 1) % n] as usize]);
            a[0] * b[1] - b[0] * a[1]
        }).sum()
    };
    let Some(&c0) = local.get(&c[0]) else { return Piece { tris: vec![c], cuts: Vec::new(), dangling: removed } };
    let (faces, holes): (Vec<(Vec<u32>, f64)>, Vec<(Vec<u32>, f64)>) = cycles.into_iter().map(|r| {
        let a = area(&r);
        (r, a)
    }).filter(|(r, a)| {
        let outer = *a < 0.0 && r.iter().any(|x| *x == c0) && r.len() >= 3 && {
            let n = r.len();
            (0..n).any(|i| r[(i + 1) % n] == c0 && on_seg_local(&ids, pts, c, r[i]))
        };
        !outer && *a != 0.0
    }).partition(|(_, a)| *a > 0.0);
    let mut owned: Vec<Vec<Vec<u32>>> = vec![Vec::new(); faces.len()];
    for (h, _) in &holes {
        let q = p2[h[0] as usize];
        let best = faces.iter().enumerate().filter(|(_, (f, _))| !f.iter().any(|x| h.contains(x)) && point_in(&p2, f, q)).min_by(|x, y| x.1.1.total_cmp(&y.1.1).then(x.0.cmp(&y.0)));
        if let Some((i, _)) = best {
            owned[i].push(h.clone());
        }
    }
    let mut tris = Vec::new();
    for (i, (f, _)) in faces.iter().enumerate() {
        for t in crate::bool_tri::triangulate(&p2, f, &owned[i]) {
            tris.push(t.map(|x| ids[x as usize]));
        }
    }
    Piece { tris, cuts: cuts.into_iter().map(|(a, b)| [a, b]).collect(), dangling: removed }
}

fn sub2(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0] - b[0], a[1] - b[1]]
}

fn on_seg_local(ids: &[u32], pts: &Points, c: [u32; 3], v: u32) -> bool {
    let g = ids[v as usize];
    g == c[1] || on_seg(pts, c[0], c[1], g).is_some()
}
