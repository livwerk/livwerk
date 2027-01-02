use engine_core_base::fm;
use engine_core_mesh::v::*;

pub struct Meshed {
    pub flat: Vec<V2>,
    pub tris: Vec<[u32; 3]>,
    pub sides: Vec<Vec<usize>>,
}

pub fn area(pts: &[V2]) -> f32 {
    let n = pts.len();
    (0..n).map(|i| { let (a, b) = (pts[i], pts[(i + 1) % n]); a[0] * b[1] - b[0] * a[1] }).sum::<f32>() * 0.5
}

pub fn edge_poly(pts: &[V2], cuts: &[usize], k: usize) -> Vec<V2> {
    let (a, b) = (cuts[k], cuts[(k + 1) % cuts.len()]);
    let end = if b > a { b } else { b + pts.len() };
    (a..=end).map(|i| pts[i % pts.len()]).collect()
}

fn dist(a: V2, b: V2) -> f32 {
    fm::sqrtf((a[0] - b[0]) * (a[0] - b[0]) + (a[1] - b[1]) * (a[1] - b[1]))
}

pub fn poly_len(poly: &[V2]) -> f32 {
    poly.windows(2).map(|w| dist(w[0], w[1])).sum()
}

pub fn resample(poly: &[V2], n: usize) -> Vec<V2> {
    let total = poly_len(poly);
    let mut out = vec![poly[0]];
    let (mut seg, mut acc) = (0usize, 0f32);
    for k in 1..n - 1 {
        let want = total * k as f32 / (n - 1) as f32;
        while seg + 1 < poly.len() - 1 && acc + dist(poly[seg], poly[seg + 1]) < want {
            acc += dist(poly[seg], poly[seg + 1]);
            seg += 1;
        }
        let l = dist(poly[seg], poly[seg + 1]).max(1e-12);
        let t = ((want - acc) / l).clamp(0.0, 1.0);
        out.push([poly[seg][0] + (poly[seg + 1][0] - poly[seg][0]) * t, poly[seg][1] + (poly[seg + 1][1] - poly[seg][1]) * t]);
    }
    out.push(poly[poly.len() - 1]);
    out
}

pub fn inside(ring: &[V2], p: V2) -> bool {
    let mut c = false;
    let n = ring.len();
    for i in 0..n {
        let (a, b) = (ring[i], ring[(i + 1) % n]);
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) {
            c = !c;
        }
    }
    c
}

pub fn seg_dist(p: V2, a: V2, b: V2) -> f32 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    dist(p, [a[0] + dx * t, a[1] + dy * t])
}

type P = [f64; 2];

fn orient(a: P, b: P, c: P) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

fn circum(a: P, b: P, c: P) -> (P, f64) {
    let d = 2.0 * orient(a, b, c);
    if d.abs() < 1e-300 {
        return ([0.0, 0.0], f64::INFINITY);
    }
    let (a2, b2, c2) = (a[0] * a[0] + a[1] * a[1], b[0] * b[0] + b[1] * b[1], c[0] * c[0] + c[1] * c[1]);
    let x = (a2 * (b[1] - c[1]) + b2 * (c[1] - a[1]) + c2 * (a[1] - b[1])) / d;
    let y = (a2 * (c[0] - b[0]) + b2 * (a[0] - c[0]) + c2 * (b[0] - a[0])) / d;
    ([x, y], (a[0] - x) * (a[0] - x) + (a[1] - y) * (a[1] - y))
}

