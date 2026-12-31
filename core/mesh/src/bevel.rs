use crate::mesh::{Mb, Mesh};
use crate::normals;
use crate::topo;
use crate::v::*;
use engine_core_base::fm;

struct Uf(Vec<u32>);
impl Uf {
    fn find(&mut self, mut a: u32) -> u32 {
        while self.0[a as usize] != a {
            self.0[a as usize] = self.0[self.0[a as usize] as usize];
            a = self.0[a as usize];
        }
        a
    }
    fn union(&mut self, a: u32, b: u32) {
        let (a, b) = (self.find(a), self.find(b));
        if a != b {
            let (lo, hi) = (a.min(b), a.max(b));
            self.0[hi as usize] = lo;
        }
    }
}

fn bez(a: V3, c: V3, b: V3, t: f32) -> V3 {
    let (u, v) = (1.0 - t, t);
    add(add(mul(a, u * u), mul(c, 2.0 * u * v)), mul(b, v * v))
}

fn tip(m: &mut Mesh, row: &[u32], c: u32, class: &[u32], idx0: &[u32], sector: &[u32], copy: &[u32]) {
    let still: Vec<usize> = (0..idx0.len()).filter(|x| class[idx0[*x] as usize] == c && copy[sector[*x] as usize] == u32::MAX).collect();
    let Some(s) = still.first().map(|x| sector[*x]) else { return };
    if still.iter().any(|x| sector[*x] != s) {
        return;
    }
    let turn = |x: usize, by: usize| x / 3 * 3 + (x % 3 + by) % 3;
    let far = |x: usize, by: usize| class[idx0[turn(x, by)] as usize];
    let Some(&out) = still.iter().find(|x| !still.iter().any(|y| far(*y, 2) == far(**x, 1))) else { return };
    let Some(&back) = still.iter().find(|x| !still.iter().any(|y| far(*y, 1) == far(**x, 2))) else { return };
    let (p, q) = (m.pos[m.idx[turn(back, 2)] as usize], m.pos[m.idx[out] as usize]);
    let line = norm(sub(q, p));
    let off = |i: u32| len(cross(sub(m.pos[i as usize], p), line));
    let mut row = row.to_vec();
    if off(row[0]) > off(row[row.len() - 1]) {
        row.reverse();
    }
    let t = out / 3;
    let v = [0, 1, 2].map(|k| m.idx[t * 3 + k]);
    let at = v.map(|i| m.pos[i as usize]);
    let n = cross(sub(at[1], at[0]), sub(at[2], at[0]));
    let nn = dot(n, n);
    if nn <= 0.0 {
        return;
    }
    let new: Vec<u32> = row.iter().map(|i| {
        let to = m.pos[*i as usize];
        let b = [0, 1, 2].map(|k| dot(cross(sub(at[(k + 2) % 3], at[(k + 1) % 3]), sub(to, at[(k + 1) % 3])), n) / nn).map(|x| x.max(0.0));
        let sum = (b[0] + b[1] + b[2]).max(1e-12);
        let id = m.push_mix(&[(v[0], b[0] / sum), (v[1], b[1] / sum), (v[2], b[2] / sum)]);
        m.pos[id as usize] = to;
        id
    }).collect();
    let mat = m.tri_mat[t];
    let old: Vec<u32> = still.iter().map(|x| m.idx[*x]).collect();
    m.idx[idx0.len()..].iter_mut().filter(|i| old.contains(i)).for_each(|i| *i = new[0]);
    still.iter().for_each(|x| m.idx[*x] = new[0]);
    let next = m.idx[turn(out, 1)];
    for k in 1..new.len() {
        m.push_tri(next, new[k - 1], new[k], mat);
    }
}

pub fn bevel(m: &mut Mesh, width: f32, segments: u32, angle_deg: f32, crease_deg: f32) -> usize {
    bevel_sel(m, width, segments, angle_deg, crease_deg, None)
}

