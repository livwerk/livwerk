use super::Low;
use super::melt::size;
use crate::ray::Bvh;
use crate::{charts, lscm};
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, normals, topo};
use std::collections::HashMap;

const SHARP: f32 = 56.0;
const STEEP: f32 = 80.0;
const CREASE: f32 = 24.0;

pub struct Truth {
    tree: Bvh,
    tris: Vec<([V3; 3], [V3; 3], V3)>,
    pub reach: f32,
    pub texel: f32,
}

impl Truth {
    pub fn of(m: &Mesh, reach: f32, texel: f32) -> Truth {
        let tris: Vec<([V3; 3], [V3; 3], V3)> = (0..m.nt()).map(|t| (m.tri_pos(t), m.tri(t).map(|i| m.nrm[i]), norm(m.face_normal(t)))).collect();
        Truth { tree: Bvh::build(&tris.iter().map(|t| t.0).collect::<Vec<_>>()), tris, reach, texel }
    }

    fn at(&self, p: V3, side: V3) -> Option<V3> {
        let h = self.tree.closest(madd(p, side, self.reach), mul(side, -1.0), 0.0, self.reach * 2.0, &mut |t, _, _, _| dot(self.tris[t as usize].2, side) > 0.25)?;
        let (q, n, face) = &self.tris[h.tri as usize];
        let w = crate::simplify_uv::weigh(madd(p, side, self.reach - h.t), *q);
        let n = norm_or((0..3).fold([0.0; 3], |s, k| madd(s, n[k], w[k])), *face);
        (dot(n, side) > 0.1).then_some(n)
    }

    fn creased(&self, a: V3, b: V3, faces: [(V3, V3); 2]) -> bool {
        let along = norm(sub(b, a));
        let hard = [0.2, 0.5, 0.8].iter().filter(|s| {
            let e = lerp(a, b, **s);
            let n = faces.map(|(tip, unit)| {
                let d = sub(tip, e);
                let d = madd(d, along, -dot(d, along));
                let l = len(d);
                self.at(madd(e, d, (self.texel * 0.8).min(l * 0.5) / l.max(1e-12)), unit).unwrap_or(unit)
            });
            dot(n[0], n[1]) < rad(CREASE).cos()
        }).count();
        hard > 1
    }
}

pub fn finish(tris: &Mesh, copies: &[Xf], truth: Option<&Truth>) -> Mesh {
    let n = tris.nt();
    let mut all = Mesh::new();
    copies.iter().for_each(|x| all.append(tris, *x));
    let w = topo::weld(&all.pos, size(&all) * 1e-6);
    all.idx.iter_mut().for_each(|i| *i = w.rep[w.class[*i as usize] as usize]);
    let mut all = soften(&all, truth);
    all.keep_tris(&(0..all.nt()).map(|t| t < n).collect::<Vec<_>>());
    all
}

pub fn relight(m: &mut Mesh, truth: &Truth) {
    let mut sum = vec![[0f32; 3]; m.nv()];
    for t in 0..m.nt() {
        let (p, v, unit) = (m.tri_pos(t), m.tri(t), norm(m.face_normal(t)));
        let mid = mul(add(add(p[0], p[1]), p[2]), 1.0 / 3.0);
        let a = normals::corner_angles(p);
        for k in 0..3 {
            if let Some(n) = truth.at(lerp(p[k], mid, (truth.texel / dist(p[k], mid).max(1e-12)).min(0.4)), unit) {
                sum[v[k]] = madd(sum[v[k]], n, a[k]);
            }
        }
    }
    m.nrm.iter_mut().zip(sum).filter(|x| len(x.1) > 0.1).for_each(|(n, s)| *n = norm(s));
}

fn root(up: &mut [u32], mut i: u32) -> u32 {
    while up[i as usize] != i {
        up[i as usize] = up[up[i as usize] as usize];
        i = up[i as usize];
    }
    i
}

