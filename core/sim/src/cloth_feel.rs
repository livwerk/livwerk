use crate::cloth::Cloth;
use crate::grid::Grid;
use crate::wall::{Place, Touch, Wall};
use engine_core_mesh::v::*;
use engine_core_trace::tri::TriBvh;

pub struct Press {
    pub who: [u32; 3],
    pub share: V3,
    pub wall: u32,
    pub from: V3,
    pub to: V3,
    pub n: V3,
    pub pad: f32,
}

pub type Layer = (u32, u32);

const MANY: usize = 9000;

fn split<T: Send>(n: usize, f: &(dyn Fn(usize) -> T + Sync)) -> Vec<T> {
    if n < MANY {
        return (0..n).map(f).collect();
    }
    let size = n.div_ceil(6);
    engine_core_trace::par::rows(n.div_ceil(size) as u32, 6, &|k| (k as usize * size..((k as usize + 1) * size).min(n)).map(f).collect::<Vec<T>>()).into_iter().flatten().collect()
}

pub fn touches(c: &Cloth, walls: &[Wall], at: &[Place], skip: u32, dt: f32) -> Vec<Press> {
    let base = c.of.thick + c.edge * 0.6 + 0.01;
    let fast = c.speed() * dt;
    let (lo, hi) = c.x.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| (vmin(l, *p), vmax(h, *p)));
    let mut out = Vec::new();
    for (k, w) in walls.iter().enumerate().filter(|(k, w)| *k as u32 != skip && !w.limp && !w.is_empty() && at[*k].live) {
        let (l, h) = w.bounds();
        let (a, b) = (0..8).map(|i| at[k].next.point([0, 1, 2].map(|a| if i >> a & 1 == 0 { l[a] } else { h[a] }))).fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| (vmin(l, p), vmax(h, p)));
        let base = base + w.pad;
        let far = base + fast + (0..8).map(|i| { let q = [0, 1, 2].map(|a| if i >> a & 1 == 0 { l[a] } else { h[a] }); dist(at[k].now.point(q), at[k].next.point(q)) }).fold(0.0, f32::max);
        if (0..3).any(|i| a[i] > hi[i] + far || b[i] < lo[i] - far) {
            continue;
        }
        let feel = |p: V3, v: V3| w.feel(k as u32, &at[k], p, madd(p, v, dt), base + len(v) * dt, c.of.thick);
        let own: Vec<Option<Touch>> = split(c.x.len(), &|i| feel(c.x[i], c.v[i]));
        let put = |who: [u32; 3], share: V3, t: Touch| Press { who, share, wall: k as u32, from: t.from, to: t.to, n: t.n, pad: w.pad };
        out.extend(own.iter().enumerate().filter_map(|(i, t)| Some(put([i as u32, 0, 0], [1.0, 0.0, 0.0], (*t)?))));
        let bent = |a: u32, b: u32| matches!((&own[a as usize], &own[b as usize]), (Some(p), Some(q)) if dot(p.n, q.n) < 0.96);
        let sides: Vec<Press> = split(c.pull.len(), &|e| {
            let (a, b, _) = c.pull[e];
            if !bent(a, b) {
                return None;
            }
            let (x, v) = ([c.x[a as usize], c.x[b as usize]], [c.v[a as usize], c.v[b as usize]]);
            let best = [0.25f32, 0.5, 0.75].into_iter().filter_map(|s| Some((s, feel(lerp(x[0], x[1], s), lerp(v[0], v[1], s))?))).min_by(|p, q| p.1.gap.total_cmp(&q.1.gap))?;
            Some(put([a, b, 0], [1.0 - best.0, best.0, 0.0], best.1))
        }).into_iter().flatten().collect();
        let mids: Vec<Press> = split(c.tris.len(), &|t| {
            let [a, b, d] = c.tris[t];
            if !bent(a, b) && !bent(b, d) {
                return None;
            }
            let m = |l: &[V3]| mul(add(add(l[a as usize], l[b as usize]), l[d as usize]), 1.0 / 3.0);
            Some(put([a, b, d], [1.0 / 3.0; 3], feel(m(&c.x), m(&c.v))?))
        }).into_iter().flatten().collect();
        out.extend(sides);
        out.extend(mids);
    }
    out
}

pub fn layers(c: &Cloth, dt: f32) -> Vec<Layer> {
    let gap = c.edge * 0.86;
    let mean = mul(c.v.iter().fold([0.0; 3], |s, v| add(s, *v)), 1.0 / c.v.len().max(1) as f32);
    let slack = (c.v.iter().map(|v| dist(*v, mean)).fold(0.0, f32::max) * 2.0 * dt).min(gap * 6.0);
    let g = Grid::new(&c.x, gap + slack);
    split(c.x.len(), &|i| {
        let mut out = Vec::new();
        let p = c.x[i];
        g.near(p, gap + slack, |j| {
            let j = j as usize;
            if j <= i {
                return;
            }
            let d = sub(c.x[j], p);
            let reach = gap + (len(sub(c.v[i], c.v[j])) * dt).min(slack);
            if dot(d, d) < reach * reach && dist(c.rest[i], c.rest[j]) > gap * 1.15 {
                out.push((i as u32, j as u32));
            }
        });
        out.sort_unstable();
        out
    }).into_iter().flatten().collect()
}

