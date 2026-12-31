use crate::v::V2;
use engine_core_base::fm;

pub fn area2(p: &[V2]) -> f32 {
    let n = p.len();
    (0..n).map(|i| p[i][0] * p[(i + 1) % n][1] - p[(i + 1) % n][0] * p[i][1]).sum()
}

fn cross2(o: V2, a: V2, b: V2) -> f32 {
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}

fn inside(p: V2, a: V2, b: V2, c: V2) -> bool {
    cross2(a, b, p) >= 0.0 && cross2(b, c, p) >= 0.0 && cross2(c, a, p) >= 0.0
}

fn bridge(pts: &[V2], ring: &mut Vec<u32>, hole: &[u32]) {
    let hm = (0..hole.len()).max_by(|a, b| pts[hole[*a] as usize][0].total_cmp(&pts[hole[*b] as usize][0]).then(b.cmp(a))).unwrap_or(0);
    let m = pts[hole[hm] as usize];
    let (mut best_x, mut best) = (f32::INFINITY, usize::MAX);
    let n = ring.len();
    for i in 0..n {
        let (a, b) = (pts[ring[i] as usize], pts[ring[(i + 1) % n] as usize]);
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
        best = (0..n).max_by(|a, b| pts[ring[*a] as usize][0].total_cmp(&pts[ring[*b] as usize][0]).then(b.cmp(a))).unwrap_or(0);
    } else {
        let (p, hit) = (pts[ring[best] as usize], [best_x, m[1]]);
        let (ta, tb, tc) = if p[1] < m[1] { (m, p, hit) } else { (m, hit, p) };
        let mut score = f32::INFINITY;
        for i in 0..n {
            let q = pts[ring[i] as usize];
            if q != p && q[0] > m[0] && inside(q, ta, tb, tc) {
                let s = (q[1] - m[1]).abs() / (q[0] - m[0]);
                if s < score {
                    score = s;
                    best = i;
                }
            }
        }
    }
    let p = pts[ring[best] as usize];
    let faces = |i: usize| {
        let (a, b) = (pts[ring[(i + n - 1) % n] as usize], pts[ring[(i + 1) % n] as usize]);
        let (l, r) = (cross2(a, p, m) > 0.0, cross2(p, b, m) > 0.0);
        if cross2(a, p, b) >= 0.0 { l && r } else { l || r }
    };
    if !faces(best) && let Some(i) = (0..n).find(|i| pts[ring[*i] as usize] == p && faces(*i)) {
        best = i;
    }
    let mut out = Vec::with_capacity(n + hole.len() + 2);
    out.extend_from_slice(&ring[..=best]);
    for k in 0..=hole.len() {
        out.push(hole[(hm + k) % hole.len()]);
    }
    out.extend_from_slice(&ring[best..]);
    *ring = out;
}

pub fn triangulate(outer: &[V2], holes: &[Vec<V2>]) -> (Vec<V2>, Vec<[u32; 3]>) {
    let want = area2(outer).abs() - holes.iter().filter(|h| h.len() > 2).map(|h| area2(h).abs()).sum::<f32>();
    let off = |p: &[V2], t: &[[u32; 3]]| (t.iter().map(|t| cross2(p[t[0] as usize], p[t[1] as usize], p[t[2] as usize]).abs()).sum::<f32>() - want).abs();
    let first = cut(outer, holes);
    let bad = off(&first.0, &first.1);
    if holes.len() < 2 || bad <= want * 1e-4 {
        return first;
    }
    let mut best = (bad, first.1);
    for turn in [0.37f32, 1.13, 2.29] {
        let (s, c) = (fm::sinf(turn), fm::cosf(turn));
        let spin = |l: &[V2]| l.iter().map(|p| [p[0] * c - p[1] * s, p[0] * s + p[1] * c]).collect::<Vec<V2>>();
        let (p, t) = cut(&spin(outer), &holes.iter().map(|h| spin(h)).collect::<Vec<_>>());
        let bad = off(&p, &t);
        if bad < best.0 {
            best = (bad, t);
        }
    }
    (first.0, best.1)
}

fn cut(outer: &[V2], holes: &[Vec<V2>]) -> (Vec<V2>, Vec<[u32; 3]>) {
    let mut pts: Vec<V2> = outer.to_vec();
    let mut ring: Vec<u32> = (0..outer.len() as u32).collect();
    if area2(outer) < 0.0 {
        ring.reverse();
    }
    let mut hs: Vec<(f32, Vec<u32>)> = Vec::new();
    for h in holes {
        if h.len() < 3 {
            continue;
        }
        let base = pts.len() as u32;
        pts.extend_from_slice(h);
        let mut r: Vec<u32> = (base..base + h.len() as u32).collect();
        if area2(h) > 0.0 {
            r.reverse();
        }
        hs.push((h.iter().map(|p| p[0]).fold(f32::NEG_INFINITY, f32::max), r));
    }
    hs.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1[0].cmp(&b.1[0])));
    for (_, h) in &hs {
        bridge(&pts, &mut ring, h);
    }
    let mut tris = Vec::new();
    while ring.len() > 3 {
        let n = ring.len();
        let (mut ear, mut widest) = (usize::MAX, (f32::NEG_INFINITY, 0usize));
        for i in 0..n {
            let (ia, ib, ic) = (ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]);
            let (a, b, c) = (pts[ia as usize], pts[ib as usize], pts[ic as usize]);
            let turn = cross2(a, b, c);
            if turn > widest.0 {
                widest = (turn, i);
            }
            if turn <= 0.0 {
                continue;
            }
            let blocked = ring.iter().any(|&q| {
                let p = pts[q as usize];
                q != ia && q != ib && q != ic && p != a && p != b && p != c && inside(p, a, b, c)
            });
            if !blocked {
                ear = i;
                break;
            }
        }
        let i = if ear == usize::MAX { widest.1 } else { ear };
        let (ia, ib, ic) = (ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]);
        if cross2(pts[ia as usize], pts[ib as usize], pts[ic as usize]) != 0.0 {
            tris.push([ia, ib, ic]);
        }
        ring.remove(i);
    }
    if ring.len() == 3 && cross2(pts[ring[0] as usize], pts[ring[1] as usize], pts[ring[2] as usize]) != 0.0 {
        tris.push([ring[0], ring[1], ring[2]]);
    }
    (pts, tris)
}