fn slivers(m: &Mesh, pairs: &[(u32, u32)], unit: &[V3], thin: f32, held: &mut [bool]) {
    let long = |c: u32| dist(m.pos[m.idx[c as usize] as usize], m.pos[m.idx[(c / 3 * 3 + (c + 1) % 3) as usize] as usize]);
    for _ in 0..6 {
        let mut up: Vec<u32> = (0..m.nt() as u32).collect();
        for (p, q) in pairs.iter().zip(held.iter()).filter(|e| *e.1).map(|e| e.0) {
            let (a, b) = (root(&mut up, p / 3), root(&mut up, q / 3));
            up[a.max(b) as usize] = a.min(b);
        }
        let of: Vec<u32> = (0..m.nt() as u32).map(|t| root(&mut up, t)).collect();
        let mut wide: HashMap<u32, (f32, f32)> = HashMap::new();
        (0..m.nt()).for_each(|t| { let w = wide.entry(of[t]).or_default(); w.0 += len(m.face_normal(t)) * 0.5; w.1 += (0..3).map(|k| long((t * 3 + k) as u32)).sum::<f32>() });
        for (p, q) in pairs.iter().filter(|(p, q)| of[*p as usize / 3] == of[*q as usize / 3]) {
            wide.entry(of[*p as usize / 3]).or_default().1 -= long(*p) + long(*q);
        }
        let slim = |g: u32| wide.get(&g).is_some_and(|(a, round)| a * 2.0 < thin * round);
        let mut best: HashMap<u32, (f32, usize)> = HashMap::new();
        for (i, (p, q)) in pairs.iter().enumerate() {
            let (a, b) = (of[*p as usize / 3], of[*q as usize / 3]);
            let bend = dot(unit[*p as usize / 3], unit[*q as usize / 3]);
            if a == b || bend < -0.2 {
                continue;
            }
            for g in [a, b].into_iter().filter(|g| slim(*g)) {
                let s = best.entry(g).or_insert((f32::MIN, i));
                let own = (bend + 1.0) * long(*p);
                if own > s.0 {
                    *s = (own, i);
                }
            }
        }
        if best.is_empty() {
            return;
        }
        let ties: std::collections::HashSet<(u32, u32)> = best.values().map(|(_, i)| { let (a, b) = (of[pairs[*i].0 as usize / 3], of[pairs[*i].1 as usize / 3]); (a.min(b), a.max(b)) }).collect();
        for (i, (p, q)) in pairs.iter().enumerate() {
            let (a, b) = (of[*p as usize / 3], of[*q as usize / 3]);
            held[i] |= a != b && ties.contains(&(a.min(b), a.max(b))) && dot(unit[*p as usize / 3], unit[*q as usize / 3]) >= -0.2;
        }
    }
}

