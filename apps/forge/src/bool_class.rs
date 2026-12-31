use crate::bool_isect::{Cuts, P3, Points, Soup, axis, cross, dot, sub, to2};
use engine_core_base::fm;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Op {
    Union,
    Subtract,
    Intersect,
}

pub struct Frag {
    pub tri: u32,
    pub v: [u32; 3],
}

fn find(p: &mut [u32], mut x: u32) -> u32 {
    while p[x as usize] != x {
        p[x as usize] = p[p[x as usize] as usize];
        x = p[x as usize];
    }
    x
}

fn winding(pts: &Points, s: &Soup, q: P3) -> f64 {
    let mut w = 0.0;
    for t in &s.tri {
        let [a, b, c] = t.map(|i| sub(pts.p[i as usize], q));
        let (la, lb, lc) = (dot(a, a).sqrt(), dot(b, b).sqrt(), dot(c, c).sqrt());
        let det = dot(a, cross(b, c));
        let den = la * lb * lc + dot(a, b) * lc + dot(a, c) * lb + dot(b, c) * la;
        w += 2.0 * fm::atan2(det, den);
    }
    w / (4.0 * fm::PI)
}

fn centroid(pts: &Points, v: [u32; 3]) -> P3 {
    let [a, b, c] = v.map(|i| pts.p[i as usize]);
    [0, 1, 2].map(|k| (a[k] + b[k] + c[k]) / 3.0)
}

fn area(pts: &Points, v: [u32; 3]) -> f64 {
    let [a, b, c] = v.map(|i| pts.p[i as usize]);
    let n = cross(sub(b, a), sub(c, a));
    dot(n, n).sqrt()
}

pub fn select(pts: &Points, a: &Soup, b: &Soup, cuts: &Cuts, frags: &[Frag], cut_edges: &[(u32, u32)], op: Op) -> (Vec<(usize, bool)>, usize) {
    let na = a.tri.len() as u32;
    let soup = |t: u32| if t < na { (a, t as usize) } else { (b, (t - na) as usize) };
    let mut cut: Vec<(u32, u32)> = cut_edges.to_vec();
    cut.sort_unstable();
    cut.dedup();
    let mut parent: Vec<u32> = (0..frags.len() as u32).collect();
    let mut by_edge: HashMap<(bool, u32, u32), u32> = HashMap::new();
    for (i, f) in frags.iter().enumerate() {
        for k in 0..3 {
            let (x, y) = (f.v[k], f.v[(k + 1) % 3]);
            let e = if x < y { (x, y) } else { (y, x) };
            if cut.binary_search(&e).is_ok() {
                continue;
            }
            let key = (f.tri < na, e.0, e.1);
            match by_edge.get(&key) {
                Some(&j) => {
                    let (ri, rj) = (find(&mut parent, i as u32), find(&mut parent, j));
                    if ri != rj {
                        parent[ri.max(rj) as usize] = ri.min(rj);
                    }
                }
                None => {
                    by_edge.insert(key, i as u32);
                }
            }
        }
    }
    let copl: Vec<i8> = frags.iter().map(|f| {
        let (s, t) = soup(f.tri);
        let n = s.n[t];
        let ax = axis(n);
        let q = to2(centroid(pts, f.v), ax, false);
        for &o in &cuts.copl[f.tri as usize] {
            let (os, ot) = soup(o);
            let p = os.tri[ot].map(|i| to2(pts.p[i as usize], ax, false));
            let c = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
            let (d0, d1, d2) = (c(p[0], p[1], q), c(p[1], p[2], q), c(p[2], p[0], q));
            if (d0 >= 0.0 && d1 >= 0.0 && d2 >= 0.0) || (d0 <= 0.0 && d1 <= 0.0 && d2 <= 0.0) {
                return if dot(n, os.n[ot]) > 0.0 { 1 } else { -1 };
            }
        }
        0
    }).collect();
    let mut members: HashMap<u32, Vec<usize>> = HashMap::new();
    for i in 0..frags.len() {
        if copl[i] == 0 {
            let r = find(&mut parent, i as u32);
            members.entry(r).or_default().push(i);
        }
    }
    let mut roots: Vec<u32> = members.keys().copied().collect();
    roots.sort_unstable();
    let mut inside: HashMap<u32, (bool, bool)> = HashMap::new();
    for r in &roots {
        let list = &members[r];
        let mut order: Vec<(f64, usize)> = list.iter().map(|&i| (area(pts, frags[i].v), i)).collect();
        order.sort_by(|x, y| y.0.total_cmp(&x.0).then(x.1.cmp(&y.1)));
        let other = if frags[list[0]].tri < na { b } else { a };
        let mut verdict = None;
        for (_, i) in order.iter().take(6) {
            let w = winding(pts, other, centroid(pts, frags[*i].v));
            if !(0.25..=0.75).contains(&w) {
                verdict = Some((w > 0.5, true));
                break;
            }
            verdict.get_or_insert((w > 0.5, false));
        }
        inside.insert(*r, verdict.unwrap_or((false, false)));
    }
    let mut across: HashMap<(bool, u32, u32), Vec<u32>> = HashMap::new();
    for (i, f) in frags.iter().enumerate() {
        if copl[i] != 0 {
            continue;
        }
        let r = find(&mut parent, i as u32);
        for k in 0..3 {
            let (x, y) = (f.v[k], f.v[(k + 1) % 3]);
            let e = if x < y { (x, y) } else { (y, x) };
            if cut.binary_search(&e).is_ok() {
                let list = across.entry((f.tri < na, e.0, e.1)).or_default();
                if !list.contains(&r) {
                    list.push(r);
                }
            }
        }
    }
    let mut keys: Vec<(bool, u32, u32)> = across.keys().copied().collect();
    keys.sort_unstable();
    for _ in 0..64 {
        let mut votes: HashMap<u32, (u32, u32)> = HashMap::new();
        for k in &keys {
            let list = &across[k];
            for &p in list {
                if inside[&p].1 {
                    continue;
                }
                for &q in list {
                    if q != p && inside[&q].1 {
                        let v = votes.entry(p).or_default();
                        if inside[&q].0 { v.1 += 1 } else { v.0 += 1 }
                    }
                }
            }
        }
        if votes.is_empty() {
            break;
        }
        let mut decided: Vec<(u32, bool)> = votes.into_iter().map(|(p, (out_n, in_n))| (p, in_n > out_n)).collect();
        decided.sort_unstable();
        for (p, neighbor_in) in decided {
            inside.insert(p, (!neighbor_in, true));
        }
    }
    let mut keep = Vec::new();
    for (i, f) in frags.iter().enumerate() {
        let from_a = f.tri < na;
        let k = match copl[i] {
            1 => from_a && op != Op::Subtract,
            -1 => from_a && op == Op::Subtract,
            _ => {
                let ins = inside[&find(&mut parent, i as u32)].0;
                match (op, from_a) {
                    (Op::Union, _) => !ins,
                    (Op::Intersect, _) => ins,
                    (Op::Subtract, true) => !ins,
                    (Op::Subtract, false) => ins,
                }
            }
        };
        if k {
            keep.push((i, op == Op::Subtract && !from_a));
        }
    }
    (keep, roots.len())
}
