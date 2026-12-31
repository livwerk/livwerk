use crate::flat::{Flat, ears, minus, orient, unit, within};
use engine_core_mesh::Mesh;
use engine_core_mesh::poly;
use engine_core_mesh::v::*;
use std::collections::HashMap;

pub type P2 = [f64; 2];

pub struct Cut {
    pub axes: [V3; 3],
    pub rings: Vec<Vec<P2>>,
    pub inside: bool,
    pub gap: f32,
    pub round: f32,
    pub through: bool,
    pub all: bool,
}

#[derive(Clone, Copy)]
pub struct Mark {
    pub cut: usize,
    pub t: [V3; 2],
}

impl Mark {
    fn back(self) -> Mark {
        Mark { cut: self.cut, t: [mul(self.t[1], -1.0), mul(self.t[0], -1.0)] }
    }
}

pub struct Work {
    pub p: Vec<V3>,
    pub n: Vec<V3>,
    pub uv: Vec<V2>,
    pub tris: Vec<[u32; 3]>,
    pub marks: HashMap<(u32, u32), Mark>,
}

struct Seg {
    a: P2,
    b: P2,
    t: [P2; 2],
}

pub fn along(x: &[V3; 3], t: P2, n: V3) -> V3 {
    let flat = add(mul(x[0], t[0] as f32), mul(x[1], t[1] as f32));
    let up = dot(x[2], n);
    norm_or(if up.abs() > 0.02 { madd(flat, x[2], -dot(flat, n) / up) } else { madd(flat, n, -dot(flat, n)) }, x[0])
}

fn dense(r: &[P2]) -> Vec<P2> {
    let n = r.len();
    let far = |i: usize| { let d = minus(r[(i + 1) % n], r[i]); d[0].hypot(d[1]) };
    let step = ((0..n).map(far).sum::<f64>() / 160.0).clamp(0.002, 0.02);
    (0..n).filter(|i| far(*i) > 1e-7).flat_map(|i| { let k = (far(i) / step).ceil().max(1.0) as usize; let (a, d) = (r[i], minus(r[(i + 1) % n], r[i])); (0..k).map(move |j| { let t = j as f64 / k as f64; [a[0] + d[0] * t, a[1] + d[1] * t] }) }).collect()
}

fn shifted(w: &Work, f: &Flat, c: &Cut, ring: &[P2]) -> Vec<P2> {
    let mut r = dense(ring);
    if (0..r.len()).map(|i| { let (a, b) = (r[i], r[(i + 1) % r.len()]); a[0] * b[1] - a[1] * b[0] }).sum::<f64>() < 0.0 {
        r.reverse();
    }
    let n = r.len();
    let by = c.gap * 0.5 + c.round;
    let ways: Vec<P2> = (0..n).map(|i| unit(minus(r[(i + 1) % n], r[i]))).collect();
    let moved: Vec<f64> = (0..n).map(|i| {
        let mid = [(r[i][0] + r[(i + 1) % n][0]) * 0.5, (r[i][1] + r[(i + 1) % n][1]) * 0.5];
        let side = |k: V3| -> f64 { let t = ways[i]; (dot(k, c.axes[1]) as f64 * t[0] - dot(k, c.axes[0]) as f64 * t[1]).abs() };
        let k = f.normal(w, c.axes[2], mid).map_or(1.0, |m| side(cross(m, along(&c.axes, ways[i], m)))).clamp(0.05, 1.0);
        by as f64 * k * if c.inside { 1.0 } else { -1.0 }
    }).collect();
    let out: Vec<P2> = (0..n).map(|i| {
        let j = (i + n - 1) % n;
        let (a, b) = (ways[j], ways[i]);
        let (na, nb) = ([-a[1], a[0]], [-b[1], b[0]]);
        let bend = 1.0 + na[0] * nb[0] + na[1] * nb[1];
        let k = 1.0 / bend.max(0.2);
        [0, 1].map(|c| r[i][c] + (na[c] * moved[j] + nb[c] * moved[i]) * k)
    }).collect();
    let mut keep: Vec<usize> = (0..n).collect();
    for _ in 0..40 {
        let m = keep.len();
        let bad: Vec<bool> = (0..m).map(|k| { let (i, j) = (keep[k], keep[(k + 1) % m]); let (d, e) = (minus(out[j], out[i]), minus(r[j], r[i])); d[0] * e[0] + d[1] * e[1] <= 0.0 }).collect();
        if m < 6 || !bad.contains(&true) {
            break;
        }
        keep = (0..m).filter(|k| !bad[*k] && !bad[(k + m - 1) % m]).map(|k| keep[k]).collect();
    }
    let nudge = 1.37e-8;
    keep.into_iter().map(|i| [out[i][0] + nudge * (1.0 + (i % 7) as f64 * 0.31), out[i][1] + nudge * (1.7 + (i % 5) as f64 * 0.23)]).collect()
}