fn soften(m: &Mesh, truth: Option<&Truth>) -> Mesh {
    let nt = m.nt();
    let face: Vec<V3> = (0..nt).map(|t| m.face_normal(t)).collect();
    let unit: Vec<V3> = face.iter().map(|f| norm(*f)).collect();
    let mut up: Vec<u32> = (0..nt as u32 * 3).collect();
    let mut edges: HashMap<(u32, u32), Vec<(u32, bool)>> = HashMap::new();
    for t in 0..nt {
        for k in 0..3 {
            let (a, b) = (m.idx[t * 3 + k], m.idx[t * 3 + (k + 1) % 3]);
            edges.entry((a.min(b), a.max(b))).or_default().push(((t * 3 + k) as u32, a < b));
        }
    }
    let next = |c: u32| c / 3 * 3 + (c + 1) % 3;
    let spot = |c: u32| m.pos[m.idx[c as usize] as usize];
    let pairs: Vec<(u32, u32)> = edges.values().filter(|l| l.len() == 2 && l[0].1 != l[1].1).map(|l| (l[0].0, l[1].0)).collect();
    let (limit, flat) = (rad(if truth.is_some() { STEEP } else { SHARP }).cos(), rad(7.0).cos());
    let joined = |(p, q): (u32, u32)| {
        let (a, b) = (unit[p as usize / 3], unit[q as usize / 3]);
        let bend = dot(a, b);
        bend >= limit && (bend > flat || truth.is_none_or(|t| !t.creased(spot(p), spot(next(p)), [(spot(next(next(p))), a), (spot(next(next(q))), b)])))
    };
    let mut held: Vec<bool> = pairs.iter().map(|e| joined(*e)).collect();
    if let Some(x) = truth {
        slivers(m, &pairs, &unit, x.texel * 3.0, &mut held);
    }
    for (p, q) in pairs.into_iter().zip(held).filter(|e| e.1).map(|e| e.0) {
        for (a, b) in [(p, next(q)), (next(p), q)] {
            let (a, b) = (root(&mut up, a), root(&mut up, b));
            up[a.max(b) as usize] = a.min(b);
        }
    }
    let of: Vec<u32> = (0..nt as u32 * 3).map(|c| root(&mut up, c)).collect();
    let mut sum = vec![[0f32; 3]; nt * 3];
    for t in 0..nt {
        let (a, p) = (normals::corner_angles(m.tri_pos(t)), m.tri_pos(t));
        let mid = mul(add(add(p[0], p[1]), p[2]), 1.0 / 3.0);
        for k in 0..3 {
            let s = &mut sum[of[t * 3 + k] as usize];
            let seen = truth.and_then(|x| x.at(lerp(p[k], mid, (x.texel / dist(p[k], mid).max(1e-12)).min(0.4)), unit[t]));
            *s = match (seen, truth) {
                (Some(n), _) => madd(*s, n, a[k]),
                (None, Some(_)) => madd(*s, unit[t], a[k] * 0.1),
                _ => madd(*s, face[t], a[k]),
            };
        }
    }
    let mut out = Mesh { mats: m.mats.clone(), tri_mat: m.tri_mat.clone(), ..Mesh::default() };
    let mut at: HashMap<(u32, bool), u32> = HashMap::new();
    for t in 0..nt {
        let q: [u32; 3] = std::array::from_fn(|k| {
            let c = t * 3 + k;
            let n = norm_or(sum[of[c] as usize], unit[t]);
            let odd = dot(n, unit[t]) < 0.3;
            *at.entry((if odd { c as u32 } else { of[c] }, odd)).or_insert_with(|| out.push(m.pos[m.idx[c] as usize], if odd { unit[t] } else { n }, [0.0; 2], [255; 4]))
        });
        out.idx.extend(q);
    }
    out
}

fn doubled(uv: &[V2], tris: &[[u32; 3]]) -> bool {
    const N: usize = 640;
    let (lo, hi) = uv.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(l, h), p| ([l[0].min(p[0]), l[1].min(p[1])], [h[0].max(p[0]), h[1].max(p[1])]));
    let k = (N as f32 - 0.01) / (hi[0] - lo[0]).max(hi[1] - lo[1]).max(1e-9);
    let mut on = vec![false; N * N];
    let (mut twice, mut all) = (0usize, 0usize);
    for t in tris {
        let q = t.map(|v| { let p = uv[v as usize]; [(p[0] - lo[0]) * k, (p[1] - lo[1]) * k] });
        let side = |a: V2, b: V2, c: V2| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        let turn = side(q[0], q[1], q[2]).signum();
        let lim = |k: usize| (q.iter().map(|p| p[k]).fold(f32::MAX, f32::min).max(0.0) as usize, (q.iter().map(|p| p[k]).fold(0f32, f32::max).ceil() as usize).min(N));
        let ((x0, x1), (y0, y1)) = (lim(0), lim(1));
        for (x, y) in (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))) {
            let c = [x as f32 + 0.5, y as f32 + 0.5];
            if (0..3).all(|i| side(q[i], q[(i + 1) % 3], c) * turn > 1e-3) {
                all += 1;
                twice += std::mem::replace(&mut on[y * N + x], true) as usize;
            }
        }
    }
    twice > 4 && twice * 1500 > all
}

