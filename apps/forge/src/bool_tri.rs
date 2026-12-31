type V = [f64; 2];

fn cr(o: V, a: V, b: V) -> f64 {
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}

fn area2(p: &[V], ring: &[u32]) -> f64 {
    let n = ring.len();
    (0..n).map(|i| {
        let (a, b) = (p[ring[i] as usize], p[ring[(i + 1) % n] as usize]);
        a[0] * b[1] - b[0] * a[1]
    }).sum()
}

fn inside(q: V, a: V, b: V, c: V) -> bool {
    cr(a, b, q) >= 0.0 && cr(b, c, q) >= 0.0 && cr(c, a, q) >= 0.0
}

fn blocks(m: V, q: V, a: V, b: V) -> bool {
    if a == m || a == q || b == m || b == q {
        return false;
    }
    let (d1, d2, d3, d4) = (cr(a, b, m), cr(a, b, q), cr(m, q, a), cr(m, q, b));
    if ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0)) && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0)) {
        return true;
    }
    let on = |o: V, x: V, y: V| (x[0] - o[0]) * (y[0] - o[0]) + (x[1] - o[1]) * (y[1] - o[1]) < 0.0;
    (d3 == 0.0 && on(a, m, q)) || (d4 == 0.0 && on(b, m, q)) || (d1 == 0.0 && on(m, a, b)) || (d2 == 0.0 && on(q, a, b))
}

fn opens(p: &[V], ring: &[u32], i: usize, q: V) -> bool {
    let n = ring.len();
    let (a, b, c) = (p[ring[(i + n - 1) % n] as usize], p[ring[i] as usize], p[ring[(i + 1) % n] as usize]);
    if a == c || a == b || b == c {
        return true;
    }
    let (turn, s, t) = (cr(a, b, c), cr(a, b, q), cr(b, c, q));
    if turn > 0.0 { s > 0.0 && t > 0.0 } else if turn < 0.0 { s > 0.0 || t > 0.0 } else { s > 0.0 }
}

pub fn reach(p: &[V], ring: &[u32], hole: &[u32], rest: &[Vec<u32>]) -> (usize, usize) {
    let hm = (0..hole.len()).max_by(|a, b| p[hole[*a] as usize][0].total_cmp(&p[hole[*b] as usize][0]).then(b.cmp(a))).unwrap_or(0);
    let m = p[hole[hm] as usize];
    let loops: Vec<&[u32]> = std::iter::once(ring).chain(std::iter::once(hole)).chain(rest.iter().map(|h| h.as_slice())).collect();
    let mut cands: Vec<(f64, usize)> = (0..ring.len()).map(|i| {
        let q = p[ring[i] as usize];
        ((q[0] - m[0]) * (q[0] - m[0]) + (q[1] - m[1]) * (q[1] - m[1]), i)
    }).collect();
    cands.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let seen = cands.iter().find(|(_, i)| {
        let q = p[ring[*i] as usize];
        q != m && opens(p, ring, *i, m) && opens(p, hole, hm, q) && !loops.iter().any(|l| (0..l.len()).any(|k| blocks(m, q, p[l[k] as usize], p[l[(k + 1) % l.len()] as usize])))
    });
    (hm, seen.map_or_else(|| { let i = beam(p, ring, m); (0..ring.len()).find(|j| p[ring[*j] as usize] == p[ring[i] as usize] && opens(p, ring, *j, m)).unwrap_or(i) }, |x| x.1))
}

fn bridge(p: &[V], ring: &mut Vec<u32>, hole: &[u32], rest: &[Vec<u32>]) {
    let (hm, best) = reach(p, ring, hole, rest);
    let mut out = Vec::with_capacity(ring.len() + hole.len() + 2);
    out.extend_from_slice(&ring[..=best]);
    for k in 0..=hole.len() {
        out.push(hole[(hm + k) % hole.len()]);
    }
    out.extend_from_slice(&ring[best..]);
    *ring = out;
}

fn beam(p: &[V], ring: &[u32], m: V) -> usize {
    let (mut best_x, mut best) = (f64::INFINITY, usize::MAX);
    let n = ring.len();
    for i in 0..n {
        let (a, b) = (p[ring[i] as usize], p[ring[(i + 1) % n] as usize]);
        if (a[1] > m[1]) == (b[1] > m[1]) {
            continue;
        }
        let x = a[0] + (m[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
        if x >= m[0] && x < best_x {
            best_x = x;
            best = if a[0] > b[0] { i } else { (i + 1) % n };
        }
    }
    if best == usize::MAX {
        best = (0..n).max_by(|a, b| p[ring[*a] as usize][0].total_cmp(&p[ring[*b] as usize][0]).then(b.cmp(a))).unwrap_or(0);
    } else {
        let (q, hit) = (p[ring[best] as usize], [best_x, m[1]]);
        let (ta, tb, tc) = if q[1] < m[1] { (m, q, hit) } else { (m, hit, q) };
        let mut score = f64::INFINITY;
        for i in 0..n {
            let r = p[ring[i] as usize];
            if r != q && r[0] > m[0] && inside(r, ta, tb, tc) {
                let s = (r[1] - m[1]).abs() / (r[0] - m[0]);
                if s < score {
                    score = s;
                    best = i;
                }
            }
        }
    }
    best
}

pub fn triangulate(p: &[V], outer: &[u32], holes: &[Vec<u32>]) -> Vec<[u32; 3]> {
    let mut ring = outer.to_vec();
    if area2(p, &ring) < 0.0 {
        ring.reverse();
    }
    let mut hs: Vec<(f64, Vec<u32>)> = Vec::new();
    for h in holes {
        if h.len() < 3 {
            continue;
        }
        let mut r = h.clone();
        if area2(p, &r) > 0.0 {
            r.reverse();
        }
        hs.push((r.iter().map(|i| p[*i as usize][0]).fold(f64::NEG_INFINITY, f64::max), r));
    }
    hs.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1[0].cmp(&b.1[0])));
    for k in 0..hs.len() {
        let rest: Vec<Vec<u32>> = hs[k + 1..].iter().map(|x| x.1.clone()).collect();
        bridge(p, &mut ring, &hs[k].1, &rest);
    }
    let mut tris = Vec::new();
    while ring.len() > 3 {
        let n = ring.len();
        let (mut ear, mut widest) = (usize::MAX, (f64::NEG_INFINITY, 0usize));
        for i in 0..n {
            let (ia, ib, ic) = (ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]);
            let (a, b, c) = (p[ia as usize], p[ib as usize], p[ic as usize]);
            let turn = cr(a, b, c);
            if turn > widest.0 {
                widest = (turn, i);
            }
            if turn <= 0.0 {
                continue;
            }
            let blocked = ring.iter().any(|&q| {
                let r = p[q as usize];
                q != ia && q != ib && q != ic && r != a && r != b && r != c && inside(r, a, b, c)
            });
            if !blocked {
                ear = i;
                break;
            }
        }
        let i = if ear == usize::MAX { widest.1 } else { ear };
        let (ia, ib, ic) = (ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]);
        if cr(p[ia as usize], p[ib as usize], p[ic as usize]) > 0.0 {
            tris.push([ia, ib, ic]);
        }
        ring.remove(i);
    }
    if ring.len() == 3 && cr(p[ring[0] as usize], p[ring[1] as usize], p[ring[2] as usize]) > 0.0 {
        tris.push([ring[0], ring[1], ring[2]]);
    }
    tris
}
