use engine_core_base::fm;
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use std::collections::HashMap;

const LEAST: usize = 6;

pub struct Turned {
    mid: V3,
    axis: [V3; 3],
    line: Vec<V2>,
    ring: bool,
    n: usize,
    mat: u16,
    uv: V2,
    dabs: Vec<(V2, [f32; 3])>,
    flip: bool,
    big: f32,
}

fn wide(s: [[f64; 3]; 3]) -> [V3; 3] {
    let (mut a, mut v) = (s, [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0f64]]);
    for _ in 0..24 {
        for (p, q) in [(0, 1), (0, 2), (1, 2)] {
            if a[p][q].abs() < 1e-30 {
                continue;
            }
            let t = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
            let t = t.signum() / (t.abs() + (t * t + 1.0).sqrt());
            let (c, s) = { let c = 1.0 / (t * t + 1.0).sqrt(); (c, t * c) };
            for k in 0..3 {
                (a[k][p], a[k][q]) = (c * a[k][p] - s * a[k][q], s * a[k][p] + c * a[k][q]);
            }
            for k in 0..3 {
                (a[p][k], a[q][k]) = (c * a[p][k] - s * a[q][k], s * a[p][k] + c * a[q][k]);
            }
            for row in &mut v {
                (row[p], row[q]) = (c * row[p] - s * row[q], s * row[p] + c * row[q]);
            }
        }
    }
    [0, 1, 2].map(|k| norm([v[0][k] as f32, v[1][k] as f32, v[2][k] as f32]))
}

fn thinned(l: &[V2], e: f32, ring: bool) -> Vec<usize> {
    fn cut(l: &[V2], a: usize, b: usize, e: f32, on: &mut Vec<bool>) {
        let d = [l[b][0] - l[a][0], l[b][1] - l[a][1]];
        let long = (d[0] * d[0] + d[1] * d[1]).max(1e-20);
        let far = (a + 1..b).map(|i| {
            let q = [l[i][0] - l[a][0], l[i][1] - l[a][1]];
            let t = ((q[0] * d[0] + q[1] * d[1]) / long).clamp(0.0, 1.0);
            ((q[0] - d[0] * t).hypot(q[1] - d[1] * t), i)
        }).max_by(|x, y| x.0.total_cmp(&y.0).then(y.1.cmp(&x.1)));
        if let Some((off, i)) = far.filter(|f| f.0 > e) {
            on[i] = true;
            let _ = off;
            cut(l, a, i, e, on);
            cut(l, i, b, e, on);
        }
    }
    let n = l.len();
    let mut on = vec![false; n];
    (on[0], on[n - 1]) = (true, !ring);
    if ring {
        let half = (0..n).max_by(|a, b| { let f = |i: &usize| (l[*i][0] - l[0][0]).hypot(l[*i][1] - l[0][1]); f(a).total_cmp(&f(b)).then(b.cmp(a)) }).unwrap_or(n / 2).max(1);
        on[half] = true;
        let mut round: Vec<V2> = l.to_vec();
        round.push(l[0]);
        let mut more = vec![false; n + 1];
        cut(&round, 0, half, e, &mut more);
        cut(&round, half, n, e, &mut more);
        (0..n).for_each(|i| on[i] |= more[i]);
    } else {
        for (a, b) in [(0, 1), (n - 1, n - 2)] {
            on[b] |= l[a][0] == 0.0 && (l[a][1] - l[b][1]).abs() < 1e-3 * l[b][0];
        }
        let hold: Vec<usize> = (0..n).filter(|i| on[*i]).collect();
        hold.windows(2).for_each(|w| cut(l, w[0], w[1], e, &mut on));
    }
    (0..n).filter(|i| on[*i]).collect()
}