pub fn meet(a: &mut Cloth, b: &mut Cloth, was: (&[V3], &[V3])) {
    let gap = (a.edge + b.edge) * 0.48;
    let grid = Grid::new(&b.x, gap * 2.0);
    let (ma, mb) = (1.0 / a.mass(), 1.0 / b.mass());
    let mut pairs: Vec<Layer> = Vec::new();
    for (i, p) in a.x.iter().enumerate() {
        grid.near(*p, gap * 2.0, |j| pairs.push((i as u32, j)));
    }
    pairs.sort_unstable();
    for round in 0..3 {
        for (i, j) in &pairs {
            let (i, j) = (*i as usize, *j as usize);
            let (wa, wb) = (if a.fixed[i] { 0.0 } else { ma }, if b.fixed[j] { 0.0 } else { mb });
            if wa + wb <= 0.0 {
                continue;
            }
            let (d, d0) = (sub(b.x[j], a.x[i]), sub(was.1[j], was.0[i]));
            let (l, l0) = (len(d), len(d0));
            let along = if l0 > 1e-9 { dot(d, d0) / l0 } else { 0.0 };
            let (n, deep) = if along < 0.0 && l * l - along * along < gap * gap * 0.5 && l0 < gap * 4.0 {
                (mul(d0, 1.0 / l0), l0.min(gap) - along)
            } else if l < gap && l > 1e-9 {
                (mul(d, 1.0 / l), gap - l)
            } else {
                continue;
            };
            let by = mul(n, deep.min(gap) / (wa + wb));
            a.x[i] = madd(a.x[i], by, -wa);
            b.x[j] = madd(b.x[j], by, wb);
            let rel = sub(b.v[j], a.v[i]);
            let into = -dot(rel, n);
            let side = madd(rel, n, into);
            let mut j_ = if into > 0.0 { mul(n, into / (wa + wb)) } else { [0.0; 3] };
            if round == 0 {
                j_ = madd(j_, side, -0.2 / (wa + wb));
            }
            a.v[i] = madd(a.v[i], j_, -wa);
            b.v[j] = madd(b.v[j], j_, wb);
        }
    }
}

fn pierced(c: &Cloth) -> Vec<(u32, u32, u32)> {
    let tris: Vec<[V3; 3]> = c.tris.iter().map(|t| t.map(|k| c.x[k as usize])).collect();
    let b = TriBvh::build(&tris);
    c.pull.iter().filter_map(|(i, j, _)| {
        let (p, q) = (c.x[*i as usize], c.x[*j as usize]);
        let h = b.closest(p, sub(q, p), 1e-4, 1.0 - 1e-4, &mut |t, _, _, _| !c.tris[t as usize].iter().any(|k| k == i || k == j))?;
        Some((*i, *j, h.tri))
    }).collect()
}

pub fn crossings(c: &Cloth) -> usize {
    pierced(c).len()
}

pub fn untangle(c: &mut Cloth) -> Vec<Layer> {
    let found = pierced(c);
    let mut knots: Vec<Layer> = Vec::new();
    let back = c.edge * 0.3;
    let mut shift = vec![([0f32; 3], 0f32); if found.is_empty() { 0 } else { c.x.len() }];
    for (i, j, t) in found {
        let t = c.tris[t as usize];
        knots.extend([i, j].iter().flat_map(|a| t.map(|b| (*a.min(&b), *a.max(&b)))));
        let p = t.map(|k| c.x[k as usize]);
        let n = norm_or(cross(sub(p[1], p[0]), sub(p[2], p[0])), Y);
        let (di, dj) = (dot(sub(c.x[i as usize], p[0]), n), dot(sub(c.x[j as usize], p[0]), n));
        let (k, d) = if di.abs() <= dj.abs() { (i, di) } else { (j, dj) };
        let by = mul(n, -d.signum() * (d.abs() + back).min(c.edge * 1.5));
        for (who, s) in [(k, 0.6), (t[0], -0.15), (t[1], -0.15), (t[2], -0.15)] {
            let e = &mut shift[who as usize];
            (e.0, e.1) = (madd(e.0, by, s), e.1 + 1.0);
        }
    }
    for (i, (by, n)) in shift.into_iter().enumerate().filter(|x| x.1.1 > 0.0) {
        if !c.fixed[i] {
            c.x[i] = madd(c.x[i], by, 1.0 / n);
        }
    }
    knots.sort_unstable();
    knots.dedup();
    knots
}

pub fn deepest(c: &Cloth, walls: &[Wall], at: &[Place], skip: u32) -> f32 {
    let mut most = 0f32;
    for (k, w) in walls.iter().enumerate().filter(|(k, w)| *k as u32 != skip && !w.is_empty() && at[*k].live) {
        let l = split(c.x.len(), &|i| w.feel(k as u32, &at[k], c.x[i], c.x[i], c.edge, c.of.thick).map_or(0.0, |t| -t.gap));
        most = l.into_iter().fold(most, f32::max);
    }
    most
}
