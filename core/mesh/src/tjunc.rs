use crate::mesh::Mesh;
use crate::topo;
use crate::v::*;
use std::collections::HashMap;

pub fn seal(m: &mut Mesh, tol: f32) -> usize {
    let mut dropped = 0;
    for _ in 0..4 {
        let w = topo::weld(&m.pos, tol);
        for i in 0..m.nv() {
            m.pos[i] = m.pos[w.rep[w.class[i] as usize] as usize];
        }
        let keep: Vec<bool> = (0..m.nt()).map(|t| {
            let [a, b, c] = m.tri(t);
            let (ca, cb, cc) = (w.class[a], w.class[b], w.class[c]);
            if ca == cb || cb == cc || ca == cc {
                return false;
            }
            let p = m.tri_pos(t);
            let longest = dist(p[0], p[1]).max(dist(p[1], p[2])).max(dist(p[2], p[0]));
            len(cross(sub(p[1], p[0]), sub(p[2], p[0]))) > tol * longest
        }).collect();
        let gone = keep.iter().filter(|k| !**k).count();
        if gone > 0 {
            m.keep_tris(&keep);
        }
        dropped += gone;
        if fix(m, tol, 8) == 0 && gone == 0 {
            break;
        }
    }
    dropped
}

pub fn fill_new(m: &mut Mesh, new_from: usize, max_len: usize) -> usize {
    let w = topo::weld(&m.pos, 0.0);
    let hs = topo::halves(&m.idx, &w.class);
    let mut out: std::collections::BTreeMap<u32, Vec<(u32, u32, u32)>> = std::collections::BTreeMap::new();
    let mut i = 0;
    while i < hs.len() {
        let mut j = i + 1;
        while j < hs.len() && hs[j].lo == hs[i].lo && hs[j].hi == hs[i].hi {
            j += 1;
        }
        if j - i == 1 {
            let (t, k) = (hs[i].tri as usize, hs[i].corner as usize);
            let (u, v) = (m.idx[t * 3 + k], m.idx[t * 3 + (k + 1) % 3]);
            out.entry(w.class[u as usize]).or_default().push((w.class[v as usize], u, t as u32));
        }
        i = j;
    }
    let mut used: std::collections::BTreeSet<(u32, u32)> = std::collections::BTreeSet::new();
    let starts: Vec<(u32, u32)> = out.iter().flat_map(|(c, l)| l.iter().map(move |e| (*c, e.0))).collect();
    let mut filled = 0;
    for (c0, c1) in starts {
        if used.contains(&(c0, c1)) {
            continue;
        }
        let (mut ring, mut cls, mut cur, mut mat) = (Vec::new(), vec![c0], c0, 0u16);
        let closed = loop {
            let Some(&(nx, u, t)) = out.get(&cur).and_then(|l| l.iter().find(|e| !used.contains(&(cur, e.0)))) else { break false };
            if ring.is_empty() {
                mat = m.tri_mat[t as usize];
            }
            used.insert((cur, nx));
            ring.push(u);
            if nx == c0 {
                break true;
            }
            if ring.len() >= max_len || cls.contains(&nx) {
                break false;
            }
            cls.push(nx);
            cur = nx;
        };
        if !closed || ring.len() < 3 || !ring.iter().any(|v| *v as usize >= new_from) {
            continue;
        }
        for k in 1..ring.len() - 1 {
            m.push_tri(ring[0], ring[k + 1], ring[k], mat);
        }
        filled += 1;
    }
    filled
}

pub fn fix(m: &mut Mesh, tol: f32, rounds: u32) -> usize {
    let mut total = 0;
    for _ in 0..rounds {
        let w = topo::weld(&m.pos, tol);
        let hs = topo::halves(&m.idx, &w.class);
        let mut open = Vec::new();
        let mut i = 0;
        while i < hs.len() {
            let mut j = i + 1;
            while j < hs.len() && hs[j].lo == hs[i].lo && hs[j].hi == hs[i].hi {
                j += 1;
            }
            if j - i == 1 {
                open.push(hs[i]);
            }
            i = j;
        }
        if open.is_empty() {
            break;
        }
        let cpos: Vec<V3> = w.rep.iter().map(|r| m.pos[*r as usize]).collect();
        let mean = open.iter().map(|h| dist(cpos[h.lo as usize], cpos[h.hi as usize])).sum::<f32>() / open.len() as f32;
        let cell = mean.max(tol * 4.0).max(1e-6);
        let key = |p: V3| p.map(|x| (x / cell).floor() as i32);
        let mut grid: HashMap<[i32; 3], Vec<u32>> = HashMap::new();
        for (c, p) in cpos.iter().enumerate() {
            grid.entry(key(*p)).or_default().push(c as u32);
        }
        let mut done = vec![false; m.nt()];
        let mut cut = 0;
        for h in &open {
            let (t, k) = (h.tri as usize, h.corner as usize);
            if done[t] {
                continue;
            }
            let (va, vb, vc) = (m.idx[t * 3 + k], m.idx[t * 3 + (k + 1) % 3], m.idx[t * 3 + (k + 2) % 3]);
            let (a, b) = (m.pos[va as usize], m.pos[vb as usize]);
            let (ca, cb) = (w.class[va as usize], w.class[vb as usize]);
            let d = sub(b, a);
            let l2 = dot(d, d);
            if l2 <= tol * tol {
                continue;
            }
            let (lo, hi) = (key(sub(vmin(a, b), [tol; 3])), key(add(vmax(a, b), [tol; 3])));
            let mut on: Vec<(f32, u32)> = Vec::new();
            for x in lo[0]..=hi[0] {
                for y in lo[1]..=hi[1] {
                    for z in lo[2]..=hi[2] {
                        for &c in grid.get(&[x, y, z]).map_or(&[][..], |v| v.as_slice()) {
                            if c == ca || c == cb {
                                continue;
                            }
                            let p = cpos[c as usize];
                            let s = dot(sub(p, a), d) / l2;
                            let off = sub(sub(p, a), mul(d, s));
                            if s * s * l2 > tol * tol && (1.0 - s) * (1.0 - s) * l2 > tol * tol && s > 0.0 && s < 1.0 && dot(off, off) <= tol * tol {
                                on.push((s, c));
                            }
                        }
                    }
                }
            }
            if on.is_empty() {
                continue;
            }
            on.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)));
            on.dedup_by_key(|x| x.1);
            let mut chain = vec![va];
            for &(s, c) in &on {
                let id = m.push_mix(&[(va, 1.0 - s), (vb, s)]);
                m.pos[id as usize] = cpos[c as usize];
                chain.push(id);
            }
            chain.push(vb);
            let mat = m.tri_mat[t];
            m.idx[t * 3..t * 3 + 3].copy_from_slice(&[chain[0], chain[1], vc]);
            for q in 1..chain.len() - 1 {
                m.push_tri(chain[q], chain[q + 1], vc, mat);
            }
            done[t] = true;
            cut += 1;
        }
        total += cut;
        if cut == 0 {
            break;
        }
    }
    total
}
