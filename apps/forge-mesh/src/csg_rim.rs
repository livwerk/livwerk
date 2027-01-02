use crate::bool_isect::{P3, cross, dot, norm, sub};
use crate::bool_net::len;
use crate::bool_sure::{Seam, wide};
use engine_core_mesh::Mesh;

pub struct Rim {
    pub size: f64,
    pub arcs: usize,
    pub tile: [f32; 2],
}

pub struct Tool {
    pub mesh: Mesh,
    pub cut: bool,
}

struct Ring {
    p: P3,
    s: [P3; 2],
    n: [[P3; 2]; 2],
    along: f64,
}

fn add(a: P3, b: P3, k: f64) -> P3 {
    [0, 1, 2].map(|i| a[i] + b[i] * k)
}

fn reach(list: &[(P3, P3, f64)]) -> P3 {
    let (mut m, mut r) = ([[0.0; 3]; 3], [0.0; 3]);
    for (d, n, t) in list {
        for i in 0..3 {
            (0..3).for_each(|j| m[i][j] += d[i] * d[j] + n[i] * n[j]);
            r[i] += d[i] * t;
        }
    }
    (0..3).for_each(|k| m[k][k] += 1e-4);
    let c = [cross(m[1], m[2]), cross(m[2], m[0]), cross(m[0], m[1])];
    let det = dot(m[0], c[0]);
    let o = [0, 1, 2].map(|k| (c[0][k] * r[0] + c[1][k] * r[1] + c[2][k] * r[2]) / det);
    let most = list.iter().map(|x| x.2).fold(0.0, f64::max) * 3.0;
    let l = len(o);
    if l > most { o.map(|x| x * most / l) } else { o }
}

fn convex(s: &Seam) -> Option<bool> {
    let turn = dot(s.n[0], s.n[1]);
    if turn > 0.93 { None } else { Some(dot(s.n[0], s.d[1]) < 0.0) }
}

fn rings(l: &[Seam], round: bool, ends: Option<P3>, size: f64) -> Vec<Ring> {
    let n = l.len();
    let run = |s: &Seam| if round { (size / engine_core_base::fm::tan(wide(s.d) * 0.5)).min(size * 3.0) } else { size };
    let count = n + ends.is_some() as usize;
    let mut along = 0.0;
    (0..count).map(|i| {
        let near: Vec<&Seam> = match ends { Some(_) => l[i.saturating_sub(1)..(i + 1).min(n)].iter().collect(), None => vec![&l[(i + n - 1) % n], &l[i]] };
        let (from, to) = (near[0], near[near.len() - 1]);
        let p = if i < n { l[i].p } else { ends.unwrap_or(l[0].p) };
        if i > 0 {
            along += len(sub(p, l[i - 1].p));
        }
        let t = near.iter().map(|x| run(x)).sum::<f64>() / near.len() as f64;
        let s = [0, 1].map(|k| {
            let m = norm(add(from.d[k], to.d[k], 1.0));
            let flat = dot(m, from.d[k]);
            if flat > 0.95 { m.map(|x| x * t / flat) } else { reach(&near.iter().map(|x| (x.d[k], x.n[k], t)).collect::<Vec<_>>()) }
        });
        let n = if ends.is_some() && i == 0 { [to.s[0]; 2] } else if i == n { [from.s[1]; 2] } else { [from.s[1], to.s[0]] };
        Ring { p, s, n, along }
    }).collect()
}

