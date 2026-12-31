use engine_core_base::fm;
use engine_core_mesh::v::*;
use std::collections::BTreeMap;

fn edge_faces(tris: &[[u32; 3]]) -> BTreeMap<(u32, u32), Vec<u32>> {
    let mut m: BTreeMap<(u32, u32), Vec<u32>> = BTreeMap::new();
    for (t, tri) in tris.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (tri[k], tri[(k + 1) % 3]);
            if a != b {
                m.entry((a.min(b), a.max(b))).or_default().push(t as u32);
            }
        }
    }
    m
}

fn area2(pos: &[V3], t: &[u32; 3]) -> f32 {
    len(cross(sub(pos[t[1] as usize], pos[t[0] as usize]), sub(pos[t[2] as usize], pos[t[0] as usize])))
}

pub fn weld_exact(pos: &mut Vec<V3>, tris: &mut Vec<[u32; 3]>) {
    let w = engine_core_mesh::topo::weld(pos, 0.0);
    *pos = w.rep.iter().map(|r| pos[*r as usize]).collect();
    *tris = tris.iter().map(|t| t.map(|v| w.class[v as usize])).filter(|t| t[0] != t[1] && t[1] != t[2] && t[0] != t[2]).collect();
}

pub fn close(tris: &mut Vec<[u32; 3]>, max_len: usize) -> usize {
    let ef = edge_faces(tris);
    let mut next: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for (e, fs) in &ef {
        if fs.len() == 1 {
            let t = tris[fs[0] as usize];
            let k = (0..3).find(|k| (t[*k].min(t[(k + 1) % 3]), t[*k].max(t[(k + 1) % 3])) == *e).unwrap_or(0);
            next.entry(t[k]).or_default().push(t[(k + 1) % 3]);
        }
    }
    let mut used: std::collections::BTreeSet<(u32, u32)> = std::collections::BTreeSet::new();
    let starts: Vec<(u32, u32)> = next.iter().flat_map(|(a, l)| l.iter().map(move |b| (*a, *b))).collect();
    let mut filled = 0;
    for (a0, b0) in starts {
        if used.contains(&(a0, b0)) {
            continue;
        }
        let (mut ring, mut cur, mut nx) = (vec![a0], a0, b0);
        let ok = loop {
            used.insert((cur, nx));
            if nx == a0 {
                break true;
            }
            if ring.len() >= max_len || ring.contains(&nx) {
                break false;
            }
            ring.push(nx);
            cur = nx;
            match next.get(&cur).and_then(|l| l.iter().copied().find(|b| !used.contains(&(cur, *b)))) {
                Some(b) => nx = b,
                None => break false,
            }
        };
        if ok && ring.len() >= 3 {
            for k in 1..ring.len() - 1 {
                tris.push([ring[0], ring[k + 1], ring[k]]);
            }
            filled += 1;
        }
    }
    filled
}

fn weld_near(pos: &[V3], tris: &mut Vec<[u32; 3]>) {
    let w = engine_core_mesh::topo::weld(pos, WELD);
    for t in tris.iter_mut() {
        *t = t.map(|v| w.rep[w.class[v as usize] as usize]);
    }
    tris.retain(|t| t[0] != t[1] && t[1] != t[2] && t[0] != t[2]);
}

pub const WELD: f32 = 1e-5;

pub fn repair(pos: &mut Vec<V3>, tris: &mut Vec<[u32; 3]>) -> (usize, usize, usize) {
    let (mut f, mut s) = (0, 0);
    for round in 0..6 {
        let (a, b) = repair_once(pos, tris, round % 2 == 1);
        (f, s) = (f + a, s + b);
        if b == 0 {
            break;
        }
    }
    weld_near(pos, tris);
    (f, s, edge_faces(tris).values().filter(|x| x.len() > 2).count())
}