fn segs(rings: &[Vec<P2>]) -> Vec<Seg> {
    rings.iter().flat_map(|r| {
        let n = r.len();
        let way = |i: usize| unit(minus(r[(i + 1) % n], r[i % n]));
        (0..n).map(move |i| {
            let own = way(i);
            let mild = |o: P2| if o[0] * own[0] + o[1] * own[1] > 0.9 { unit([o[0] + own[0], o[1] + own[1]]) } else { own };
            Seg { a: r[i], b: r[(i + 1) % n], t: [mild(way(i + n - 1)), mild(way(i + 1))] }
        }).collect::<Vec<_>>()
    }).collect()
}

pub fn blend(w: &mut Work, parts: &[(u32, f64)]) -> u32 {
    let (mut p, mut n, mut uv) = ([0f64; 3], [0f32; 3], [0f32; 2]);
    for (i, k) in parts {
        let i = *i as usize;
        (0..3).for_each(|c| p[c] += w.p[i][c] as f64 * k);
        n = madd(n, w.n[i], *k as f32);
        (0..2).for_each(|c| uv[c] += w.uv[i][c] * *k as f32);
    }
    w.p.push(p.map(|x| x as f32));
    w.n.push(norm_or(n, Y));
    w.uv.push(uv);
    w.p.len() as u32 - 1
}

struct Node {
    q: P2,
    id: u32,
}

