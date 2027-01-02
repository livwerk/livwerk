use crate::rim::{Rim, STEPS, Side, halfway};
use engine_core_mesh::v::*;

#[derive(Clone)]
struct Edge {
    p: Vec<V3>,
    d: Vec<V3>,
    c: Vec<V3>,
    n: Vec<V3>,
}

impl Edge {
    fn back(&self) -> Edge {
        let r = |v: &Vec<V3>| v.iter().rev().copied().collect::<Vec<V3>>();
        Edge { p: r(&self.p), d: r(&self.d), c: r(&self.c), n: r(&self.n) }
    }
    fn ends(&self) -> [V3; 2] {
        [self.p[0], self.p[STEPS]]
    }
    fn shut(&self) -> bool {
        dist(self.p[0], self.p[STEPS]) < 1e-5
    }
    fn from(&self, k: usize) -> Edge {
        let r = |v: &Vec<V3>| (0..=STEPS).map(|i| v[(i + k) % STEPS]).collect::<Vec<V3>>();
        Edge { p: r(&self.p), d: r(&self.d), c: r(&self.c), n: r(&self.n) }
    }
}

fn hermite(t: f32, smooth: u32) -> [f32; 6] {
    let (t2, t3) = (t * t, t * t * t);
    match smooth {
        0 => [1.0 - t, t, 0.0, 0.0, 0.0, 0.0],
        1 => [2.0 * t3 - 3.0 * t2 + 1.0, 3.0 * t2 - 2.0 * t3, t3 - 2.0 * t2 + t, t3 - t2, 0.0, 0.0],
        _ => {
            let (t4, t5) = (t3 * t, t3 * t2);
            [1.0 - 10.0 * t3 + 15.0 * t4 - 6.0 * t5, 10.0 * t3 - 15.0 * t4 + 6.0 * t5, t - 6.0 * t3 + 8.0 * t4 - 3.0 * t5, -4.0 * t3 + 7.0 * t4 - 3.0 * t5, 0.5 * t2 - 1.5 * t3 + 1.5 * t4 - 0.5 * t5, 0.5 * t3 - t4 + 0.5 * t5]
        }
    }
}

fn across(a: &Edge, b: &Edge, i: usize, t: f32, smooth: u32, fix: [V3; 2]) -> V3 {
    let l = dist(a.p[i], b.p[i]);
    let h = hermite(t, smooth);
    let p = add(mul(a.p[i], h[0]), mul(b.p[i], h[1]));
    let p = add(p, add(mul(add(mul(a.d[i], l), fix[0]), h[2]), mul(add(mul(b.d[i], l), fix[1]), -h[3])));
    add(p, add(mul(a.c[i], l * l * h[4]), mul(b.c[i], l * l * h[5])))
}

fn corner_fix(a: &Edge, b: &Edge, at: &Edge, far: &Edge, i: usize) -> V3 {
    let slope = |e: &Edge| mul(sub(e.p[1], e.p[0]), STEPS as f32);
    let u = i as f32 / STEPS as f32;
    let want = |e: &Edge, k: usize| sub(slope(e), mul(a.d[k], dist(a.p[k], b.p[k])));
    let r = add(mul(want(at, 0), (1.0 - u).powi(4)), mul(want(far, STEPS), u.powi(4)));
    madd(r, a.n[i], -dot(r, a.n[i]))
}

fn pick(r: &Rim, goal: V3) -> Edge {
    let score = |s: &Side| r.p.iter().zip(&s.out).map(|(p, o)| dot(*o, norm_or(sub(goal, *p), [0.0; 3]))).sum::<f32>();
    let s = r.sides.iter().max_by(|a, b| score(a).total_cmp(&score(b)));
    match s {
        Some(s) => Edge { p: r.p.clone(), d: s.out.clone(), c: s.n.iter().zip(&s.curl).map(|(n, k)| mul(*n, *k)).collect(), n: s.n.clone() },
        None => Edge { p: r.p.clone(), d: vec![[0.0; 3]; STEPS + 1], c: vec![[0.0; 3]; STEPS + 1], n: vec![[0.0; 3]; STEPS + 1] },
    }
}

