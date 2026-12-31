use crate::bool_isect::{P3, cross, dot, norm, sub};
use crate::bool_kernel::{Half, Solid};
use crate::bool_net::Net;
use engine_core_mesh::{Mesh, topo};

pub const SAME: f32 = 1e-5;

fn mates(pos: &[P3], tris: &[[u32; 3]]) -> Result<Vec<u32>, P3> {
    let mut e: Vec<(u32, u32, bool, u32)> = tris.iter().enumerate().flat_map(|(t, c)| [0, 1, 2].map(|k| { let (a, b) = (c[k], c[(k + 1) % 3]); (a.min(b), a.max(b), a < b, (t * 3 + k) as u32) })).collect();
    e.sort_unstable();
    let mut pair = vec![0; e.len()];
    for l in e.chunk_by(|x, y| (x.0, x.1) == (y.0, y.1)) {
        let (a, b) = (pos[l[0].0 as usize], pos[l[0].1 as usize]);
        if l.iter().filter(|x| x.2).count() * 2 != l.len() {
            return Err([0, 1, 2].map(|k| (a[k] + b[k]) * 0.5));
        }
        let mut link = |x: u32, y: u32| { pair[x as usize] = y; pair[y as usize] = x; };
        if l.len() == 2 {
            link(l[0].3, l[1].3);
            continue;
        }
        let axis = norm(sub(b, a));
        let u = norm(cross(axis, if axis[0].abs() < 0.7 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }));
        let v = cross(axis, u);
        let mut fan: Vec<(f64, bool, u32)> = l.iter().map(|x| {
            let far = sub(pos[tris[x.3 as usize / 3][(x.3 as usize + 2) % 3] as usize], a);
            (engine_core_base::fm::atan2(dot(far, v), dot(far, u)), x.2, x.3)
        }).collect();
        fan.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)).then(x.2.cmp(&y.2)));
        let (n, mut open) = (fan.len(), Vec::new());
        let mut depth = (0, 0, 0);
        for (i, f) in fan.iter().enumerate() {
            depth.0 += if f.1 { 1 } else { -1 };
            if depth.0 > depth.1 {
                (depth.1, depth.2) = (depth.0, i + 1);
            }
        }
        for i in 0..n {
            let f = fan[(depth.2 + i) % n];
            if f.1 {
                if let Some(o) = open.pop() {
                    link(o, f.2);
                }
            } else {
                open.push(f.2);
            }
        }
    }
    Ok(pair)
}

pub fn solid(m: &Mesh) -> Result<(Solid, Vec<u32>, f32), P3> {
    let w = topo::weld(&m.pos, SAME);
    let pos: Vec<P3> = w.rep.iter().map(|r| m.pos[*r as usize].map(|x| x as f64)).collect();
    let back = m.volume() < 0.0;
    let (mut tris, mut src) = (Vec::with_capacity(m.nt()), Vec::with_capacity(m.nt()));
    for t in 0..m.nt() {
        let c = m.tri(t).map(|v| w.class[v]);
        if c[0] != c[1] && c[1] != c[2] && c[0] != c[2] {
            tris.push(if back { [c[0], c[2], c[1]] } else { c });
            src.push(t as u32);
        }
    }
    let pair = mates(&pos, &tris)?;
    let n = tris.len();
    let net = Net::new(pos, tris, pair, vec![0; n], vec![false; n]);
    let half = (0..n as u32 * 3).map(|h| Half { a: net.a(h), b: net.b(h), pair: net.twin(h) }).collect();
    let nrm = (0..net.pos.len() as u32).map(|v| if net.head[v as usize] == u32::MAX { [0.0; 3] } else { net.normal(v) }).collect();
    Ok((Solid { pos: net.pos, nrm, half }, src, if back { -1.0 } else { 1.0 }))
}