fn slice(m: &Mesh, tris: &[usize], mid: V3, a: V3, d: V3) -> Option<(Vec<V2>, bool)> {
    let s = cross(a, d);
    let mut segs: Vec<[V2; 2]> = Vec::new();
    for t in tris {
        let p = m.tri_pos(*t).map(|p| sub(p, mid));
        let k = p.map(|p| dot(p, s));
        let mut hit: Vec<V2> = Vec::new();
        for i in 0..3 {
            let j = (i + 1) % 3;
            if (k[i] > 0.0) != (k[j] > 0.0) {
                let q = if k[i] < k[j] { lerp(p[i], p[j], k[i] / (k[i] - k[j])) } else { lerp(p[j], p[i], k[j] / (k[j] - k[i])) };
                hit.push([dot(q, d), dot(q, a)]);
            }
        }
        if let [x, y] = hit[..] {
            let (x, y) = if x[0] >= y[0] { (x, y) } else { (y, x) };
            if x[0] > 0.0 {
                let y = if y[0] < 0.0 { let t = x[0] / (x[0] - y[0]); [0.0, x[1] + (y[1] - x[1]) * t] } else { y };
                segs.push([x, y]);
            }
        }
    }
    let size = segs.iter().flatten().fold(0f32, |m, p| m.max(p[0].abs()).max(p[1].abs())).max(1e-9);
    let key = |p: V2| p.map(|x| (x / size * 2e4).round() as i32);
    let mut at: HashMap<[i32; 2], Vec<usize>> = HashMap::new();
    let segs: Vec<[V2; 2]> = segs.into_iter().filter(|s| key(s[0]) != key(s[1])).collect();
    segs.iter().enumerate().for_each(|(i, s)| s.iter().for_each(|p| at.entry(key(*p)).or_default().push(i)));
    if segs.len() < 2 || at.values().any(|l| l.len() > 2) {
        return None;
    }
    let mut ends: Vec<[i32; 2]> = at.iter().filter(|x| x.1.len() == 1).map(|x| *x.0).collect();
    ends.sort_unstable();
    if ends.len() != 0 && ends.len() != 2 {
        return None;
    }
    let ring = ends.is_empty();
    let mut now = if ring { key(segs[0][0]) } else { ends[0] };
    let (mut used, mut line) = (vec![false; segs.len()], Vec::new());
    loop {
        let Some(i) = at[&now].iter().copied().find(|i| !used[*i]) else { break };
        used[i] = true;
        let [x, y] = segs[i];
        let (x, y) = if key(x) == now { (x, y) } else { (y, x) };
        if line.is_empty() {
            line.push(x);
        }
        line.push(y);
        now = key(y);
    }
    if used.contains(&false) {
        return None;
    }
    if ring {
        line.pop();
    }
    Some((line, ring))
}

pub fn find(m: &Mesh, tris: &[usize]) -> Option<Turned> {
    let mat = m.tri_mat[tris[0]];
    let uv = m.uv[m.tri(tris[0])[0]];
    if tris.len() < 20 || tris.iter().any(|t| m.tri_mat[*t] != mat) {
        return None;
    }
    let spots: Vec<(V3, V3, f32)> = tris.iter().map(|t| { let n = m.face_normal(*t); let p = m.tri_pos(*t); (mul(add(add(p[0], p[1]), p[2]), 1.0 / 3.0), norm(n), len(n) * 0.5) }).collect();
    let all: f64 = spots.iter().map(|s| s.2 as f64).sum();
    let mid = [0, 1, 2].map(|k| (spots.iter().map(|s| s.0[k] as f64 * s.2 as f64).sum::<f64>() / all.max(1e-30)) as f32);
    let mut cov = [[0f64; 3]; 3];
    for (p, _, w) in &spots {
        let q = sub(*p, mid);
        (0..3).for_each(|i| (0..3).for_each(|j| cov[i][j] += q[i] as f64 * q[j] as f64 * *w as f64));
    }
    let mut deg: HashMap<[u32; 3], usize> = HashMap::new();
    tris.iter().flat_map(|t| m.tri_pos(*t)).for_each(|p| *deg.entry(p.map(|x| (x + 0.0).to_bits())).or_default() += 1);
    let pole = deg.iter().max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0))).map(|x| norm_or(sub(x.0.map(f32::from_bits), mid), Y)).unwrap_or(Y);
    [pole, Y].into_iter().chain(wide(cov)).chain([X, Z]).find_map(|a| about(m, tris, &spots, mid, a, (mat, uv)))
}

