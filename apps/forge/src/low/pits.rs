use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, topo};
use std::collections::HashMap;

const SHARP: f32 = 0.88;

struct Sides {
    class: Vec<u32>,
    faces: Vec<V3>,
    edges: HashMap<(u32, u32), u32>,
}

impl Sides {
    fn of(m: &Mesh) -> Sides {
        let w = topo::weld(&m.pos, super::melt::size(m) * 2e-7);
        let mut edges = HashMap::new();
        for t in 0..m.nt() {
            let c = m.tri(t).map(|v| w.class[v]);
            (0..3).for_each(|k| { edges.insert((c[k], c[(k + 1) % 3]), t as u32); });
        }
        Sides { faces: (0..m.nt()).map(|t| norm(m.face_normal(t))).collect(), class: w.class, edges }
    }

    fn rounds(&self, m: &Mesh, t: usize) -> [(u32, u32); 3] {
        let c = m.tri(t).map(|v| self.class[v]);
        [0, 1, 2].map(|k| (c[k], c[(k + 1) % 3]))
    }

    fn lip(&self, m: &Mesh, t: usize, e: (u32, u32)) -> Option<(u32, bool)> {
        let o = *self.edges.get(&(e.1, e.0))?;
        let (a, b) = (self.faces[t], self.faces[o as usize]);
        if dot(a, b) > SHARP {
            return Some((o, false));
        }
        let from = m.tri_pos(t)[0];
        let apex = m.tri(o as usize).into_iter().find(|v| self.class[*v] != e.0 && self.class[*v] != e.1).unwrap_or(0);
        Some((o, dot(a, sub(m.pos[apex], from)) < 0.0))
    }
}

fn once(m: &Mesh, fill: f32, busy: &dyn Fn(V3, V3, f32) -> bool) -> Option<(Mesh, usize)> {
    let s = Sides::of(m);
    let spot: HashMap<u32, V3> = s.class.iter().zip(&m.pos).map(|(c, p)| (*c, *p)).collect();
    let mut of = vec![u32::MAX; m.nt()];
    let mut regions: Vec<Vec<u32>> = Vec::new();
    for t in 0..m.nt() {
        if of[t] != u32::MAX {
            continue;
        }
        let k = regions.len() as u32;
        let (mut stack, mut l) = (vec![t as u32], Vec::new());
        of[t] = k;
        while let Some(t) = stack.pop() {
            l.push(t);
            for e in s.rounds(m, t as usize) {
                if let Some((o, false)) = s.lip(m, t as usize, e) && of[o as usize] == u32::MAX {
                    of[o as usize] = k;
                    stack.push(o);
                }
            }
        }
        regions.push(l);
    }
    let mut keep = vec![true; m.nt()];
    let mut caps: Vec<(Vec<V3>, V3, V3, u16)> = Vec::new();
    let mut count = 0;
    'next: for (k, l) in regions.iter().enumerate() {
        let mut rim: HashMap<u32, (u32, u32)> = HashMap::new();
        for t in l {
            for e in s.rounds(m, *t as usize) {
                match s.edges.get(&(e.1, e.0)) {
                    Some(o) if of[*o as usize] != k as u32 => { if rim.insert(e.0, (e.1, *o)).is_some() { continue 'next; } }
                    Some(_) => {}
                    None => continue 'next,
                }
            }
        }
        if rim.len() < 3 {
            continue;
        }
        let mut loops: Vec<(Vec<V3>, V3, u16)> = Vec::new();
        while let Some(a) = rim.keys().min().copied() {
            let (mut now, mut pts, mut out, mut mat) = (a, Vec::new(), [0f32; 3], 0);
            while let Some((b, o)) = rim.remove(&now) {
                pts.push(spot[&now]);
                out = add(out, s.faces[o as usize]);
                mat = m.tri_mat[o as usize];
                now = b;
            }
            let wide = pts.iter().flat_map(|p| pts.iter().step_by((pts.len() / 24).max(1)).map(move |q| dist(*p, *q))).fold(0f32, f32::max);
            if now != a || wide > fill || pts.len() < 3 {
                continue 'next;
            }
            loops.push((pts, norm(out), mat));
        }
        let (mut mid, mut all) = ([0f32; 3], 0f32);
        for t in l {
            let (p, w) = (m.tri_pos(*t as usize), len(m.face_normal(*t as usize)));
            mid = madd(mid, add(add(p[0], p[1]), p[2]), w / 3.0);
            all += w;
        }
        let mid = mul(mid, 1.0 / all.max(1e-20));
        let set: Vec<(V3, V3, f32, bool)> = loops.iter().map(|(p, n, _)| {
            let c = mul(p.iter().fold([0.0; 3], |s, q| add(s, *q)), 1.0 / p.len() as f32);
            let wide = p.iter().map(|q| dist(*q, c)).fold(0f32, f32::max) * 2.0;
            (c, *n, wide, dot(sub(mid, c), *n) < -0.08 * wide)
        }).collect();
        if set.iter().any(|x| !x.3 || busy(x.0, x.1, x.2)) {
            continue;
        }
        l.iter().for_each(|t| keep[*t as usize] = false);
        caps.extend(loops.into_iter().zip(set).map(|((p, n, mat), (c, ..))| (p, n, c, mat)));
        count += 1;
    }
    if count == 0 {
        return None;
    }
    let mut out = m.clone();
    out.keep_tris(&keep);
    for (p, n, c, mat) in caps {
        let base = out.nv() as u32;
        p.iter().chain([&c]).for_each(|q| { out.push(*q, n, [0.0; 2], [255; 4]); });
        let k = p.len() as u32;
        (0..k).for_each(|i| out.push_tri(base + i, base + (i + 1) % k, base + k, mat));
    }
    Some((out, count))
}

pub fn fill(m: &Mesh, most: f32, busy: &dyn Fn(V3, V3, f32) -> bool) -> (Mesh, usize) {
    let (mut now, mut all) = (m.clone(), 0);
    for _ in 0..3 {
        let Some((next, n)) = once(&now, most, busy) else { break };
        (now, all) = (next, all + n);
    }
    (now, all)
}