fn paired(a: &Edge, b: Edge) -> Edge {
    if a.shut() && b.shut() {
        let turned = |b: &Edge| { let k = (0..STEPS).min_by(|i, j| dist(b.p[*i], a.p[0]).total_cmp(&dist(b.p[*j], a.p[0]))).unwrap_or(0); b.from(k) };
        let far = |b: &Edge| (0..STEPS).map(|i| dist(a.p[i], b.p[i])).sum::<f32>();
        let (x, y) = (turned(&b), turned(&b.back()));
        return if far(&x) <= far(&y) { x } else { y };
    }
    let (s, t) = (a.ends(), b.ends());
    if dist(s[0], t[0]) + dist(s[1], t[1]) <= dist(s[0], t[1]) + dist(s[1], t[0]) { b } else { b.back() }
}

fn looped(l: Vec<Edge>, names: &[String], tol: f32) -> Result<Vec<Edge>, String> {
    let mut left: Vec<(usize, Edge)> = l.into_iter().enumerate().collect();
    let (first, start) = left.remove(0);
    let mut out = vec![start];
    let mut order = vec![first];
    while !left.is_empty() {
        let end = out[out.len() - 1].p[STEPS];
        let (k, flip, gap) = left.iter().enumerate().flat_map(|(k, (_, e))| [(k, false, dist(e.p[0], end)), (k, true, dist(e.p[STEPS], end))]).min_by(|a, b| a.2.total_cmp(&b.2)).ok_or("No edges given")?;
        let (i, e) = left.remove(k);
        if gap > tol {
            return Err(format!("{} and {} do not meet: {:.2} mm apart", names[order[order.len() - 1]], names[i], gap * 1000.0));
        }
        out.push(if flip { e.back() } else { e });
        order.push(i);
    }
    let gap = dist(out[out.len() - 1].p[STEPS], out[0].p[0]);
    if gap > tol {
        return Err(format!("{} and {} do not meet: {:.2} mm apart", names[order[order.len() - 1]], names[first], gap * 1000.0));
    }
    Ok(out)
}

fn weld(e: &mut Edge, a: V3, b: V3) {
    let (x, y) = (sub(a, e.p[0]), sub(b, e.p[STEPS]));
    for i in 0..=STEPS {
        let t = i as f32 / STEPS as f32;
        e.p[i] = add(e.p[i], add(mul(x, 1.0 - t), mul(y, t)));
    }
}

