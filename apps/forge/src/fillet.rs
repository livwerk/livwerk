use crate::csg_rim::Tool;
use crate::ray::Bvh;
use engine_core_base::fm;
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, topo};
use std::collections::{BinaryHeap, HashMap};

pub struct Chain {
    pub p: Vec<V3>,
    pub face: Vec<[u32; 2]>,
    pub shut: bool,
}

pub struct Ground<'a> {
    pub m: &'a Mesh,
    class: Vec<u32>,
    face: Vec<V3>,
    by: Vec<[u32; 3]>,
    whole: Bvh,
}

impl Ground<'_> {
    pub fn new(m: &Mesh) -> Ground<'_> {
        let class = topo::weld(&m.pos, 1e-6).class;
        let mut by = vec![[u32::MAX; 3]; m.nt()];
        for g in topo::halves(&m.idx, &class).chunk_by(|a, b| a.lo == b.lo && a.hi == b.hi).filter(|g| g.len() == 2) {
            by[g[0].tri as usize][g[0].corner as usize] = g[1].tri;
            by[g[1].tri as usize][g[1].corner as usize] = g[0].tri;
        }
        let soup: Vec<[V3; 3]> = (0..m.nt()).map(|t| m.tri_pos(t)).collect();
        Ground { m, class, face: (0..m.nt()).map(|t| norm_or(m.face_normal(t), Y)).collect(), by, whole: Bvh::build(&soup) }
    }
}

pub struct Tight {
    pub at: V3,
    pub most: f32,
}

struct Stop {
    p: V3,
    e: V3,
    c: V3,
    q: [V3; 2],
    sign: f32,
    near: f32,
}

pub fn chains(g: &Ground, crease: f32) -> Vec<Chain> {
    let (m, least) = (g.m, fm::cosf(rad(crease)));
    let mut tri: HashMap<(u32, u32), u32> = HashMap::new();
    let mut hub: HashMap<u32, Vec<u32>> = HashMap::new();
    let mut at: HashMap<u32, V3> = HashMap::new();
    for (t, l) in g.by.iter().enumerate() {
        for k in (0..3).filter(|k| l[*k] != u32::MAX && dot(g.face[t], g.face[l[*k] as usize]) < least) {
            let v = m.tri(t);
            let (a, b) = (g.class[v[k]], g.class[v[(k + 1) % 3]]);
            tri.insert((a, b), t as u32);
            at.insert(a, m.pos[v[k]]);
        }
    }
    let keys: std::collections::HashSet<(u32, u32)> = tri.keys().copied().collect();
    tri.retain(|e, _| keys.contains(&(e.1, e.0)));
    tri.keys().for_each(|e| hub.entry(e.0).or_default().push(e.1));
    hub.values_mut().for_each(|l| l.sort_unstable());
    let next = |from: u32, v: u32| -> Option<u32> {
        let l = &hub[&v];
        let way = |w: u32| dot(norm_or(sub(at[&v], at[&from]), X), norm_or(sub(at[&w], at[&v]), X));
        let bent = |a: u32, b: u32| { let (p, q) = (tri[&(a, b)] as usize, tri[&(b, a)] as usize); dot(cross(g.face[p], g.face[q]), sub(at[&b], at[&a])) > 0.0 };
        let own = bent(from, v);
        let mut same = l.iter().copied().filter(|w| *w != from && bent(v, *w) == own);
        let to = same.clone().max_by(|a, b| way(*a).total_cmp(&way(*b)))?;
        let alone = same.next().is_some() && same.next().is_none();
        (way(to) > if alone { if l.len() == 2 { -0.9 } else { 0.3 } } else { 0.9 }).then_some(to)
    };
    let mut todo: Vec<(u32, u32)> = tri.keys().copied().filter(|e| e.0 < e.1 && tri.contains_key(&(e.1, e.0))).collect();
    todo.sort_unstable();
    let mut used: std::collections::HashSet<(u32, u32)> = Default::default();
    let key = |a: u32, b: u32| (a.min(b), a.max(b));
    let mut out = Vec::new();
    for (a, b) in todo {
        if !used.insert((a, b)) {
            continue;
        }
        let mut ids = std::collections::VecDeque::from([a, b]);
        let mut shut = false;
        for tail in [true, false] {
            while !shut {
                let (p, v) = if tail { (ids[ids.len() - 2], ids[ids.len() - 1]) } else { (ids[1], ids[0]) };
                let Some(w) = next(p, v).filter(|w| next(*w, v) == Some(p)) else { break };
                if w == if tail { ids[0] } else { ids[ids.len() - 1] } {
                    shut = ids.len() > 2 && used.insert(key(v, w));
                    break;
                }
                if !used.insert(key(v, w)) {
                    break;
                }
                if tail { ids.push_back(w) } else { ids.push_front(w) }
            }
        }
        let n = ids.len();
        let face = (0..if shut { n } else { n - 1 }).map(|i| { let (a, b) = (ids[i], ids[(i + 1) % n]); [tri[&(a, b)], tri[&(b, a)]] }).collect();
        out.push(Chain { p: ids.iter().map(|i| at[i]).collect(), face, shut });
    }
    out
}