pub fn sheet(m: &Mesh, out: &mut Low, quick: bool) {
    let w = topo::weld(&m.pos, size(m) * 1e-6);
    let mut soft = vec![[0f32; 3]; w.n];
    for t in 0..m.nt() {
        let (q, n) = (m.tri(t), m.face_normal(t));
        let a = normals::corner_angles(m.tri_pos(t));
        (0..3).for_each(|k| { let s = &mut soft[w.class[q[k]] as usize]; *s = madd(*s, norm(n), a[k]) });
    }
    let ray = |v: usize| norm_or(soft[w.class[v] as usize], m.nrm[v]);
    if quick {
        out.mesh.mat("");
        let chart = out.next_chart();
        (0..m.nv()).for_each(|v| { out.push(m.pos[v], m.nrm[v], ray(v), [0.0; 2]); });
        for t in 0..m.nt() {
            let tag = out.next_tag();
            out.raw(m.tri(t).map(|v| v as u32), chart, tag);
        }
        return;
    }
    let own: Vec<u32> = (0..m.nv() as u32).collect();
    let (of, count) = topo::components(&m.idx, &own, m.nv());
    let mut groups: Vec<Vec<[u32; 3]>> = vec![Vec::new(); count];
    (0..m.nt()).for_each(|t| groups[of[t] as usize].push(m.tri(t).map(|i| i as u32)));
    let mut todo: Vec<(Vec<[u32; 3]>, f32)> = groups.into_iter().filter(|g| !g.is_empty()).map(|g| (g, 86.0)).collect();
    out.mesh.mat("");
    let mut rest = Vec::new();
    while let Some((tris, cone)) = todo.pop() {
        let local = |tris: &[[u32; 3]]| {
            let (mut at, mut ids): (HashMap<u32, u32>, Vec<u32>) = Default::default();
            let t: Vec<[u32; 3]> = tris.iter().map(|t| t.map(|v| *at.entry(v).or_insert_with(|| { ids.push(v); ids.len() as u32 - 1 }))).collect();
            (ids, t)
        };
        let (ids, own) = local(&tris);
        let pos: Vec<V3> = ids.iter().map(|v| m.pos[*v as usize]).collect();
        let c = charts::grow(&pos, &own, cone, 1);
        for k in 0..c.n {
            let part: Vec<[u32; 3]> = tris.iter().zip(&c.of).filter(|x| *x.1 as usize == k).map(|x| *x.0).collect();
            if part.is_empty() {
                continue;
            }
            let (ids, own) = local(&part);
            let pos: Vec<V3> = ids.iter().map(|v| m.pos[*v as usize]).collect();
            let f = lscm::flatten(&pos, &own);
            let bent = f.flips > 0 || f.stretch.1 > 2.6 * f.stretch.0.max(1e-6) || f.reach > 2.5 || part.len() > 2 && doubled(&f.uv, &own);
            if bent && cone > 9.0 && part.len() > 1 {
                todo.push((part, cone * 0.7));
                continue;
            }
            let f = if bent { lscm::flatten_by_projection(&pos, &own) } else { f };
            rest.push((ids, own, f.uv));
        }
    }
    for (ids, own, uv) in rest {
        let chart = out.next_chart();
        let base = out.mesh.nv() as u32;
        for (v, q) in ids.iter().zip(&uv) {
            let v = *v as usize;
            out.push(m.pos[v], m.nrm[v], ray(v), *q);
        }
        for t in own {
            let tag = out.next_tag();
            out.raw(t.map(|v| v + base), chart, tag);
        }
    }
}