pub fn patch(rims: &[Rim], names: &[String], smooth: u32) -> Result<(Vec<Vec<(V3, V3)>>, bool), String> {
    let mids: Vec<V3> = rims.iter().map(|r| if dist(r.p[0], r.p[STEPS]) < 1e-5 { mul(r.p[..STEPS].iter().fold([0f32; 3], |s, p| add(s, *p)), 1.0 / STEPS as f32) } else { halfway(&r.p) }).collect();
    let goal = |i: usize| mul(mids.iter().enumerate().filter(|(j, _)| *j != i).fold([0f32; 3], |s, (_, p)| add(s, *p)), 1.0 / (rims.len() - 1) as f32);
    let l: Vec<Edge> = rims.iter().enumerate().map(|(i, r)| pick(r, goal(i))).collect();
    let size = rims.iter().map(|r| crate::rim::reach(&r.p)).fold(0.0, f32::max);
    const N: usize = 48;
    let k = smooth as i32 + 1;
    let mut rows: Vec<Vec<V3>> = Vec::new();
    let edges: Vec<Edge>;
    match l.len() {
        2 => {
            let a = l[0].clone();
            let b = paired(&a, l[1].clone());
            rows = (0..=N).map(|j| (0..=STEPS).map(|i| across(&a, &b, i, j as f32 / N as f32, smooth, [[0.0; 3]; 2])).collect()).collect();
            edges = vec![a, b];
        }
        3 | 4 => {
            let mut e = looped(l, names, (size * 0.004).max(5e-4))?;
            let n = e.len();
            let corner: Vec<V3> = (0..n).map(|i| mul(add(e[i].p[0], e[(i + n - 1) % n].p[STEPS]), 0.5)).collect();
            (0..n).for_each(|i| weld(&mut e[i], corner[i], corner[(i + 1) % n]));
            let (a, right, b) = (e[0].clone(), e[1].clone(), e[2].back());
            let left = if n == 4 { Some(e[3].back()) } else { None };
            let dot0 = Edge { p: vec![corner[0]; STEPS + 1], d: vec![[0.0; 3]; STEPS + 1], c: vec![[0.0; 3]; STEPS + 1], n: vec![[0.0; 3]; STEPS + 1] };
            let side = left.clone().unwrap_or(dot0);
            let fix = |x: &Edge, y: &Edge, s: &Edge, r: &Edge, i: usize| if n == 4 && smooth > 0 { [corner_fix(x, y, s, r, i), corner_fix(y, x, &s.back(), &r.back(), i)] } else { [[0.0; 3]; 2] };
            for j in 0..=STEPS {
                let v = j as f32 / STEPS as f32;
                rows.push((0..=STEPS).map(|i| {
                    let u = i as f32 / STEPS as f32;
                    let one = across(&a, &b, i, v, smooth, fix(&a, &b, &side, &right, i));
                    let two = if n == 4 { across(&side, &right, j, u, smooth, fix(&side, &right, &a, &b, j)) } else {
                        let s = (1.0 - u) * dist(right.p[j], corner[0]);
                        add(madd(right.p[j], right.d[j], s), mul(right.c[j], if smooth > 1 { 0.5 * s * s } else { 0.0 }))
                    };
                    let (x, y) = (if n == 4 { u * (1.0 - u) } else { 1.0 - u }, v * (1.0 - v));
                    let (x, y) = (x.powi(k), y.powi(k));
                    if x + y < 1e-12 { if v < 0.5 { a.p[i] } else { b.p[i] } } else { mul(add(mul(one, x), mul(two, y)), 1.0 / (x + y)) }
                }).collect());
            }
            edges = [Some(a), Some(b), left, Some(right)].into_iter().flatten().collect();
        }
        n => return Err(format!("fill takes 2 to 4 edges, got {n}")),
    }
    let shut = edges.len() == 2 && edges[0].shut() && edges[1].shut();
    let (nv, nu) = (rows.len(), rows[0].len());
    let p = |j: usize, i: usize| rows[j][i];
    let mut nrm: Vec<Vec<V3>> = (0..nv).map(|j| (0..nu).map(|i| {
        let (l, r) = if shut { (p(j, (i + nu - 2) % (nu - 1)), p(j, (i + 1) % (nu - 1))) } else { (p(j, i.saturating_sub(1)), p(j, (i + 1).min(nu - 1))) };
        cross(sub(r, l), sub(p((j + 1).min(nv - 1), i), p(j.saturating_sub(1), i)))
    }).collect()).collect();
    for j in 0..nv {
        for i in 0..nu {
            if len(nrm[j][i]) < 1e-14 {
                nrm[j][i] = nrm[j.clamp(1, nv - 2)][i.clamp(1, nu - 2)];
            }
            nrm[j][i] = norm_or(nrm[j][i], Y);
        }
    }
    if smooth > 0 {
        let mut set = |j: usize, i: usize, n: V3| if len(n) > 0.5 { nrm[j][i] = if dot(nrm[j][i], n) < 0.0 { mul(n, -1.0) } else { n } };
        (0..nu).for_each(|i| { set(0, i, edges[0].n[i]); set(nv - 1, i, edges[1].n[i]) });
        if edges.len() == 4 {
            (1..nv - 1).for_each(|j| set(j, 0, edges[2].n[j]));
        }
        if edges.len() > 2 {
            (1..nv - 1).for_each(|j| set(j, nu - 1, edges[edges.len() - 1].n[j]));
        }
    }
    Ok((rows.into_iter().zip(nrm).map(|(r, n)| r.into_iter().zip(n).collect()).collect(), shut))
}