pub fn delaunay(p: &[P]) -> Vec<[usize; 3]> {
    let n = p.len();
    let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for q in p {
        for k in 0..2 {
            lo[k] = lo[k].min(q[k]);
            hi[k] = hi[k].max(q[k]);
        }
    }
    let d = (hi[0] - lo[0]).max(hi[1] - lo[1]).max(1e-6) * 20.0;
    let m = [(lo[0] + hi[0]) * 0.5, (lo[1] + hi[1]) * 0.5];
    let mut pts = p.to_vec();
    pts.extend([[m[0] - d, m[1] - d], [m[0] + d, m[1] - d], [m[0], m[1] + d]]);
    let make = |pts: &[P], t: [usize; 3]| { let (c, r2) = circum(pts[t[0]], pts[t[1]], pts[t[2]]); (t, c, r2) };
    let mut tris = vec![make(&pts, [n, n + 1, n + 2])];
    for i in 0..n {
        let q = pts[i];
        let mut edges: Vec<(usize, usize)> = Vec::new();
        tris.retain(|(t, c, r2)| {
            let dd = (q[0] - c[0]) * (q[0] - c[0]) + (q[1] - c[1]) * (q[1] - c[1]);
            if dd < *r2 * (1.0 - 1e-12) {
                edges.extend([(t[0], t[1]), (t[1], t[2]), (t[2], t[0])]);
                false
            } else {
                true
            }
        });
        let mut keys: Vec<(usize, usize)> = edges.iter().map(|&(a, b)| (a.min(b), a.max(b))).collect();
        keys.sort_unstable();
        for &(a, b) in &edges {
            let k = (a.min(b), a.max(b));
            let cnt = keys.partition_point(|x| *x <= k) - keys.partition_point(|x| *x < k);
            if cnt == 1 {
                let t = if orient(pts[a], pts[b], q) > 0.0 { [a, b, i] } else { [b, a, i] };
                tris.push(make(&pts, t));
            }
        }
    }
    tris.into_iter().map(|(t, _, _)| t).filter(|t| t.iter().all(|v| *v < n)).collect()
}

pub fn mesh(pts: &[V2], cuts: &[usize], counts: &[usize], h: f32) -> Result<Meshed, String> {
    let ne = cuts.len();
    let (mut ring, mut sides) = (Vec::new(), Vec::new());
    for k in 0..ne {
        let poly = resample(&edge_poly(pts, cuts, k), counts[k].max(2));
        let start = ring.len();
        ring.extend_from_slice(&poly[..poly.len() - 1]);
        sides.push((start..start + poly.len()).collect::<Vec<usize>>());
    }
    let nb = ring.len();
    for s in sides.iter_mut() {
        for v in s.iter_mut() {
            *v %= nb;
        }
    }
    let (mut lo, mut hi) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]);
    for q in &ring {
        for k in 0..2 {
            lo[k] = lo[k].min(q[k]);
            hi[k] = hi[k].max(q[k]);
        }
    }
    let mut flat = ring.clone();
    let dy = h * 0.866_025_4;
    let rows = ((hi[1] - lo[1]) / dy).floor() as usize + 1;
    for j in 0..rows {
        let y = lo[1] + dy * (j as f32 + 0.5);
        let x0 = lo[0] + if j % 2 == 0 { h * 0.5 } else { h };
        let cols = ((hi[0] - x0) / h).floor() as usize + 1;
        for i in 0..cols {
            let q = [x0 + h * i as f32, y];
            if inside(&ring, q) && (0..nb).all(|b| seg_dist(q, ring[b], ring[(b + 1) % nb]) > 0.6 * h) {
                flat.push(q);
            }
        }
    }
    let p: Vec<P> = flat.iter().map(|q| [q[0] as f64, q[1] as f64]).collect();
    let mut tris = Vec::new();
    let mut have: Vec<(usize, usize)> = Vec::new();
    for t in delaunay(&p) {
        let c = [(flat[t[0]][0] + flat[t[1]][0] + flat[t[2]][0]) / 3.0, (flat[t[0]][1] + flat[t[1]][1] + flat[t[2]][1]) / 3.0];
        if !inside(&ring, c) {
            continue;
        }
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            have.push((a.min(b), a.max(b)));
        }
        tris.push([t[0] as u32, t[2] as u32, t[1] as u32]);
    }
    have.sort_unstable();
    for b in 0..nb {
        let (x, y) = (b, (b + 1) % nb);
        if have.binary_search(&(x.min(y), x.max(y))).is_err() {
            return Err(format!("The edge from {:?} to {:?} was left open (a sharp corner or a deep notch): use a smaller edge, or add outline points there", ring[x], ring[y]));
        }
    }
    Ok(Meshed { flat, tris, sides })
}
