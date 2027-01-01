use engine_core_base::fm;
use engine_core_mesh::mesh::Mb;
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, normals, poly};

pub struct Cut {
    pub at: V3,
    pub ring: Vec<V2>,
    pub turn: f32,
    pub scale: V2,
    pub facing: Option<V3>,
}

pub struct How {
    pub curve: bool,
    pub looped: bool,
    pub caps: bool,
    pub crease: f32,
    pub slack: f32,
    pub up: Option<V3>,
}

fn ccw(r: &[V2]) -> Vec<V2> {
    let mut r = r.to_vec();
    if poly::area2(&r) < 0.0 {
        r.reverse();
    }
    r
}

fn from_right(r: &[V2]) -> Vec<V2> {
    let n = r.len();
    let c = r.iter().fold([0f32; 2], |s, p| [s[0] + p[0] / n as f32, s[1] + p[1] / n as f32]);
    let mut best: Option<(f32, usize, f32)> = None;
    for i in 0..n {
        let (a, b) = (r[i], r[(i + 1) % n]);
        if (a[1] > c[1]) == (b[1] > c[1]) {
            continue;
        }
        let t = (c[1] - a[1]) / (b[1] - a[1]);
        let x = a[0] + (b[0] - a[0]) * t;
        if best.is_none_or(|q| x > q.0) {
            best = Some((x, i, t));
        }
    }
    let Some((x, i, t)) = best else { return r.to_vec() };
    let mut out = Vec::with_capacity(n + 1);
    if t < 0.999 {
        out.push([x, c[1]]);
    }
    out.extend((1..=n).map(|k| r[(i + k) % n]));
    if t < 0.001 {
        out.pop();
    }
    out
}

fn shares(r: &[V2]) -> Vec<f32> {
    let n = r.len();
    let far = |i: usize| { let (a, b) = (r[i], r[(i + 1) % n]); fm::sqrtf((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)) };
    let all: f32 = (0..n).map(far).sum::<f32>().max(1e-12);
    (0..n).scan(0.0, |s, i| { let v = *s; *s += far(i) / all; Some(v) }).collect()
}