fn sweep(mut r: Vec<Ring>, dirs: &[P3], closed: bool, cut: bool, arcs: usize, rim: &Rim, mat: &str) -> Result<Mesh, P3> {
    let mut e: Vec<P3> = dirs.to_vec();
    loop {
        let n = r.len();
        let bad = (0..if closed { n } else { n - 1 }).find(|i| { let (a, b) = (&r[*i], &r[(i + 1) % n]); (0..2).any(|k| dot(sub(add(b.p, b.s[k], 1.0), add(a.p, a.s[k], 1.0)), e[*i]) <= 0.0) });
        let Some(i) = bad else { break };
        let turn = |k: usize| if !closed && (k == 0 || k == n - 1) { f64::INFINITY } else { 1.0 - dot(e[(k + e.len() - 1) % e.len()], e[k % e.len()]) };
        let drop = if turn(i) < turn((i + 1) % n) { i } else { (i + 1) % n };
        let edge = len(sub(r[(i + 1) % n].p, r[i].p));
        if edge > rim.size * 1.2 || n < 5 || turn(drop) > if edge < rim.size * 0.6 { 1.2 } else { 0.3 } {
            return Err(r[i].p);
        }
        r.remove(drop);
        e.remove(drop.min(e.len() - 1));
        let n = r.len();
        for k in 0..e.len() {
            e[k] = norm(sub(r[(k + 1) % n].p, r[k].p));
        }
    }
    let mut m = Mesh::new();
    let mat = m.mat(mat);
    let (out, near) = (if cut { 1.0 } else { -1.0 }, (rim.size * 0.3).max(2e-4));
    let rows = arcs + 5;
    let section = |g: &Ring, side: usize| -> Vec<(P3, P3, f64)> {
        let (a, b) = (add(g.p, g.s[0], 1.0), add(g.p, g.s[1], 1.0));
        let n = g.n[side];
        let up = [0, 1].map(|k| norm(add(g.n[0][k], g.n[1][k], 1.0)));
        let mid = norm(add(add(norm(g.s[0]), norm(g.s[1]), 1.0), add(up[0], up[1], 1.0), -out));
        let half = engine_core_base::fm::sin(wide([g.s[0], g.s[1]]) * 0.5);
        let chord = len(sub(a, b));
        let mut l = vec![(add(g.p, mid, -near), mid, 0.0), (add(a, up[0], near * out), n[0], 0.0)];
        l.extend((0..=arcs).map(|k| {
            let t = k as f64 / arcs as f64;
            let (x, y, z) = ((1.0 - t) * (1.0 - t), 2.0 * t * (1.0 - t) * half, t * t);
            let w = if arcs > 1 { x + y + z } else { 1.0 };
            let p = if arcs > 1 { [0, 1, 2].map(|i| (a[i] * x + g.p[i] * y + b[i] * z) / w) } else if k == 0 { a } else { b };
            let up = if arcs > 1 { norm([0, 1, 2].map(|i| n[0][i] * (1.0 - t) + n[1][i] * t)) } else { norm(add(n[0], n[1], 1.0)) };
            (p, up, chord * t)
        }));
        l.push((add(b, up[1], near * out), n[1], chord));
        l
    };
    let n = r.len();
    let strips = if closed { n } else { n - 1 };
    let mut ids: Vec<[Vec<u32>; 2]> = Vec::new();
    let total = r[n - 1].along + len(sub(r[0].p, r[n - 1].p));
    for i in 0..strips {
        ids.push([(&r[i], 1), (&r[(i + 1) % n], 0)].map(|(g, side)| section(g, side).into_iter().map(|(p, up, w)| {
            let v = if side == 0 && i + 1 == n { total } else { g.along };
            m.push(p.map(|x| x as f32), up.map(|x| (x * -out) as f32), [w as f32 / rim.tile[0], v as f32 / rim.tile[1]], [255; 4])
        }).collect()));
    }
    for [a, b] in &ids {
        for k in 0..rows - 1 {
            let j = (k + 1) % (rows - 1);
            m.push_tri(a[k], b[k], b[j], mat);
            m.push_tri(a[k], b[j], a[j], mat);
        }
    }
    if !closed {
        for (l, back) in [(ids[0][0].clone(), true), (ids[strips - 1][1].clone(), false)] {
            for k in 1..rows - 2 {
                let (x, y) = if back { (l[k], l[k + 1]) } else { (l[k + 1], l[k]) };
                m.push_tri(l[0], x, y, mat);
            }
        }
    }
    if m.volume() < 0.0 {
        for t in m.idx.chunks_exact_mut(3) {
            t.swap(1, 2);
        }
    }
    Ok(m)
}