pub fn bevel_sel(m: &mut Mesh, width: f32, segments: u32, angle_deg: f32, crease_deg: f32, pick: Option<&[bool]>) -> usize {
    bevel_some(m, width, segments, angle_deg, crease_deg, pick, None)
}

pub type Wanted<'a> = &'a dyn Fn([V3; 2], V3) -> bool;

pub fn bevel_some(m: &mut Mesh, width: f32, segments: u32, angle_deg: f32, crease_deg: f32, pick: Option<&[bool]>, want: Option<Wanted>) -> usize {
    let segs = segments.clamp(1, 16) as usize;
    let w = topo::weld(&m.pos, 1e-6);
    let hs = topo::halves(&m.idx, &w.class);
    let nt = m.nt();
    let fnrm: Vec<V3> = (0..nt).map(|t| norm(m.face_normal(t))).collect();
    let cos_thr = fm::cosf(rad(angle_deg));
    let idx0 = m.idx.clone();
    let cls = |_: &Mesh, t: usize, k: usize| w.class[idx0[t * 3 + k] as usize];
    let corner_at = |m: &Mesh, t: usize, c: u32| (0..3).find(|k| cls(m, t, *k) == c).map(|k| t * 3 + k);
    let (mut sharp, mut open, mut held) = (Vec::new(), Vec::new(), Vec::new());
    let nv0 = m.nv();
    let mut uf = Uf((0..(nt * 3) as u32).collect());
    let mut i = 0;
    while i < hs.len() {
        let mut j = i + 1;
        while j < hs.len() && hs[j].lo == hs[i].lo && hs[j].hi == hs[i].hi {
            j += 1;
        }
        let (lo, hi) = (hs[i].lo, hs[i].hi);
        if j - i == 2 {
            let (t1, t2) = (hs[i].tri as usize, hs[i + 1].tri as usize);
            if dot(fnrm[t1], fnrm[t2]) < cos_thr {
                let along = |m: &Mesh| (0..3).map(|k| (cls(m, t1, k), m.pos[idx0[t1 * 3 + k] as usize])).filter(|x| x.0 == lo || x.0 == hi).map(|x| x.1).collect::<Vec<_>>();
                if pick.is_none_or(|p| p[t1] && p[t2]) && want.is_none_or(|f| { let e = along(m); e.len() == 2 && f([fnrm[t1], fnrm[t2]], norm(sub(e[1], e[0]))) }) {
                    sharp.push((lo, hi, t1, t2));
                } else {
                    held.push((lo, hi, t1, t2));
                }
            } else {
                for c in [lo, hi] {
                    if let (Some(a), Some(b)) = (corner_at(m, t1, c), corner_at(m, t2, c)) {
                        uf.union(a as u32, b as u32);
                    }
                }
            }
        } else if j - i == 1 {
            open.push((lo, hi, hs[i].tri as usize));
        }
        i = j;
    }
    if sharp.is_empty() {
        return 0;
    }
    let mut sector = vec![u32::MAX; nt * 3];
    let mut root_of: Vec<u32> = Vec::new();
    let mut roots = std::collections::BTreeMap::new();
    for c in 0..nt * 3 {
        let r = uf.find(c as u32);
        let s = *roots.entry(r).or_insert_with(|| {
            root_of.push(r);
            root_of.len() as u32 - 1
        });
        sector[c] = s;
    }
    let ns = root_of.len();
    let mut members = vec![Vec::new(); ns];
    for c in 0..nt * 3 {
        members[sector[c] as usize].push(c);
    }
    let (mut snrm, mut cons, mut short) = (vec![[0f32; 3]; ns], vec![Vec::<(V3, f32)>::new(); ns], vec![f32::MAX; ns]);
    let mut scls = vec![0u32; ns];
    for c in 0..nt * 3 {
        let (t, k, s) = (c / 3, c % 3, sector[c] as usize);
        let p = m.tri_pos(t);
        scls[s] = cls(m, t, k);
        snrm[s] = madd(snrm[s], fnrm[t], normals::corner_angles(p)[k]);
        short[s] = short[s].min(dist(p[k], p[(k + 1) % 3])).min(dist(p[k], p[(k + 2) % 3]));
    }
    let cpos: Vec<V3> = w.rep.iter().map(|r| m.pos[*r as usize]).collect();
    let push_con = |m: &Mesh, t: usize, a: u32, b: u32, target: f32, cons: &mut Vec<Vec<(V3, f32)>>| {
        for (from, to) in [(a, b), (b, a)] {
            let Some(c) = corner_at(m, t, from) else { continue };
            let d = norm(sub(cpos[to as usize], cpos[from as usize]));
            let mut pp = norm(cross(fnrm[t], d));
            let third = (0..3).find(|k| cls(m, t, *k) != from && cls(m, t, *k) != to).map_or(cpos[from as usize], |k| m.pos[m.idx[t * 3 + k] as usize]);
            if dot(pp, sub(third, cpos[from as usize])) < 0.0 {
                pp = mul(pp, -1.0);
            }
            cons[sector[c] as usize].push((pp, target));
        }
    };
    for &(lo, hi, t1, t2) in &sharp {
        push_con(m, t1, lo, hi, width, &mut cons);
        push_con(m, t2, lo, hi, width, &mut cons);
    }
    for &(lo, hi, t) in &open {
        push_con(m, t, lo, hi, 0.0, &mut cons);
    }
    for &(lo, hi, t1, t2) in &held {
        push_con(m, t1, lo, hi, 0.0, &mut cons);
        push_con(m, t2, lo, hi, 0.0, &mut cons);
    }
    let off: Vec<V3> = (0..ns).map(|s| {
        if !cons[s].iter().any(|c| c.1 > 0.0) {
            return [0.0; 3];
        }
        let n = norm_or(snrm[s], Y);
        let u = perp(n);
        let v = cross(n, u);
        let (mut a11, mut a12, mut a22, mut b1, mut b2) = (0f32, 0f32, 0f32, 0f32, 0f32);
        for (p, t) in &cons[s] {
            let (x, y) = (dot(*p, u), dot(*p, v));
            (a11, a12, a22, b1, b2) = (a11 + x * x, a12 + x * y, a22 + y * y, b1 + x * t, b2 + y * t);
        }
        let det = a11 * a22 - a12 * a12;
        let x = if det.abs() > 1e-6 * (a11 + a22) * (a11 + a22) {
            add(mul(u, (a22 * b1 - a12 * b2) / det), mul(v, (a11 * b2 - a12 * b1) / det))
        } else {
            let sum = cons[s].iter().filter(|c| c.1 > 0.0).fold([0.0; 3], |acc, c| add(acc, c.0));
            mul(norm_or(sub(sum, mul(n, dot(sum, n))), u), width)
        };
        let l = len(x);
        let cap = short[s] * 0.45;
        if l > cap { mul(x, cap / l) } else { x }
    }).collect();
    let mut copy = vec![u32::MAX; ns];
    for s in 0..ns {
        if len(off[s]) == 0.0 {
            continue;
        }
        let target = add(cpos[scls[s] as usize], off[s]);
        let mut best = (f32::MIN, 0usize, [0f32; 3]);
        for &c in &members[s] {
            let (t, p) = (c / 3, m.tri_pos(c / 3));
            let n = cross(sub(p[1], p[0]), sub(p[2], p[0]));
            let nn = dot(n, n);
            if nn <= 0.0 {
                continue;
            }
            let bary = [0, 1, 2].map(|k| dot(cross(sub(p[(k + 2) % 3], p[(k + 1) % 3]), sub(target, p[(k + 1) % 3])), n) / nn);
            let worst = bary[0].min(bary[1]).min(bary[2]);
            if worst > best.0 {
                best = (worst, t, bary);
            }
        }
        let (t, b) = (best.1, best.2.map(|x| x.max(0.0)));
        let sum = (b[0] + b[1] + b[2]).max(1e-12);
        let parts: Vec<(u32, f32)> = (0..3).map(|k| (m.idx[t * 3 + k], b[k] / sum)).collect();
        let id = m.push_mix(&parts);
        m.pos[id as usize] = target;
        copy[s] = id;
    }
    for c in 0..nt * 3 {
        let s = sector[c] as usize;
        if copy[s] != u32::MAX {
            m.idx[c] = copy[s];
        }
    }
    let mut ends: std::collections::BTreeMap<u32, Vec<Vec<u32>>> = std::collections::BTreeMap::new();
    for &(lo, hi, t1, t2) in &sharp {
        let d = norm(sub(cpos[hi as usize], cpos[lo as usize]));
        let prof = |m: &mut Mesh, c: u32| -> Option<Vec<u32>> {
            let (a, b) = (copy[sector[corner_at(m, t1, c)?] as usize], copy[sector[corner_at(m, t2, c)?] as usize]);
            if a == u32::MAX || b == u32::MAX {
                return None;
            }
            let (pa, pb) = (m.pos[a as usize], m.pos[b as usize]);
            let o = cpos[c as usize];
            let ctrl = madd(o, d, dot(sub(lerp(pa, pb, 0.5), o), d));
            let mut row = vec![a];
            for k in 1..segs {
                let t = k as f32 / segs as f32;
                let id = m.push_mix(&[(a, 1.0 - t), (b, t)]);
                m.pos[id as usize] = bez(pa, ctrl, pb, t);
                row.push(id);
            }
            row.push(b);
            Some(row)
        };
        let (Some(l), Some(h)) = (prof(m, lo), prof(m, hi)) else { continue };
        let out = norm_or(add(fnrm[t1], fnrm[t2]), fnrm[t1]);
        let mut mb = Mb { mat: m.tri_mat[t1], tint: [255; 4], m };
        for k in 0..segs {
            mb.quad_o(l[k], l[k + 1], h[k + 1], h[k], out);
        }
        ends.entry(lo).or_default().push(l);
        ends.entry(hi).or_default().push(h);
    }
    for (c, mut profs) in ends {
        if profs.len() == 1 {
            tip(m, &profs[0], c, &w.class, &idx0, &sector, &copy);
        }
        if profs.len() < 3 {
            continue;
        }
        let mut ring = profs.remove(0);
        while !profs.is_empty() {
            let last = *ring.last().unwrap();
            let Some(k) = profs.iter().position(|p| p[0] == last || *p.last().unwrap() == last) else { break };
            let mut p = profs.remove(k);
            if p[0] != last {
                p.reverse();
            }
            ring.extend_from_slice(&p[1..]);
        }
        if ring.first() == ring.last() {
            ring.pop();
        }
        if ring.len() < 3 {
            continue;
        }
        if m.idx.chunks_exact(3).any(|t| (0..3).any(|k| t[k] == ring[0] && t[(k + 1) % 3] == ring[1])) {
            ring.reverse();
        }
        let mat = m.tri_mat[0];
        let avg = mul(ring.iter().fold([0.0; 3], |a, i| add(a, m.pos[*i as usize])), 1.0 / ring.len() as f32);
        let center = if segs == 1 { ring[0] } else {
            let parts: Vec<(u32, f32)> = ring.iter().map(|i| (*i, 1.0 / ring.len() as f32)).collect();
            let id = m.push_mix(&parts);
            m.pos[id as usize] = lerp(avg, cpos[c as usize], 0.3);
            id
        };
        for k in 0..ring.len() {
            let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
            if a != center && b != center {
                m.push_tri(center, a, b, mat);
            }
        }
    }
    if pick.is_some() || want.is_some() {
        crate::tjunc::fix(m, width * 1e-3, 8);
        crate::tjunc::fill_new(m, nv0, 4 * segs + 8);
    }
    m.compact();
    normals::auto(m, crease_deg);
    sharp.len()
}