pub fn far(c: &Chain, p: V3) -> f32 {
    let n = c.p.len();
    (0..if c.shut { n } else { n - 1 }).map(|i| { let (a, d) = (c.p[i], sub(c.p[(i + 1) % n], c.p[i])); let t = (dot(sub(p, a), d) / dot(d, d).max(1e-18)).clamp(0.0, 1.0); dist(p, madd(a, d, t)) }).fold(f32::MAX, f32::min)
}

fn sides(g: &Ground, c: &Chain, reach: f32) -> [Bvh; 2] {
    let (m, least) = (g.m, fm::cosf(rad(20.0)));
    let mid = |t: u32| { let q = m.tri_pos(t as usize); mul(add(add(q[0], q[1]), q[2]), 1.0 / 3.0) };
    let mut own: HashMap<u32, (f32, usize)> = HashMap::new();
    let mut heap: BinaryHeap<(std::cmp::Reverse<u32>, u32, usize)> = BinaryHeap::new();
    for f in &c.face {
        (0..2).for_each(|k| heap.push((std::cmp::Reverse(0), f[k], k)));
    }
    while let Some((std::cmp::Reverse(d), t, k)) = heap.pop() {
        if own.contains_key(&t) {
            continue;
        }
        let d = f32::from_bits(d);
        own.insert(t, (d, k));
        for n in g.by[t as usize].into_iter().filter(|n| d < reach && *n != u32::MAX && !own.contains_key(n)) {
            if dot(g.face[t as usize], g.face[n as usize]) > least {
                heap.push((std::cmp::Reverse((d + dist(mid(t), mid(n))).to_bits()), n, k));
            }
        }
    }
    [0, 1].map(|k| { let mut l: Vec<u32> = own.iter().filter(|x| x.1.1 == k).map(|x| *x.0).collect(); l.sort_unstable(); Bvh::build(&l.into_iter().map(|t| m.tri_pos(t as usize)).collect::<Vec<_>>()) })
}

fn solve(r: [V3; 3], b: V3) -> Option<V3> {
    let c = [cross(r[1], r[2]), cross(r[2], r[0]), cross(r[0], r[1])];
    let det = dot(r[0], c[0]);
    (det.abs() > 1e-5).then(|| mul(add(add(mul(c[0], b[0]), mul(c[1], b[1])), mul(c[2], b[2])), 1.0 / det))
}

fn ball(side: &[Bvh; 2], whole: &Bvh, p: V3, t: V3, n: [V3; 2], sign: f32, r: f32) -> Option<(V3, [V3; 2])> {
    let mut c = madd(p, add(n[0], n[1]), sign * r / (1.0 + dot(n[0], n[1])).max(0.12));
    for turn in 0..24 {
        let hit = [side[0].nearest(c, r * 6.0)?.1, side[1].nearest(c, r * 6.0)?.1];
        let far = hit.map(|q| dist(c, q));
        if far[0].min(far[1]) < r * 0.05 {
            return None;
        }
        let off = [r - far[0], r - far[1]];
        if off[0].abs().max(off[1].abs()) < r * 2e-4 && turn > 0 {
            let ok = (0..2).all(|k| dot(sub(c, hit[k]), n[k]) * sign > -r * 0.5) && whole.nearest(c, r).is_none_or(|h| dist(c, h.1) > r * 0.985 - 2e-6);
            return ok.then_some((c, hit));
        }
        let step = solve([mul(sub(c, hit[0]), 1.0 / far[0]), mul(sub(c, hit[1]), 1.0 / far[1]), t], [off[0], off[1], dot(sub(p, c), t)])?;
        let l = len(step);
        c = madd(c, step, if l > r * 0.5 { r * 0.5 / l } else { 1.0 });
    }
    None
}

struct Mark {
    p: V3,
    t: V3,
    n: [V3; 2],
    s: f32,
}

