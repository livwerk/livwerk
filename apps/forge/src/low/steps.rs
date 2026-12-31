use super::cast::dome;
use super::lumps::{Lump, Shape};
use super::{Low, melt};
use crate::ray::Bvh;
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, topo};
use std::collections::HashMap;

pub struct Cut {
    pub low: Low,
    pub open: Vec<f32>,
    pub ao: Vec<f32>,
    pub e: f32,
}

fn halton(i: usize, b: usize) -> f32 {
    let (mut f, mut r, mut i) = (1.0, 0.0, i + 1);
    while i > 0 {
        f /= b as f32;
        r += f * (i % b) as f32;
        i /= b;
    }
    r
}

pub fn cull(low: &mut Low, l: &Lump, shade: &Bvh, (off, reach): (f32, f32), quick: bool) -> (Vec<f32>, Vec<f32>) {
    const RAYS: usize = 20;
    const SEEN: f32 = 0.003;
    let (places, both) = (l.places(), l.both);
    let some: Vec<&Xf> = places.iter().step_by((places.len() / 6).max(1)).collect();
    let m = &low.mesh;
    let texel = off * 40.0;
    let seen_by: Vec<(f32, f32)> = crate::par::rows_if(m.nt() > 600, m.nt() as u32, &|t| {
        let t = t as usize;
        let (p, v) = (m.tri_pos(t), m.tri(t));
        let n = norm(m.face_normal(t));
        let long = (0..3).map(|k| dist(p[k], p[(k + 1) % 3])).fold(0f32, f32::max);
        let count = ((long / texel).ceil() as usize).clamp(3, 14);
        let mut best = (0f32, 0f32);
        for (x, side) in some.iter().flat_map(|x| [(x, 1.0), (x, -1.0)]).filter(|s| both || s.1 > 0.0) {
            let mut free = [0usize; 2];
            let mut air = 0usize;
            for s in 0..count + 3 {
                let (a, b) = if s < 3 { [(0.06, 0.06), (0.88, 0.06), (0.06, 0.88)][s] } else { (halton(s - 3, 2), halton(s - 3, 3)) };
                let (a, b) = if a + b > 1.0 { (1.0 - a, 1.0 - b) } else { (a, b) };
                let at = add(add(mul(p[0], 1.0 - a - b), mul(p[1], a)), mul(p[2], b));
                let up = mul(norm_or(add(n, norm_or(low.ray[v[0]], n)), n), side);
                for (free, up_by) in free.iter_mut().zip([0.25, 1.8]) {
                    let from = x.point(madd(at, up, off * up_by));
                    for r in 0..RAYS {
                        let d = dome(mul(n, side), halton(r + s * 7, 2), halton(r + s * 7, 3));
                        *free += !shade.blocked(from, x.dir(d), 0.0, 1e3, &mut |_, _, _, _| true) as usize;
                    }
                    if !quick && up_by < 1.0 {
                        air += (0..RAYS).filter(|r| !shade.blocked(from, x.dir(dome(mul(n, side), halton(r + s * 7, 2), halton(r + s * 7, 3))), 0.0, reach, &mut |_, _, _, _| true)).count();
                    }
                    if quick && *free as f32 > SEEN * ((count + 3) * RAYS) as f32 {
                        return (1.0, 1.0);
                    }
                }
            }
            let all = ((count + 3) * RAYS) as f32;
            best = (best.0.max(free[0].max(free[1]) as f32 / all), best.1.max(air as f32 / all));
        }
        best
    });
    let (open, ao): (Vec<f32>, Vec<f32>) = seen_by.into_iter().unzip();
    let mut seen: HashMap<u32, f32> = HashMap::new();
    open.iter().zip(&low.tag).for_each(|(o, t)| { let s = seen.entry(*t).or_default(); *s = s.max(*o) });
    let glimpsed = super::eyes::mark(m, &places, &l.glimpse, off * 3.0);
    glimpsed.iter().for_each(|t| { seen.insert(low.tag[*t], 1.0); });
    let mut on: Vec<bool> = low.tag.iter().map(|t| seen[t] > SEEN).collect();
    let w = topo::weld(&m.pos, melt::size(m) * 1e-6);
    let mut edges: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
    let ends = |t: usize| { let c = m.tri(t).map(|v| w.class[v]); [0, 1, 2].map(|k| (c[k].min(c[(k + 1) % 3]), c[k].max(c[(k + 1) % 3]))) };
    (0..m.nt()).for_each(|t| ends(t).into_iter().for_each(|e| edges.entry(e).or_default().push(t)));
    let unit = |t: usize| norm(m.face_normal(t));
    for t in &glimpsed {
        ends(*t).iter().flat_map(|e| &edges[e]).filter(|o| dot(unit(**o), unit(*t)) > 0.7).for_each(|o| on[*o] = true);
    }
    for _ in 0..3 {
        let more: Vec<usize> = (0..m.nt()).filter(|t| {
            let near = if on[*t] { 0 } else { ends(*t).iter().filter(|e| edges[e].iter().any(|o| o != t && on[*o])).count() };
            let slim = || { let p = m.tri_pos(*t); len(m.face_normal(*t)) < off * 2.0 * (0..3).map(|k| dist(p[k], p[(k + 1) % 3])).fold(0f32, f32::max) };
            near > 1 || near > 0 && slim()
        }).collect();
        more.into_iter().for_each(|t| on[t] = true);
    }
    low.keep(&on);
    open.into_iter().zip(ao).zip(on).filter(|x| x.1).map(|x| x.0).unzip()
}

