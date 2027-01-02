use crate::solid::Put;
use engine_core_mesh::v::*;
use engine_core_trace::tri::{closest_on_tri, tri_hit};

pub struct Gap {
    pub d: f32,
    pub a: V3,
    pub b: V3,
    pub ta: u32,
    pub tb: u32,
}

fn segs(p1: V3, q1: V3, p2: V3, q2: V3) -> (V3, V3) {
    let (d1, d2, r) = (sub(q1, p1), sub(q2, p2), sub(p1, p2));
    let (a, e, f) = (dot(d1, d1), dot(d2, d2), dot(d2, r));
    if a <= 1e-20 && e <= 1e-20 {
        return (p1, p2);
    }
    let (s, t);
    if a <= 1e-20 {
        (s, t) = (0.0, (f / e).clamp(0.0, 1.0));
    } else {
        let c = dot(d1, r);
        if e <= 1e-20 {
            (s, t) = ((-c / a).clamp(0.0, 1.0), 0.0);
        } else {
            let b = dot(d1, d2);
            let den = a * e - b * b;
            let mut u = if den > 1e-20 { ((b * f - c * e) / den).clamp(0.0, 1.0) } else { 0.0 };
            let mut v = (b * u + f) / e;
            if v < 0.0 {
                (v, u) = (0.0, (-c / a).clamp(0.0, 1.0));
            } else if v > 1.0 {
                (v, u) = (1.0, ((b - c) / a).clamp(0.0, 1.0));
            }
            (s, t) = (u, v);
        }
    }
    (madd(p1, d1, s), madd(p2, d2, t))
}

fn tris(a: &[V3; 3], b: &[V3; 3], best: &mut f32) -> Option<(V3, V3)> {
    let mut out = None;
    let mut take = |p: V3, q: V3, best: &mut f32| {
        let d = sub(p, q);
        let d2 = dot(d, d);
        if d2 < *best {
            *best = d2;
            out = Some((p, q));
        }
    };
    for (x, y, swap) in [(a, b, false), (b, a, true)] {
        for k in 0..3 {
            let (p, q) = (x[k], x[(k + 1) % 3]);
            if let Some((t, ..)) = tri_hit(y, p, sub(q, p))
                && (0.0..=1.0).contains(&t)
            {
                let c = madd(p, sub(q, p), t);
                *best = 0.0;
                return Some((c, c));
            }
            let c = closest_on_tri(p, y);
            if swap { take(c, p, best) } else { take(p, c, best) }
        }
    }
    for i in 0..3 {
        for j in 0..3 {
            let (p, q) = segs(a[i], a[(i + 1) % 3], b[j], b[(j + 1) % 3]);
            take(p, q, best);
        }
    }
    out
}

pub fn gap(a: &Put, b: &Put, most: f32) -> Option<Gap> {
    within(a, b, most, 0.0)
}

pub fn within(a: &Put, b: &Put, most: f32, enough: f32) -> Option<Gap> {
    let (na, nb) = (&a.s.bvh().bvh, &b.s.bvh().bvh);
    if na.items.is_empty() || nb.items.is_empty() {
        return None;
    }
    let rel = a.inv.mul(b.x);
    let grid = [rel.x, rel.y, rel.z];
    let shell = |i: u32| {
        let n = &nb.nodes[i as usize];
        let (c, h) = (rel.point(mul(add(n.lo, n.hi), 0.5)), mul(sub(n.hi, n.lo), 0.5));
        let e = [0, 1, 2].map(|r| (0..3).map(|k| grid[k][r].abs() * h[k]).sum::<f32>());
        (c, e)
    };
    let low = |i: u32, (c, e): (V3, V3)| {
        let n = &na.nodes[i as usize];
        (0..3).map(|k| { let d = (n.lo[k] - c[k] - e[k]).max(c[k] - e[k] - n.hi[k]).max(0.0); d * d }).sum::<f32>()
    };
    let wide = |i: u32| { let n = &na.nodes[i as usize]; let d = sub(n.hi, n.lo); d[0].max(d[1]).max(d[2]) };
    let (mut best, enough) = ((most / a.k).powi(2).max(1e-18), (enough / a.k).powi(2));
    let mut out: Option<(V3, V3, u32, u32)> = None;
    let root = shell(0);
    let mut stack = vec![(0u32, 0u32, root, low(0, root))];
    let mut left = 4_000_000usize;
    while let Some((i, j, box_b, d)) = stack.pop() {
        if d > best || out.is_some() && best <= enough || left == 0 {
            continue;
        }
        left -= 1;
        let (x, y) = (&na.nodes[i as usize], &nb.nodes[j as usize]);
        if x.n > 0 && y.n > 0 {
            for q in y.a..y.a + y.n {
                let tb = nb.items[q as usize];
                let t = b.s.tris[tb as usize].map(|p| rel.point(p));
                for p in x.a..x.a + x.n {
                    let ta = na.items[p as usize];
                    if let Some((p, q)) = tris(&a.s.tris[ta as usize], &t, &mut best) {
                        out = Some((p, q, ta, tb));
                    }
                }
            }
            continue;
        }
        let two = if y.n > 0 || x.n == 0 && wide(i) > 2.0 * box_b.1[0].max(box_b.1[1]).max(box_b.1[2]) {
            [x.a, x.a + 1].map(|c| (c, j, box_b, low(c, box_b)))
        } else {
            [y.a, y.a + 1].map(|c| { let s = shell(c); (i, c, s, low(i, s)) })
        };
        let first = (two[1].3 < two[0].3) as usize;
        stack.push(two[1 - first]);
        stack.push(two[first]);
    }
    out.map(|(p, q, ta, tb)| Gap { d: best.max(0.0).sqrt() * a.k, a: a.x.point(p), b: a.x.point(q), ta, tb })
}

pub struct Near {
    pub d: f32,
    pub a: V3,
    pub b: V3,
    pub i: usize,
    pub j: usize,
}

pub fn closest(a: &[&Put], b: &[&Put], most: f32) -> Option<Near> {
    let mut l: Vec<(f32, usize, usize)> = a.iter().enumerate().flat_map(|(i, p)| b.iter().enumerate().map(move |(j, q)| (p.far(q), i, j))).filter(|x| x.0 <= most).collect();
    l.sort_by(|x, y| x.0.total_cmp(&y.0).then((x.1, x.2).cmp(&(y.1, y.2))));
    let mut out: Option<Near> = None;
    for (far, i, j) in l {
        let best = out.as_ref().map_or(most, |n| n.d);
        if far > best || out.is_some() && best <= 0.0 {
            break;
        }
        if let Some(g) = gap(a[i], b[j], best)
            && (g.d < best || out.is_none())
        {
            out = Some(Near { d: g.d, a: g.a, b: g.b, i, j });
        }
    }
    out
}