fn stations(m: &Mesh, c: &Chain, r: &[f32]) -> (Vec<Mark>, f32) {
    let n = c.p.len();
    let runs = if c.shut { n } else { n - 1 };
    let least = r.iter().copied().fold(f32::MAX, f32::min).max(1e-5);
    let leg = |i: usize| dist(c.p[i % n], c.p[(i + 1) % n]);
    let all: f32 = (0..runs).map(leg).sum();
    let nrm = |i: usize| c.face[i].map(|t| norm_or(m.face_normal(t as usize), Y));
    let step = if r.len() > 1 { (all / 48.0).max(least * 0.3) } else { f32::MAX };
    let mut out: Vec<Mark> = Vec::new();
    let mut s = 0.0;
    for i in 0..runs {
        let (a, b, l) = (c.p[i], c.p[(i + 1) % n], leg(i));
        let k = (l / step).ceil().max(if l > least * 4.0 { 2.0 } else { 1.0 }) as usize;
        for j in 0..k {
            let f = j as f32 / k as f32;
            let back = if j > 0 { i } else if i > 0 { i - 1 } else if c.shut { runs - 1 } else { i };
            let way = |i: usize| norm_or(sub(c.p[(i + 1) % n], c.p[i]), X);
            let (x, y) = (nrm(back), nrm(i));
            out.push(Mark { p: lerp(a, b, f), t: norm_or(add(way(back), way(i)), way(i)), n: [0, 1].map(|q| norm_or(add(x[q], y[q]), y[q])), s: s + l * f });
        }
        s += l;
    }
    if !c.shut {
        let i = runs - 1;
        out.push(Mark { p: c.p[n - 1], t: norm_or(sub(c.p[n - 1], c.p[i]), X), n: nrm(i), s: all });
    }
    let mut kept: Vec<Mark> = Vec::new();
    let count = out.len();
    for (i, q) in out.into_iter().enumerate() {
        let close = kept.last().is_some_and(|l| q.s - l.s < least * 0.12 && dot(l.t, q.t) > 0.98 && dot(l.n[0], q.n[0]) > 0.98 && dot(l.n[1], q.n[1]) > 0.98);
        if !close || i + 1 == count {
            kept.push(q);
        }
    }
    (kept, all)
}

fn stops(g: &Ground, side: &[Bvh; 2], c: &Chain, r: &[f32]) -> Result<Vec<Stop>, V3> {
    let (l, all) = stations(g.m, c, r);
    let n = l.len();
    let mut got: Vec<Option<(V3, [V3; 2])>> = Vec::with_capacity(n);
    let mut meta = Vec::with_capacity(n);
    for q in &l {
        let r = crate::cmd_curvy::along_list(r, q.s / all.max(1e-9)).max(1e-5);
        let sign = if dot(cross(q.n[0], q.n[1]), q.t) > 0.0 { -1.0 } else { 1.0 };
        meta.push((sign, r));
        got.push(ball(side, &g.whole, q.p, q.t, q.n, sign, r));
    }
    for i in 1..n {
        if let (Some(a), Some(b)) = (got[i - 1], got[i]) && (0..2).any(|k| dot(sub(b.1[k], a.1[k]), l[i].t) < -meta[i].1 * 0.02) {
            got[i] = None;
        }
    }
    let lost = got.iter().filter(|g| g.is_none()).count();
    if lost * 3 > n * 2 || lost == n {
        return Err(l[got.iter().position(Option::is_none).unwrap_or(0)].p);
    }
    let find = |i: usize, back: bool| -> Option<(usize, f32)> {
        let mut far = 0.0;
        for k in 1..n {
            let j = if back { if i >= k { i - k } else if c.shut { i + n - k } else { return None } } else if i + k < n { i + k } else if c.shut { i + k - n } else { return None };
            let was = if back { (j + 1) % n } else { (j + n - 1) % n };
            far += dist(l[j].p, l[was].p);
            if got[j].is_some() {
                return Some((j, far));
            }
        }
        None
    };
    (0..n).map(|i| {
        let (sign, r) = meta[i];
        let (c, q) = match got[i] {
            Some(g) => g,
            None => {
                let (a, b) = (find(i, true), find(i, false));
                let near = match (a, b) { (Some(x), Some(y)) => if x.1 <= y.1 { x } else { y }, (x, y) => x.or(y).ok_or(l[i].p)? };
                if near.1 > r * 5.0 {
                    return Err(l[i].p);
                }
                got[near.0].ok_or(l[i].p)?
            }
        };
        let e = norm_or(add(l[i].n[0], l[i].n[1]), Y);
        Ok(Stop { p: l[i].p, e, c, q, sign, near: (r * 0.3).max(2e-4) })
    }).collect()
}