fn at_share(r: &[V2], f: &[f32], x: f32) -> V2 {
    let n = r.len();
    let i = f.partition_point(|v| *v <= x).max(1) - 1;
    let end = if i + 1 < n { f[i + 1] } else { 1.0 };
    let t = ((x - f[i]) / (end - f[i]).max(1e-9)).clamp(0.0, 1.0);
    let (a, b) = (r[i], r[(i + 1) % n]);
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

pub fn matched(rings: &[Vec<V2>]) -> Vec<Vec<V2>> {
    let real: Vec<&Vec<V2>> = rings.iter().filter(|r| r.len() > 1).collect();
    let Some(first) = real.first() else { return rings.to_vec() };
    if real.iter().all(|r| r.len() == first.len()) {
        let n = first.len();
        return rings.iter().map(|r| if r.len() > 1 { ccw(r) } else { vec![[0.0; 2]; n] }).collect();
    }
    let turned: Vec<Vec<V2>> = rings.iter().map(|r| if r.len() > 1 { from_right(&ccw(r)) } else { Vec::new() }).collect();
    let at: Vec<Vec<f32>> = turned.iter().map(|r| shares(r)).collect();
    let mut all: Vec<f32> = at.iter().flatten().copied().collect();
    all.sort_by(f32::total_cmp);
    all.dedup_by(|a, b| (*a - *b).abs() < 6e-4);
    if all.last().is_some_and(|x| *x > 0.9994) {
        all.pop();
    }
    turned.iter().zip(&at).map(|(r, f)| if r.is_empty() { vec![[0.0; 2]; all.len()] } else { all.iter().map(|x| at_share(r, f, *x)).collect() }).collect()
}

fn frames(cuts: &[Cut], looped: bool, up: Option<V3>) -> Vec<(V3, V3)> {
    let n = cuts.len();
    let way = |i: usize, j: usize| norm_or(sub(cuts[j].at, cuts[i].at), [0.0; 3]);
    let tangent = |i: usize| {
        if let Some(f) = cuts[i].facing {
            return norm_or(f, Z);
        }
        let (a, b) = if looped { (way((i + n - 1) % n, i), way(i, (i + 1) % n)) } else { (if i > 0 { way(i - 1, i) } else { way(0, 1) }, if i + 1 < n { way(i, i + 1) } else { way(n - 2, n - 1) }) };
        norm_or(add(a, b), norm_or(a, Z))
    };
    let first = tangent(0);
    let stand = first[1].abs() > 0.8;
    let mut u = up.unwrap_or(if stand { Z } else { Y });
    let mut walk = |i: usize| {
        let t = tangent(i % n);
        u = madd(u, t, -dot(u, t));
        u = if len(u) < 1e-6 { perp(t) } else { norm(u) };
        (t, u)
    };
    let l: Vec<(V3, V3)> = (0..n).map(&mut walk).collect();
    let off = if looped { let (t, e) = walk(n); fm::atan2f(dot(cross(e, l[0].1), t), dot(e, l[0].1)) } else { 0.0 };
    l.into_iter().enumerate().map(|(i, (t, u))| {
        let a = off * i as f32 / n as f32;
        let u = add(mul(u, fm::cosf(a)), mul(cross(t, u), fm::sinf(a)));
        let right = cross(u, t);
        (if stand && up.is_none() { mul(right, -1.0) } else { right }, u)
    }).collect()
}

fn slip(rows: &[Vec<V3>]) -> usize {
    let (a, b, n) = (&rows[rows.len() - 1], &rows[0], rows[0].len());
    let far = |k: usize| (0..n).map(|c| dist(a[c], b[(c + k) % n])).sum::<f32>();
    let still = far(0);
    (1..n).map(|k| (far(k), k)).min_by(|x, y| x.0.total_cmp(&y.0)).filter(|x| x.0 < still * 0.6).map_or(0, |x| x.1)
}

fn bends(t: &[f32], y: &[V3]) -> Vec<V3> {
    let n = y.len();
    let mut m = vec![[0f32; 3]; n];
    if n < 3 {
        return m;
    }
    let (mut c, mut d) = (vec![0f32; n], vec![[0f32; 3]; n]);
    for i in 1..n - 1 {
        let (h0, h1) = (t[i] - t[i - 1], t[i + 1] - t[i]);
        let rhs = mul(sub(mul(sub(y[i + 1], y[i]), 1.0 / h1), mul(sub(y[i], y[i - 1]), 1.0 / h0)), 6.0);
        let w = 2.0 * (h0 + h1) - h0 * c[i - 1];
        c[i] = h1 / w;
        d[i] = mul(sub(rhs, mul(d[i - 1], h0)), 1.0 / w);
    }
    for i in (1..n - 1).rev() {
        m[i] = sub(d[i], mul(m[i + 1], c[i]));
    }
    m
}

pub fn through(t: &[f32], y: &[V3], per: usize) -> Vec<V3> {
    let m = bends(t, y);
    let mut out = Vec::with_capacity((y.len() - 1) * per + 1);
    for i in 0..y.len() - 1 {
        let h = t[i + 1] - t[i];
        for k in 0..per {
            let b = k as f32 / per as f32;
            let a = 1.0 - b;
            let bulge = add(mul(m[i], a * a * a - a), mul(m[i + 1], b * b * b - b));
            out.push(madd(add(mul(y[i], a), mul(y[i + 1], b)), bulge, h * h / 6.0));
        }
    }
    out.push(y[y.len() - 1]);
    out
}

fn thin(rows: &[Vec<V3>], slack: f32) -> Vec<usize> {
    let mut keep = vec![0, rows.len() - 1];
    let mut todo = vec![(0, rows.len() - 1)];
    while let Some((a, b)) = todo.pop() {
        let mut far = (0f32, 0usize);
        for i in a + 1..b {
            for c in 0..rows[a].len() {
                let (p, q, r) = (rows[a][c], rows[b][c], rows[i][c]);
                let d = sub(q, p);
                let t = (dot(sub(r, p), d) / dot(d, d).max(1e-18)).clamp(0.0, 1.0);
                let e = dist(madd(p, d, t), r);
                if e > far.0 {
                    far = (e, i);
                }
            }
        }
        if far.0 > slack {
            keep.push(far.1);
            todo.extend([(a, far.1), (far.1, b)]);
        } else if b - a > 1 && (0..rows[a].len()).step_by(3).any(|c| { let (s, e) = (sub(rows[a + 1][c], rows[a][c]), sub(rows[b][c], rows[b - 1][c])); dot(s, e) < 0.9945 * len(s) * len(e) }) {
            let mid = (a + b) / 2;
            keep.push(mid);
            todo.extend([(a, mid), (mid, b)]);
        }
    }
    keep.sort_unstable();
    keep
}

pub fn loft(cuts: &[Cut], h: &How) -> Result<Mesh, String> {
    let n = cuts.len();
    if n < 2 {
        return Err("needs at least two sections".into());
    }
    let rings = matched(&cuts.iter().map(|c| c.ring.clone()).collect::<Vec<_>>());
    let cols = rings[0].len();
    if cols < 3 {
        return Err("each section needs at least three points".into());
    }
    let set = frames(cuts, h.looped, h.up);
    let place = |i: usize| -> Vec<V3> {
        let (c, (right, up)) = (&cuts[i], set[i]);
        let (s, k) = (fm::sinf(rad(c.turn)), fm::cosf(rad(c.turn)));
        rings[i].iter().map(|p| {
            let (x, y) = (p[0] * c.scale[0], p[1] * c.scale[1]);
            add(c.at, add(mul(right, x * k - y * s), mul(up, x * s + y * k)))
        }).collect()
    };
    let mut rows: Vec<Vec<V3>> = (0..n).map(place).collect();
    let turn = if h.looped { slip(&rows) } else { 0 };
    if h.looped {
        rows.push((0..cols).map(|c| rows[0][(c + turn) % cols]).collect());
    }
    if h.curve && n > 2 {
        rows = smooth(&rows, h.looped, turn);
    }
    let picked = thin(&rows, h.slack);
    let rows: Vec<Vec<V3>> = picked.into_iter().map(|i| std::mem::take(&mut rows[i])).collect();
    Ok(skin(&rows, [&rings[0], &rings[n - 1]], h))
}

fn smooth(rows: &[Vec<V3>], looped: bool, turn: usize) -> Vec<Vec<V3>> {
    const PER: usize = 20;
    let (n, cols) = (rows.len(), rows[0].len());
    let lap = |i: usize| { let j = i as i64 - 3; let (k, r) = (j.div_euclid(n as i64 - 1), j.rem_euclid(n as i64 - 1) as usize); (0..cols).map(|c| rows[r][(c as i64 + turn as i64 * k).rem_euclid(cols as i64) as usize]).collect::<Vec<V3>>() };
    let ext: Vec<Vec<V3>> = if looped { (0..n + 6).map(lap).collect() } else { rows.to_vec() };
    let mut t = vec![0f32];
    for i in 1..ext.len() {
        let d = ext[i].iter().zip(&ext[i - 1]).map(|(a, b)| dist(*a, *b)).sum::<f32>() / ext[i].len() as f32;
        t.push(t[i - 1] + fm::sqrtf(d.max(1e-9)));
    }
    let columns: Vec<Vec<V3>> = crate::par::rows(rows[0].len() as u32, &|c| through(&t, &ext.iter().map(|r| r[c as usize]).collect::<Vec<_>>(), PER));
    let (from, many) = if looped { (3 * PER, (n - 1) * PER + 1) } else { (0, (n - 1) * PER + 1) };
    (from..from + many).map(|i| columns.iter().map(|c| c[i]).collect()).collect()
}

fn skin(rows: &[Vec<V3>], ends: [&Vec<V2>; 2], h: &How) -> Mesh {
    let mut m = Mesh::new();
    let cols = rows[0].len();
    let round = |r: &[V3]| (0..cols).scan(0f32, |s, i| { let v = *s; *s += dist(r[i], r[(i + 1) % cols]); Some(v) }).chain([(0..cols).map(|i| dist(r[i], r[(i + 1) % cols])).sum::<f32>()]).collect::<Vec<f32>>();
    let laps: Vec<Vec<f32>> = rows.iter().map(|r| round(r)).collect();
    let wide = laps.iter().map(|l| l[cols]).fold(1e-9, f32::max);
    let own = laps.iter().find(|l| l[cols] >= wide * 0.999).cloned().unwrap_or_default();
    let mut mb = Mb::new(&mut m, "default");
    let mut along = 0f32;
    for (j, r) in rows.iter().enumerate() {
        if j > 0 {
            along += r.iter().zip(&rows[j - 1]).map(|(a, b)| dist(*a, *b)).sum::<f32>() / cols as f32;
        }
        for c in 0..=cols {
            mb.v(r[c % cols], Y, [own[c], along]);
        }
    }
    let mids: Vec<V3> = rows.iter().map(|r| mul(r.iter().fold([0f32; 3], |s, p| add(s, *p)), 1.0 / cols as f32)).collect();
    let (wide, mut out) = (cols as u32 + 1, 0f32);
    let mut side: Vec<[u32; 3]> = Vec::with_capacity(cols * rows.len() * 2);
    for j in 0..rows.len() as u32 - 1 {
        for i in 0..cols as u32 {
            let (a, b, c, d) = (j * wide + i, j * wide + i + 1, (j + 1) * wide + i + 1, (j + 1) * wide + i);
            let p = |i: u32| mb.m.pos[i as usize];
            let split = if dist(p(a), p(c)) <= dist(p(b), p(d)) * 1.0001 { [[a, b, c], [a, c, d]] } else { [[a, b, d], [b, c, d]] };
            for t in split {
                let n = cross(sub(p(t[1]), p(t[0])), sub(p(t[2]), p(t[0])));
                if len(n) < 1e-12 {
                    continue;
                }
                let mid = mul(add(mids[j as usize], mids[j as usize + 1]), 0.5);
                out += dot(n, sub(mul(add(add(p(t[0]), p(t[1])), p(t[2])), 1.0 / 3.0), mid));
                side.push(t);
            }
        }
    }
    for t in side {
        let t = if out < 0.0 { [t[0], t[2], t[1]] } else { t };
        mb.m.push_tri(t[0], t[1], t[2], 0);
    }
    if h.caps && !h.looped {
        for (k, r) in [(0usize, &rows[0]), (1, &rows[rows.len() - 1])] {
            if (0..cols).map(|i| dist(r[i], r[0])).fold(0.0, f32::max) < 1e-6 {
                continue;
            }
            let (pts, tris) = poly::triangulate(ends[k], &[]);
            let (own, next) = if k == 0 { (0, 1) } else { (rows.len() - 1, rows.len() - 2) };
            let n = norm_or(sub(mids[own], mids[next]), Y);
            let base = mb.m.nv() as u32;
            for (i, p) in pts.iter().enumerate() {
                mb.v(r[i], n, *p);
            }
            for t in tris {
                mb.tri_o(base + t[0], base + t[1], base + t[2], n);
            }
        }
    }
    m.compact();
    normals::auto(&mut m, h.crease);
    m
}