fn trimmed(mut l: Vec<Seam>, mut end: P3, size: f64) -> (Vec<Seam>, P3) {
    for back in [false, true] {
        if back {
            let n = l.len();
            let mut m: Vec<Seam> = (0..n).rev().map(|i| { let s = &l[i]; Seam { p: if i + 1 < n { l[i + 1].p } else { end }, n: s.n, d: s.d, s: [s.s[1], s.s[0]] } }).collect();
            std::mem::swap(&mut l, &mut m);
            end = m[0].p;
        }
        let at = |i: usize| if i < l.len() { l[i].p } else { end };
        let mut far = 0.0;
        let main = (0..l.len()).find(|i| { let e = len(sub(at(i + 1), at(*i))); far += e; e > size * 0.6 || far > size * 1.5 }).unwrap_or(0);
        let alike = |a: &Seam, b: &Seam| (0..2).all(|k| dot(a.n[k], b.n[k]) > 0.97 && dot(a.d[k], b.d[k]) > 0.97);
        if main > 0 && !l[..main].iter().all(|s| alike(s, &l[main])) {
            let dir = norm(sub(at(main + 1), at(main)));
            let back = dot(sub(l[0].p, l[main].p), dir);
            let p = add(l[main].p, dir, back.min(0.0));
            l.drain(..main);
            l[0].p = p;
        }
        if back {
            let n = l.len();
            let m: Vec<Seam> = (0..n).rev().map(|i| { let s = &l[i]; Seam { p: if i + 1 < n { l[i + 1].p } else { end }, n: s.n, d: s.d, s: [s.s[1], s.s[0]] } }).collect();
            end = l[0].p;
            l = m;
        }
    }
    (l, end)
}

pub fn tools(seams: Vec<Vec<Seam>>, round: bool, rim: &Rim, mat: &str) -> Result<Vec<Tool>, P3> {
    let mut out = Vec::new();
    let long = |l: &[Seam], end: P3| (0..l.len()).map(|i| len(sub(l.get(i + 1).map_or(end, |s| s.p), l[i].p))).sum::<f64>() / rim.size;
    for l in seams {
        let kinds: Vec<Option<bool>> = l.iter().map(convex).collect();
        let n = l.len();
        let arcs = if round { rim.arcs.max(2) } else { 1 };
        if kinds.iter().all(|k| *k == kinds[0]) {
            if let Some(cut) = kinds[0] {
                let dirs: Vec<P3> = (0..n).map(|i| norm(sub(l[(i + 1) % n].p, l[i].p))).collect();
                match sweep(rings(&l, round, None, rim.size), &dirs, true, cut, arcs, rim, mat) {
                    Ok(mesh) => out.push(Tool { mesh, cut }),
                    Err(p) if long(&l, l[0].p) > 4.0 => return Err(p),
                    _ => {}
                }
            }
            continue;
        }
        let from = (0..n).find(|i| kinds[*i] != kinds[(i + n - 1) % n]).unwrap_or(0);
        let mut l: Vec<Seam> = l;
        l.rotate_left(from);
        let kinds: Vec<Option<bool>> = l.iter().map(convex).collect();
        let mut i = 0;
        while i < n {
            let j = i + kinds[i..].iter().take_while(|k| **k == kinds[i]).count();
            if let Some(cut) = kinds[i].filter(|_| long(&l[i..j], l[j % n].p) > 1.5) {
                let (run, end) = trimmed(l[i..j].to_vec(), l[j % n].p, rim.size);
                let dirs: Vec<P3> = (0..run.len()).map(|k| norm(sub(run.get(k + 1).map_or(end, |s| s.p), run[k].p))).collect();
                match sweep(rings(&run, round, Some(end), rim.size), &dirs, false, cut, arcs, rim, mat) {
                    Ok(mesh) => out.push(Tool { mesh, cut }),
                    Err(p) if long(&run, end) > 4.0 => return Err(p),
                    _ => {}
                }
            }
            i = j;
        }
    }
    Ok(out)
}