fn about(m: &Mesh, tris: &[usize], spots: &[(V3, V3, f32)], mid: V3, a: V3, (mat, uv): (u16, V2)) -> Option<Turned> {
    let (u, v) = { let u = perp(a); (u, cross(a, u)) };
    let two = 2.0 * std::f32::consts::PI;
    let mut faces: Vec<(f32, f32)> = Vec::new();
    for (p, n, w) in spots {
        let (nu, nv) = (dot(*n, u), dot(*n, v));
        let side = nu.hypot(nv);
        if side < 0.12 {
            continue;
        }
        let q = sub(*p, mid);
        let (qu, qv) = (dot(q, u), dot(q, v));
        if (nu * qv - nv * qu).abs() > side * qu.hypot(qv) * 0.62 {
            return None;
        }
        let f = if nu * qu + nv * qv < 0.0 { fm::atan2f(-nv, -nu) } else { fm::atan2f(nv, nu) };
        faces.push((f.rem_euclid(two), w * side));
    }
    faces.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut fans: Vec<(f32, f32)> = Vec::new();
    for (f, w) in faces {
        match fans.last_mut() {
            Some(l) if f - l.0 < 0.012 => *l = ((l.0 * l.1 + f * w) / (l.1 + w).max(1e-20), l.1 + w),
            _ => fans.push((f, w)),
        }
    }
    if fans.len() > 1 && fans[0].0 + two - fans[fans.len() - 1].0 < 0.012 {
        let l = fans.pop()?;
        fans[0].1 += l.1;
    }
    let n = fans.len();
    let step = two / n.max(1) as f32;
    if n < LEAST || n > 200 {
        return None;
    }
    let mean = fans.iter().map(|f| f.1).sum::<f32>() / n as f32;
    if (0..n).any(|i| { let gap = (fans[(i + 1) % n].0 - fans[i].0).rem_euclid(two); (gap - step).abs() > step * 0.06 + 0.004 || (fans[i].1 - mean).abs() > mean * 0.05 }) {
        return None;
    }
    let off = step * 0.137;
    let at = fans[0].0 + off;
    let d = add(mul(u, fm::cosf(at)), mul(v, fm::sinf(at)));
    let (mut line, ring) = slice(m, tris, mid, a, d)?;
    let grow = fm::cosf(off) / fm::cosf(step * 0.5);
    let big = line.iter().fold(0f32, |m, p| m.max(p[0] * grow));
    line.iter_mut().for_each(|p| p[0] = if p[0] * grow < big * 2e-3 { 0.0 } else { p[0] * grow });
    let line: Vec<V2> = thinned(&line, big * 2e-3, ring).into_iter().map(|i| line[i]).collect();
    if line.len() < 2 || ring && line.len() < 3 || !ring && (line[0][0] > 0.0) != (line[line.len() - 1][0] > 0.0) {
        return None;
    }
    let dabs = tris.iter().flat_map(|t| m.tri(*t)).map(|i| {
        let q = sub(m.pos[i], mid);
        let c = m.col[i];
        ([dot(q, u).hypot(dot(q, v)), dot(q, a)], [c[0] as f32, c[1] as f32, c[2] as f32])
    }).collect();
    let face = add(mul(u, fm::cosf(fans[0].0 - step * 0.5)), mul(v, fm::sinf(fans[0].0 - step * 0.5)));
    let mut out = Turned { mid, axis: [face, a, cross(face, a)], line, ring, n, mat, uv, dabs, flip: false, big };
    let own = |m: &Mesh| (0..m.nt()).map(|t| { let p = m.tri_pos(t).map(|p| sub(p, mid)); dot(p[0], cross(p[1], p[2])) as f64 / 6.0 }).sum::<f64>();
    let was: f64 = tris.iter().map(|t| { let p = m.tri_pos(*t).map(|p| sub(p, mid)); dot(p[0], cross(p[1], p[2])) as f64 / 6.0 }).sum();
    let mut trial = Mesh::new();
    trial.mats = m.mats.clone();
    out.build(&mut trial, 0.0);
    let (got, area) = (own(&trial), (0..trial.nt()).map(|t| len(trial.face_normal(t)) as f64 * 0.5).sum::<f64>());
    let skin: f64 = spots.iter().map(|s| s.2 as f64).sum();
    out.flip = got * was < 0.0;
    ((got.abs() - was.abs()).abs() < was.abs() * 0.03 + 1e-12 && (area - skin).abs() < skin * 0.03).then_some(out)
}

impl Turned {
    pub fn sides(&self, e: f32) -> usize {
        let least = if e > self.big * 1.2 { 4 } else { LEAST };
        if e <= 0.0 { self.n } else { ((std::f32::consts::PI / (1.0 - (e / self.big).min(0.9)).acos()).ceil() as usize).clamp(least, self.n.max(least)).min(self.n) }
    }