fn repair_once(pos: &mut Vec<V3>, tris: &mut Vec<[u32; 3]>, other: bool) -> (usize, usize) {
    weld_near(pos, tris);
    let mut flipped = 0;
    let ef = edge_faces(tris);
    for t in 0..tris.len() {
        let tri = tris[t];
        let p = tri.map(|v| pos[v as usize]);
        let l: [f32; 3] = [0, 1, 2].map(|k| dist(p[k], p[(k + 1) % 3]));
        let longest = l[0].max(l[1]).max(l[2]);
        if longest <= 0.0 || area2(pos, &tri) > 1e-6 * longest * longest {
            continue;
        }
        let k = (0..3).max_by(|i, j| l[*i].total_cmp(&l[*j]).then(j.cmp(i))).unwrap();
        let (a, c, b) = (tri[k], tri[(k + 1) % 3], tri[(k + 2) % 3]);
        let Some(fs) = ef.get(&(a.min(c), a.max(c))).filter(|f| f.len() == 2) else { continue };
        let t2 = if fs[0] as usize == t { fs[1] } else { fs[0] } as usize;
        let Some(d) = tris[t2].iter().copied().find(|v| *v != a && *v != c) else { continue };
        if ef.contains_key(&(b.min(d), b.max(d))) || tris[t2] == tri {
            continue;
        }
        let (n1, n2) = ([a, d, b], [d, c, b]);
        if area2(pos, &n1) <= 1e-6 * longest * longest || area2(pos, &n2) <= 1e-6 * longest * longest {
            continue;
        }
        (tris[t], tris[t2]) = (n1, n2);
        flipped += 1;
    }
    let ef = edge_faces(tris);
    let mut pairs: BTreeMap<(u32, u32), Vec<(u32, u32)>> = BTreeMap::new();
    for (&(a, b), fs) in ef.iter().filter(|(_, f)| f.len() > 2) {
        let d = norm(sub(pos[b as usize], pos[a as usize]));
        let third = |f: u32| tris[f as usize].iter().copied().find(|v| *v != a && *v != b).unwrap_or(a);
        let side = |f: u32| {
            let w = sub(pos[third(f) as usize], pos[a as usize]);
            sub(w, mul(d, dot(w, d)))
        };
        let x = norm_or(side(fs[0]), perp(d));
        let y = cross(d, x);
        let mut ring: Vec<(f32, u32, bool, bool)> = fs.iter().map(|&f| {
            let w = side(f);
            let tri = tris[f as usize];
            let fwd = (0..3).any(|k| tri[k] == a && tri[(k + 1) % 3] == b);
            let p = tri.map(|v| pos[v as usize]);
            let nf = cross(sub(p[1], p[0]), sub(p[2], p[0]));
            (fm::atan2f(dot(w, y), dot(w, x)), f, fwd, dot(nf, cross(d, w)) < 0.0)
        }).collect();
        ring.sort_by(|p, q| p.0.total_cmp(&q.0).then(p.1.cmp(&q.1)));
        let n = ring.len();
        let pick = |off: usize| -> Vec<(u32, u32)> {
            let mut out = Vec::new();
            let mut i = 0;
            while i + 1 < n {
                let (f, g) = (ring[(i + off) % n], ring[(i + 1 + off) % n]);
                if f.2 != g.2 {
                    out.push((f.1.min(g.1), f.1.max(g.1)));
                    i += 2;
                } else {
                    i += 1;
                }
            }
            out
        };
        let off = (0..n).find(|i| ring[*i].3).unwrap_or(0) + other as usize;
        let (p0, p1) = (pick(off), pick(off + 1));
        pairs.insert((a, b), if p1.len() > p0.len() { p1 } else { p0 });
    }
    if pairs.is_empty() {
        return (flipped, 0);
    }
    let linked = |e: (u32, u32), f: u32, g: u32| match pairs.get(&e) {
        Some(ps) => ps.contains(&(f.min(g), f.max(g))),
        None => ef.get(&e).is_some_and(|fs| fs.len() == 2),
    };
    let mut verts: Vec<u32> = pairs.keys().flat_map(|(a, b)| [*a, *b]).collect();
    verts.sort_unstable();
    verts.dedup();
    let mut vfaces: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for (t, tri) in tris.iter().enumerate() {
        for v in tri {
            if verts.binary_search(v).is_ok() {
                vfaces.entry(*v).or_default().push(t as u32);
            }
        }
    }
    for (v, fs) in vfaces {
        let mut comp = vec![u32::MAX; fs.len()];
        let mut nc = 0;
        for s in 0..fs.len() {
            if comp[s] != u32::MAX {
                continue;
            }
            comp[s] = nc;
            let mut stack = vec![s];
            while let Some(i) = stack.pop() {
                let fi = tris[fs[i] as usize];
                for j in 0..fs.len() {
                    if comp[j] != u32::MAX {
                        continue;
                    }
                    let fj = tris[fs[j] as usize];
                    let shared = fi.iter().copied().find(|w| *w != v && fj.contains(w));
                    if let Some(w) = shared.filter(|w| linked((v.min(*w), v.max(*w)), fs[i], fs[j])) {
                        let _ = w;
                        comp[j] = nc;
                        stack.push(j);
                    }
                }
            }
            nc += 1;
        }
        let mean = fs.iter().map(|f| tris[*f as usize].iter().map(|w| dist(pos[*w as usize], pos[v as usize])).sum::<f32>() / 2.0).sum::<f32>() / fs.len() as f32;
        for c in 1..nc {
            let mine: Vec<usize> = (0..fs.len()).filter(|i| comp[*i] == c).collect();
            let centre = mul(mine.iter().fold([0.0; 3], |s, i| tris[fs[*i] as usize].iter().fold(s, |s, w| add(s, pos[*w as usize]))), 1.0 / (3 * mine.len()) as f32);
            let id = pos.len() as u32;
            pos.push(madd(pos[v as usize], norm_or(sub(centre, pos[v as usize]), [0.0; 3]), (mean * 0.01).clamp(WELD * 4.0, 1e-3)));
            for i in mine {
                for x in &mut tris[fs[i] as usize] {
                    if *x == v {
                        *x = id;
                    }
                }
            }
        }
    }
    (flipped, pairs.len())
}