pub fn level(a: &mut Solid, b: &mut Solid, near: f64) {
    for k in 0..3 {
        let mut l: Vec<(f64, bool, u32)> = a.pos.iter().enumerate().map(|(i, p)| (p[k], false, i as u32)).chain(b.pos.iter().enumerate().map(|(i, p)| (p[k], true, i as u32))).collect();
        l.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)).then(x.2.cmp(&y.2)));
        let mut s = 0;
        while s < l.len() {
            let e = s + l[s..].partition_point(|x| x.0 - l[s].0 <= near);
            if l[s].0 != l[e - 1].0 {
                let to = l[s..e].chunk_by(|x, y| x.0 == y.0).max_by_key(|c| c.iter().map(|x| if x.1 { 1 } else { 2 }).sum::<u32>()).map_or(l[s].0, |c| c[0].0);
                for x in &l[s..e] {
                    (if x.1 { &mut *b } else { &mut *a }).pos[x.2 as usize][k] = to;
                }
            }
            s = e;
        }
    }
}

impl Solid {
    pub fn brushes(&self, o: &Solid, near: f64) -> bool {
        let tree = o.tree();
        let of = |s: &Solid, f: usize| [0, 1, 2].map(|k| s.pos[s.half[f * 3 + k].a as usize]);
        let one = |f: usize, hits: &mut Vec<u32>| {
            let p = of(self, f);
            let n = norm(crate::bool_net::area(p));
            if n.iter().any(|x| x.abs() > 1.0 - 1e-12) && n.iter().filter(|x| **x == 0.0).count() == 2 {
                return false;
            }
            tree.query([0, 1, 2].map(|k| p[0][k].min(p[1][k]).min(p[2][k]) - near), [0, 1, 2].map(|k| p[0][k].max(p[1][k]).max(p[2][k]) + near), hits);
            hits.iter().any(|g| {
                let q = of(o, *g as usize);
                let m = norm(crate::bool_net::area(q));
                dot(n, m).abs() > 1.0 - 1e-7 && q.iter().all(|x| dot(n, sub(*x, p[0])).abs() < near) && (0..3).all(|k| {
                    [(p, q, n), (q, p, m)].iter().all(|(a, b, n)| {
                        let side = cross(*n, sub(a[(k + 1) % 3], a[k]));
                        let l = crate::bool_net::len(side);
                        b.iter().any(|x| dot(side, sub(*x, a[k])) > near * l)
                    })
                })
            })
        };
        crate::par::rows(self.faces().div_ceil(512) as u32, &|r| {
            let (from, mut hits) = (r as usize * 512, Vec::new());
            (from..(from + 512).min(self.faces())).any(|f| one(f, &mut hits))
        }).into_iter().any(|x| x)
    }

    pub fn swell(&mut self, d: f64) {
        let mut sum = vec![([[0.0f64; 3]; 3], [0.0f64; 3]); self.pos.len()];
        for f in 0..self.faces() {
            let v = [0, 1, 2].map(|k| self.half[f * 3 + k].a as usize);
            let p = v.map(|i| self.pos[i]);
            let n = norm(crate::bool_net::area(p));
            for k in 0..3 {
                let (e, g) = (norm(sub(p[(k + 1) % 3], p[k])), norm(sub(p[(k + 2) % 3], p[k])));
                let wide = engine_core_base::fm::atan2(crate::bool_net::len(cross(e, g)), dot(e, g));
                let s = &mut sum[v[k]];
                for i in 0..3 {
                    (0..3).for_each(|j| s.0[i][j] += wide * n[i] * n[j]);
                    s.1[i] += wide * n[i] * d;
                }
            }
        }
        for (v, (mut m, r)) in sum.into_iter().enumerate() {
            let e = (m[0][0] + m[1][1] + m[2][2]) * 1e-3 + 1e-12;
            (0..3).for_each(|k| m[k][k] += e);
            let c = [cross(m[1], m[2]), cross(m[2], m[0]), cross(m[0], m[1])];
            let det = dot(m[0], c[0]);
            let o = [0, 1, 2].map(|k| (c[0][k] * r[0] + c[1][k] * r[1] + c[2][k] * r[2]) / det);
            let l = crate::bool_net::len(o);
            let s = if l > d.abs() * 4.0 { d.abs() * 4.0 / l } else { 1.0 };
            if l.is_finite() {
                (0..3).for_each(|k| self.pos[v][k] += o[k] * s);
            }
        }
    }
}