    pub fn off(&self, e: f32) -> f32 {
        e.min(self.big * (1.0 - fm::cosf(std::f32::consts::PI / LEAST as f32)))
    }

    pub fn build(&self, out: &mut Mesh, e: f32) {
        let n = self.sides(e);
        let slack = if self.ring { let (lo, hi) = self.line.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(a, b), p| ([a[0].min(p[0]), a[1].min(p[1])], [b[0].max(p[0]), b[1].max(p[1])])); (hi[0] - lo[0]).min(hi[1] - lo[1]) * 0.16 } else { self.big * 0.2 };
        let keep = if e > 0.0 { thinned(&self.line, e.min(slack), self.ring) } else { (0..self.line.len()).collect() };
        let line: Vec<V2> = keep.iter().map(|i| self.line[*i]).collect();
        let count = if self.ring { line.len() } else { line.len() - 1 };
        let tone: Vec<[u8; 4]> = line.iter().map(|p| {
            let (mut sum, mut all) = ([0f32; 3], 0f32);
            for (q, c) in &self.dabs {
                let w = 1.0 / (((q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2)) / (self.big * self.big) + 1e-5).powi(2);
                (0..3).for_each(|k| sum[k] += c[k] * w);
                all += w;
            }
            let c = sum.map(|x| (x / all.max(1e-20) + 0.5).clamp(0.0, 255.0) as u8);
            [c[0], c[1], c[2], 255]
        }).collect();
        let side = |i: usize| { let (p, q) = (line[i], line[(i + 1) % line.len()]); let d = [q[1] - p[1], p[0] - q[0]]; let l = d[0].hypot(d[1]).max(1e-20); [d[0] / l, d[1] / l] };
        let lean = |i: usize, j: Option<usize>| { let a = side(i); let Some(j) = j else { return a }; let b = side(j); if a[0] * b[0] + a[1] * b[1] < 0.8 { return a; } let s = [a[0] + b[0], a[1] + b[1]]; let l = s[0].hypot(s[1]).max(1e-20); [s[0] / l, s[1] / l] };
        let sign = if self.flip { -1.0 } else { 1.0 };
        for i in 0..count {
            let j = (i + 1) % line.len();
            let before = if self.ring { Some((i + count - 1) % count) } else { i.checked_sub(1) };
            let after = if self.ring { Some((i + 1) % count) } else { Some(i + 1).filter(|k| *k < count) };
            let (np, nq) = (lean(i, before), lean(i, after));
            let flat = |p: V2, q: V2| p[0] == 0.0 && (p[1] - q[1]).abs() < q[0] * 1e-3;
            let mut hoop = |k: usize, nn: V2| -> Vec<u32> {
                (0..if line[k][0] == 0.0 { 1 } else { n }).map(|s| {
                    let f = 2.0 * std::f32::consts::PI * s as f32 / n as f32;
                    let d = add(mul(self.axis[0], fm::cosf(f)), mul(self.axis[2], -fm::sinf(f)));
                    let p = add(add(self.mid, mul(d, line[k][0])), mul(self.axis[1], line[k][1]));
                    let nrm = norm_or(mul(add(mul(d, nn[0]), mul(self.axis[1], nn[1])), sign), Y);
                    out.push(p, nrm, self.uv, tone[k])
                }).collect()
            };
            let caps = [flat(line[i], line[j]), flat(line[j], line[i])];
            let (a, b) = (if caps[0] { Vec::new() } else { hoop(i, np) }, if caps[1] { Vec::new() } else { hoop(j, nq) });
            let mut tri = |x: u32, y: u32, z: u32| if self.flip { out.push_tri(x, z, y, self.mat) } else { out.push_tri(x, y, z, self.mat) };
            if caps[0] {
                (1..n as u32 - 1).for_each(|s| tri(b[0], b[s as usize + 1], b[s as usize]));
            } else if caps[1] {
                (1..n as u32 - 1).for_each(|s| tri(a[0], a[s as usize], a[s as usize + 1]));
            } else {
                for s in 0..n {
                    let t = (s + 1) % n;
                    match (a.len(), b.len()) {
                        (1, 1) => {}
                        (1, _) => tri(a[0], b[t], b[s]),
                        (_, 1) => tri(a[s], a[t], b[0]),
                        _ => {
                            tri(a[s], a[t], b[t]);
                            tri(a[s], b[t], b[s]);
                        }
                    }
                }
            }
        }
    }
}