pub fn cut(w: &mut Work, c: &Cut, me: usize) -> usize {
    let f = Flat::new(w, &c.axes, c.through);
    let rings: Vec<Vec<P2>> = c.rings.iter().map(|r| shifted(w, &f, c, r)).filter(|r| r.len() > 2).collect();
    let segs = segs(&rings);
    let mut over: HashMap<u32, Vec<u32>> = HashMap::new();
    for (k, s) in segs.iter().enumerate() {
        for t in f.bins.near([s.a[0].min(s.b[0]), s.a[1].min(s.b[1])], [s.a[0].max(s.b[0]), s.a[1].max(s.b[1])]) {
            over.entry(t).or_default().push(k as u32);
        }
    }
    let mut facing = vec![false; w.tris.len()];
    f.faces.iter().for_each(|t| facing[*t as usize] = true);
    let (was, marks) = (std::mem::take(&mut w.tris), std::mem::take(&mut w.marks));
    let mut cross_at: HashMap<(u32, u32, u32), (u32, f64, f64)> = HashMap::new();
    let mut made = 0;
    let old = |w: &mut Work, t: [u32; 3]| {
        for k in 0..3 {
            let e = (t[k], t[(k + 1) % 3]);
            if let Some(m) = marks.get(&e) {
                w.marks.insert(e, *m);
            }
        }
        w.tris.push(t);
    };
    for (t, own) in was.iter().enumerate() {
        let back = c.through && { let q = own.map(|i| f.q[i as usize]); orient(q[0], q[1], q[2]) < 0.0 };
        let tri = &if back { [own[0], own[2], own[1]] } else { *own };
        if !facing[t] {
            if !c.inside || c.all {
                old(w, *own);
            }
            continue;
        }
        let q = tri.map(|i| f.q[i as usize]);
        let near = if orient(q[0], q[1], q[2]) > 1e-15 { over.get(&(t as u32)).map(Vec::as_slice).unwrap_or(&[]) } else { &[] };
        let mut nodes: Vec<Node> = Vec::new();
        let mut on: Vec<(u32, f64, usize)> = Vec::new();
        let mut border: Vec<(usize, Option<Mark>, f64)> = Vec::new();
        for k in 0..3 {
            let (i, j) = (tri[k], tri[(k + 1) % 3]);
            let mark = if back { marks.get(&(j, i)).map(|m| m.back()) } else { marks.get(&(i, j)).copied() };
            nodes.push(Node { q: q[k], id: i });
            border.push((nodes.len() - 1, mark, 0.0));
            let (lo, hi) = (i.min(j), i.max(j));
            let (a, b) = (f.q[lo as usize], f.q[hi as usize]);
            let mut hits: Vec<(f64, u32, f64, u32, P2)> = Vec::new();
            for s in near {
                let g = &segs[*s as usize];
                let (s1, s2) = (orient(a, b, g.a), orient(a, b, g.b));
                if (s1 > 0.0) == (s2 > 0.0) {
                    continue;
                }
                let (s3, s4) = (orient(g.a, g.b, a), orient(g.a, g.b, b));
                if (s3 > 0.0) == (s4 > 0.0) {
                    continue;
                }
                let (id, x, u) = *cross_at.entry((lo, hi, *s)).or_insert_with(|| { let x = s3 / (s3 - s4); (blend(w, &[(lo, 1.0 - x), (hi, x)]), x, s1 / (s1 - s2)) });
                let at = [a[0] + (b[0] - a[0]) * x, a[1] + (b[1] - a[1]) * x];
                hits.push((if i == lo { x } else { 1.0 - x }, id, u, *s, at));
            }
            hits.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (x, id, u, s, at) in hits {
                nodes.push(Node { q: at, id });
                border.push((nodes.len() - 1, mark, x));
                on.push((s, u, nodes.len() - 1));
            }
        }
        let all = orient(q[0], q[1], q[2]);
        let mut inner: HashMap<[u64; 2], usize> = HashMap::new();
        for s in near {
            let g = &segs[*s as usize];
            for (u, p) in [(0.0, g.a), (1.0, g.b)] {
                let b = [orient(q[1], q[2], p), orient(q[2], q[0], p), orient(q[0], q[1], p)];
                if b.iter().any(|x| *x <= 0.0) {
                    continue;
                }
                let key = p.map(f64::to_bits);
                let k = *inner.entry(key).or_insert_with(|| { let id = blend(w, &[(tri[0], b[0] / all), (tri[1], b[1] / all), (tri[2], b[2] / all)]); nodes.push(Node { q: p, id }); nodes.len() - 1 });
                on.push((*s, u, k));
            }
        }
        if on.is_empty() {
            let mid = [0, 1].map(|k| (q[0][k] + q[1][k] + q[2][k]) / 3.0);
            if c.all || within(&rings, mid) == c.inside {
                old(w, *own);
            }
            continue;
        }
        on.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let chain: Vec<[(usize, f64); 2]> = on.windows(2).filter(|p| p[0].0 == p[1].0 && p[0].2 != p[1].2).map(|p| [(p[0].2, p[0].1), (p[1].2, p[1].1)]).collect();
        let whose: Vec<u32> = on.windows(2).filter(|p| p[0].0 == p[1].0 && p[0].2 != p[1].2).map(|p| p[0].0).collect();
        made += chain.len();
        split(w, c, me, &rings, &segs, &nodes, &border, &chain, &whose, back);
    }
    made
}