fn one(l: &Lump, e: f32, longest: f32, shade: &[Bvh], (off, reach): (f32, f32), quick: bool) -> Cut {
    let mut own = (e * (1.0 - l.fuss * 0.75)).min(l.most);
    let mut low = l.build(own, longest, quick);
    for _ in 0..if matches!(l.shape, Shape::Plain(_)) { 5 } else { 0 } {
        if !super::hull::shrunk(&l.hi, &low.mesh, own) {
            break;
        }
        own *= 0.5;
        low = l.build(own, longest, quick);
    }
    let (open, ao) = cull(&mut low, l, &shade[l.apart], (off, reach), quick);
    Cut { low, open, ao, e }
}

pub fn count(l: &Lump, c: &Cut) -> usize {
    c.low.mesh.nt() * l.times()
}

fn hunt<T>(least: f32, most: f32, aim: usize, tries: usize, run: &dyn Fn(f32) -> (T, usize)) -> T {
    let (mut best, mut b) = run(most);
    if b > aim {
        return best;
    }
    let (mut lo, mut hi, mut a) = (least, most, None);
    for _ in 0..tries {
        if b * 100 >= aim * 96 || hi < lo * 1.03 {
            break;
        }
        let part = match a {
            Some(a) => ((a as f32 / aim.max(1) as f32).ln() / (a as f32 / b.max(1) as f32).ln()).clamp(0.12, 0.88),
            None => 1.0 - ((aim as f32 / b.max(1) as f32).ln() / 1.1 / (hi / lo).ln()).clamp(0.12, 1.0),
        };
        let mid = lo * (hi / lo).powf(part);
        let (x, n) = run(mid);
        if n <= aim {
            (best, b, hi) = (x, n, mid);
            if mid <= least * 1.001 {
                break;
            }
        } else {
            (a, lo) = (Some(n), mid);
        }
    }
    best
}

pub fn near(list: &[Lump], aim: usize, most: f32, (off, reach): (f32, f32), longest: f32, shade: &[Bvh]) -> Vec<Cut> {
    let own: Vec<Option<Cut>> = crate::par::rows(list.len() as u32, &|i| {
        let l = &list[i as usize];
        l.tris.map(|want| hunt(off * 0.03, most, want, 9, &|e| { let c = one(l, e, longest, shade, (off, reach), true); let n = count(l, &c); (c, n) }))
    });
    let spent: usize = list.iter().zip(&own).filter_map(|(l, c)| c.as_ref().map(|c| count(l, c))).sum();
    let left = aim.saturating_sub(spent);
    let free: Vec<usize> = (0..list.len()).filter(|i| own[*i].is_none()).collect();
    let rest = hunt(off * 0.03, most, left, 9, &|e| {
        let made = crate::par::rows(free.len() as u32, &|k| one(&list[free[k as usize]], e, longest, shade, (off, reach), true));
        let sum: usize = free.iter().zip(&made).map(|(i, c)| count(&list[*i], c)).sum();
        (made, sum)
    });
    let mut rest = rest.into_iter();
    let all: Vec<Cut> = own.into_iter().map(|c| c.unwrap_or_else(|| rest.next().expect("一件一份"))).collect();
    crate::par::rows(all.len() as u32, &|i| one(&list[i as usize], all[i as usize].e, longest, shade, (off, reach), false))
}

pub fn weigh(p: V3, t: [V3; 3]) -> [f32; 3] {
    let (a, b, c) = (sub(t[1], t[0]), sub(t[2], t[0]), sub(p, t[0]));
    let (d0, d1, d2, d3, d4) = (dot(a, a), dot(a, b), dot(b, b), dot(c, a), dot(c, b));
    let det = (d0 * d2 - d1 * d1).max(1e-30);
    let (u, v) = (((d2 * d3 - d1 * d4) / det).clamp(0.0, 1.0), ((d0 * d4 - d1 * d3) / det).clamp(0.0, 1.0));
    [(1.0 - u - v).max(0.0), u, v]
}