fn tool(l: &[Stop], shut: bool, cut: bool, tile: [f32; 2], mat: &str) -> Mesh {
    let mut m = Mesh::new();
    let mat = m.mat(mat);
    let turn = l.iter().map(|s| { let (a, b) = (norm_or(sub(s.q[0], s.c), X), norm_or(sub(s.q[1], s.c), X)); fm::acosf(dot(a, b).clamp(-1.0, 1.0)) }).fold(0.0, f32::max);
    let arcs = (turn / 0.17).ceil().clamp(3.0, 14.0) as usize;
    let row = |s: &Stop| -> Vec<(V3, V3)> {
        let out = |p: V3| mul(norm_or(sub(s.c, p), s.e), s.sign);
        let (a, b) = (norm_or(sub(s.q[0], s.c), X), norm_or(sub(s.q[1], s.c), X));
        let w = fm::acosf(dot(a, b).clamp(-1.0, 1.0));
        let r = [dist(s.q[0], s.c), dist(s.q[1], s.c)];
        let side = if cut { -1.0 } else { 1.0 };
        let mut v = vec![(madd(s.p, s.e, -s.sign * s.near), mul(s.e, -s.sign * side)), (madd(s.q[0], out(s.q[0]), -s.sign * s.near), mul(out(s.q[0]), side))];
        for k in 0..=arcs {
            let t = k as f32 / arcs as f32;
            let d = if w > 1e-3 { mul(add(mul(a, fm::sinf(w * (1.0 - t))), mul(b, fm::sinf(w * t))), 1.0 / fm::sinf(w)) } else { lerp(a, b, t) };
            let p = if k == 0 { s.q[0] } else if k == arcs { s.q[1] } else { madd(s.c, d, r[0] + (r[1] - r[0]) * t) };
            v.push((p, mul(out(p), side)));
        }
        v.push((madd(s.q[1], out(s.q[1]), -s.sign * s.near), mul(out(s.q[1]), side)));
        v
    };
    let rows: Vec<Vec<(V3, V3)>> = l.iter().map(row).collect();
    let (n, high) = (rows.len(), rows[0].len());
    let mut far = 0.0;
    let mut ids: Vec<Vec<u32>> = Vec::new();
    for i in 0..if shut { n + 1 } else { n } {
        if i > 0 {
            far += dist(l[i % n].p, l[i - 1].p);
        }
        let mut wide = 0.0;
        ids.push(rows[i % n].iter().enumerate().map(|(k, (p, n0))| {
            wide += if k > 2 { dist(*p, rows[i % n][k - 1].0) } else { 0.0 };
            m.push(*p, *n0, [wide / tile[0], far / tile[1]], [255; 4])
        }).collect());
    }
    let mut put = |m: &mut Mesh, a: u32, b: u32, c: u32| {
        let q = [a, b, c].map(|i| m.pos[i as usize]);
        if q[0] != q[1] && q[1] != q[2] && q[2] != q[0] {
            m.push_tri(a, b, c, mat);
        }
    };
    for w in ids.windows(2) {
        for k in 0..high {
            let j = (k + 1) % high;
            put(&mut m, w[0][k], w[1][k], w[1][j]);
            put(&mut m, w[0][k], w[1][j], w[0][j]);
        }
    }
    if !shut {
        for (r, back) in [(&ids[0], true), (&ids[ids.len() - 1], false)] {
            for k in 1..high - 1 {
                let (x, y) = if back { (r[k], r[k + 1]) } else { (r[k + 1], r[k]) };
                put(&mut m, r[0], x, y);
            }
        }
    }
    if m.volume() < 0.0 {
        m.idx.chunks_exact_mut(3).for_each(|t| t.swap(1, 2));
    }
    m
}

pub fn along(g: &Ground, c: &Chain, r: &[f32], tile: [f32; 2], mat: &str) -> Result<Vec<Tool>, Tight> {
    let side = sides(g, c, r.iter().copied().fold(0.0, f32::max) * 8.0);
    let fit = |k: f32| stops(g, &side, c, &r.iter().map(|x| x * k).collect::<Vec<_>>());
    let l = fit(1.0).map_err(|at| Tight { at, most: (1..14).map(|i| 0.8f32.powi(i)).find(|k| fit(*k).is_ok()).unwrap_or(0.0) })?;
    let mut out = Vec::new();
    let n = l.len();
    if l.iter().all(|s| s.sign == l[0].sign) {
        return Ok(vec![Tool { mesh: tool(&l, c.shut, l[0].sign < 0.0, tile, mat), cut: l[0].sign < 0.0 }]);
    }
    let from = if c.shut { (0..n).find(|i| l[*i].sign != l[(i + n - 1) % n].sign).unwrap_or(0) } else { 0 };
    let mut l = l;
    l.rotate_left(from);
    for run in l.chunk_by(|a, b| a.sign == b.sign).filter(|r| r.len() > 1) {
        out.push(Tool { mesh: tool(run, false, run[0].sign < 0.0, tile, mat), cut: run[0].sign < 0.0 });
    }
    Ok(out)
}