#[allow(clippy::too_many_arguments)]
fn split(w: &mut Work, c: &Cut, me: usize, rings: &[Vec<P2>], segs: &[Seg], nodes: &[Node], border: &[(usize, Option<Mark>, f64)], chain: &[[(usize, f64); 2]], whose: &[u32], back: bool) {
    let m = border.len();
    let mut edges: Vec<(usize, usize, Option<Mark>)> = (0..m).map(|k| {
        let (a, b) = (border[k], border[(k + 1) % m]);
        let end = if b.2 > 0.0 { b.2 } else { 1.0 };
        (a.0, b.0, a.1.map(|q| Mark { cut: q.cut, t: [a.2, end].map(|x| lerp(q.t[0], q.t[1], x as f32)) }))
    }).collect();
    for (e, s) in chain.iter().zip(whose) {
        let g = &segs[*s as usize];
        let way = |u: f64, k: usize| { let t = unit([0, 1].map(|c| g.t[0][c] * (1.0 - u) + g.t[1][c] * u)); along(&c.axes, t, w.n[nodes[k].id as usize]) };
        let (x, y) = (way(e[0].1, e[0].0), way(e[1].1, e[1].0));
        edges.push((e[0].0, e[1].0, Some(Mark { cut: me, t: [x, y] })));
        edges.push((e[1].0, e[0].0, Some(Mark { cut: me, t: [mul(y, -1.0), mul(x, -1.0)] })));
    }
    let mut out: HashMap<usize, Vec<usize>> = HashMap::new();
    edges.iter().enumerate().for_each(|(i, e)| out.entry(e.0).or_default().push(i));
    let angle = |a: usize, b: usize| { let d = minus(nodes[b].q, nodes[a].q); d[1].atan2(d[0]) };
    let mut used = vec![false; edges.len()];
    let mut faces: Vec<(f64, Vec<usize>)> = Vec::new();
    for i in 0..edges.len() {
        if used[i] {
            continue;
        }
        let (mut l, mut at) = (Vec::new(), i);
        while !used[at] {
            used[at] = true;
            l.push(at);
            let (u, v, _) = edges[at];
            let back = angle(v, u);
            let Some(next) = out.get(&v).and_then(|o| o.iter().copied().filter(|e| !used[*e] || *e == i).min_by(|x, y| { let t = |e: usize| { let d = (back - angle(v, edges[e].1)).rem_euclid(std::f64::consts::TAU); if d < 1e-12 { std::f64::consts::TAU } else { d } }; t(*x).total_cmp(&t(*y)) })) else { break };
            at = next;
        }
        let area = l.iter().map(|e| { let (a, b) = (nodes[edges[*e].0].q, nodes[edges[*e].1].q); a[0] * b[1] - a[1] * b[0] }).sum::<f64>();
        faces.push((area, l));
    }
    let origin = nodes[0].q;
    let size = nodes.iter().map(|n| (n.q[0] - origin[0]).abs().max((n.q[1] - origin[1]).abs())).fold(1e-12, f64::max);
    let ring = |l: &[usize]| l.iter().map(|e| nodes[edges[*e].0].q).collect::<Vec<P2>>();
    let small = |l: &[P2]| l.iter().map(|q| [((q[0] - origin[0]) / size) as f32, ((q[1] - origin[1]) / size) as f32]).collect::<Vec<V2>>();
    let holes: Vec<(usize, Vec<P2>)> = faces.iter().enumerate().filter(|f| f.1.0 < 0.0 && f.1.1.len() > 2).map(|(i, f)| (i, ring(&f.1))).collect();
    for (area, l) in faces.iter().filter(|f| f.0 > 0.0) {
        let own = ring(l);
        let inside: Vec<&(usize, Vec<P2>)> = holes.iter().filter(|h| within(std::slice::from_ref(&own), h.1[0]) && -faces[h.0].0 < *area).collect();
        let tris = if inside.is_empty() { ears(&own) } else { poly::triangulate(&small(&own), &inside.iter().map(|h| small(&h.1)).collect::<Vec<_>>()).1 };
        let ids: Vec<usize> = l.iter().chain(inside.iter().flat_map(|h| faces[h.0].1.iter())).map(|e| edges[*e].0).collect();
        let at = |t: &[u32; 3]| t.map(|i| nodes[ids[i as usize]].q);
        let Some(big) = tris.iter().max_by(|a, b| { let s = |t: &[u32; 3]| { let q = at(t); orient(q[0], q[1], q[2]).abs() }; s(a).total_cmp(&s(b)) }) else { continue };
        let q = at(big);
        if !c.all && within(rings, [0, 1].map(|k| (q[0][k] + q[1][k] + q[2][k]) / 3.0)) != c.inside {
            continue;
        }
        for t in &tris {
            let q = at(t);
            let t = t.map(|i| nodes[ids[i as usize]].id);
            w.tris.push(if (orient(q[0], q[1], q[2]) >= 0.0) != back { t } else { [t[0], t[2], t[1]] });
        }
        for e in l.iter().chain(inside.iter().flat_map(|h| faces[h.0].1.iter())) {
            if let (a, b, Some(m)) = &edges[*e] {
                let (a, b) = (nodes[*a].id, nodes[*b].id);
                if back { w.marks.insert((b, a), m.back()) } else { w.marks.insert((a, b), *m) };
            }
        }
    }
}

impl Work {
    pub fn of(m: &Mesh) -> Work {
        Work { p: m.pos.clone(), n: m.nrm.clone(), uv: m.uv.clone(), tris: (0..m.nt()).map(|t| m.tri(t).map(|i| i as u32)).collect(), marks: HashMap::new() }
    }
}