pub fn outline(hi: &[(&Mesh, Vec<Xf>)], low: &[(&Mesh, Vec<Xf>)], size: f32, fill: f32) -> (f32, f32) {
    const PX: usize = 1000;
    let (mut lo, mut up) = ([f32::MAX; 3], [f32::MIN; 3]);
    for (m, l) in hi {
        for x in l {
            let (a, b) = m.bounds();
            for c in 0..8 {
                let p = x.point([0, 1, 2].map(|k| if c >> k & 1 == 0 { a[k] } else { b[k] }));
                (lo, up) = (vmin(lo, p), vmax(up, p));
            }
        }
    }
    let mid = mul(add(lo, up), 0.5);
    let step = size * 1.08 / PX as f32;
    let ways: Vec<V3> = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [0.7, 0.2, 0.7], [0.8, 0.5, 0.2], [0.3, 0.3, -0.9], [0.9, 0.1, -0.4]].map(norm).to_vec();
    let far = crate::par::rows(ways.len() as u32, &|k| {
        let d = ways[k as usize];
        let u = perp(d);
        let v = cross(d, u);
        let mask = |l: &[(&Mesh, Vec<Xf>)]| {
            let mut on = vec![false; PX * PX];
            for (m, places) in l {
                for x in places {
                    let q: Vec<V2> = m.pos.iter().map(|p| { let p = sub(x.point(*p), mid); [dot(p, u) / step + PX as f32 * 0.5, dot(p, v) / step + PX as f32 * 0.5] }).collect();
                    for t in 0..m.nt() {
                        paint(&mut on, PX, m.tri(t).map(|i| q[i]));
                    }
                }
            }
            plug(&mut on, PX, (fill * 1.6 / step).powi(2) as usize);
            on
        };
        let (a, b) = (mask(hi), mask(low));
        let mut l: Vec<f32> = Vec::new();
        for y in 1..PX - 1 {
            for x in 1..PX - 1 {
                let i = y * PX + x;
                for (p, q) in [(&a, &b), (&b, &a)] {
                    if p[i] && [i - 1, i + 1, i - PX, i + PX].iter().any(|j| !p[*j]) {
                        let r = (0..14i32).find(|r| (-r..=*r).any(|j| [(j, *r), (j, -r), (*r, j), (-r, j)].iter().any(|(dx, dy)| {
                            let (s, t) = (x as i32 + dx, y as i32 + dy);
                            if s < 1 || t < 1 || s >= PX as i32 - 1 || t >= PX as i32 - 1 { return false; }
                            let k = t as usize * PX + s as usize;
                            q[k] && [k - 1, k + 1, k - PX, k + PX].iter().any(|j| !q[*j])
                        }))).unwrap_or(14);
                        l.push(r as f32 * step);
                    }
                }
            }
        }
        l
    });
    let mut all: Vec<f32> = far.concat();
    all.sort_by(f32::total_cmp);
    if all.is_empty() { (0.0, 0.0) } else { (all[all.len() / 2], all[(all.len() * 98 / 100).min(all.len() - 1)]) }
}

fn plug(on: &mut [bool], n: usize, most: usize) {
    let mut seen = on.to_vec();
    for i in 0..n * n {
        if seen[i] {
            continue;
        }
        seen[i] = true;
        let (mut hole, mut k) = (vec![i], 0);
        while k < hole.len() {
            let j = hole[k];
            k += 1;
            for (q, ok) in [(j.wrapping_sub(1), j % n > 0), (j + 1, j % n < n - 1), (j.wrapping_sub(n), j >= n), (j + n, j + n < n * n)] {
                if ok && !seen[q] {
                    seen[q] = true;
                    hole.push(q);
                }
            }
        }
        if hole.len() <= most {
            hole.into_iter().for_each(|j| on[j] = true);
        }
    }
}

fn paint(on: &mut [bool], n: usize, q: [V2; 3]) {
    let area = (q[1][0] - q[0][0]) * (q[2][1] - q[0][1]) - (q[1][1] - q[0][1]) * (q[2][0] - q[0][0]);
    if area.abs() < 1e-9 {
        return;
    }
    let lim = |k: usize| { let (a, b) = q.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p[k]), b.max(p[k]))); ((a - 0.5).ceil().max(0.0) as usize, (b - 0.5).floor().min(n as f32 - 1.0) as i64) };
    let ((x0, x1), (y0, y1)) = (lim(0), lim(1));
    for y in y0 as i64..=y1 {
        for x in x0 as i64..=x1 {
            let p = [x as f32 + 0.5, y as f32 + 0.5];
            let u = ((p[0] - q[0][0]) * (q[2][1] - q[0][1]) - (p[1] - q[0][1]) * (q[2][0] - q[0][0])) / area;
            let v = ((q[1][0] - q[0][0]) * (p[1] - q[0][1]) - (q[1][1] - q[0][1]) * (p[0] - q[0][0])) / area;
            if u >= 0.0 && v >= 0.0 && u + v <= 1.0 {
                on[y as usize * n + x as usize] = true;
            }
        }
    }
}
