use engine_core_mesh::v::*;

type Quad = [f64; 10];

fn plane(n: [f64; 3], d: f64, w: f64) -> Quad {
    [n[0] * n[0] * w, n[0] * n[1] * w, n[0] * n[2] * w, n[0] * d * w, n[1] * n[1] * w, n[1] * n[2] * w, n[1] * d * w, n[2] * n[2] * w, n[2] * d * w, d * d * w]
}

fn qadd(a: &Quad, b: &Quad) -> Quad {
    core::array::from_fn(|i| a[i] + b[i])
}

fn d3(p: V3) -> [f64; 3] {
    p.map(|x| x as f64)
}

struct Ring {
    start: Vec<u32>,
    tri: Vec<u32>,
}

impl Ring {
    fn new(nv: usize, tris: &[[u32; 3]]) -> Ring {
        let mut start = vec![0u32; nv + 1];
        tris.iter().flatten().for_each(|v| start[*v as usize + 1] += 1);
        (0..nv).for_each(|v| start[v + 1] += start[v]);
        let (mut fill, mut tri) = (start.clone(), vec![0u32; tris.len() * 3]);
        for (t, x) in tris.iter().enumerate() {
            for v in x {
                tri[fill[*v as usize] as usize] = t as u32;
                fill[*v as usize] += 1;
            }
        }
        Ring { start, tri }
    }
    fn of(&self, v: u32) -> &[u32] {
        &self.tri[self.start[v as usize] as usize..self.start[v as usize + 1] as usize]
    }
    fn around(&self, tris: &[[u32; 3]], v: u32) -> Vec<u32> {
        let mut n: Vec<u32> = self.of(v).iter().flat_map(|t| tris[*t as usize]).filter(|x| *x != v).collect();
        n.sort_unstable();
        n.dedup();
        n
    }
}

struct Local {
    q: Quad,
    c: [f64; 3],
}

fn shift(q: &Quad, c: [f64; 3]) -> Local {
    let n = [q[0] * c[0] + q[1] * c[1] + q[2] * c[2] + q[3], q[1] * c[0] + q[4] * c[1] + q[5] * c[2] + q[6], q[2] * c[0] + q[5] * c[1] + q[7] * c[2] + q[8]];
    let d = n[0] * c[0] + n[1] * c[1] + n[2] * c[2] + q[3] * c[0] + q[6] * c[1] + q[8] * c[2] + q[9];
    Local { q: [q[0], q[1], q[2], n[0], q[4], q[5], n[1], q[7], n[2], d], c }
}

impl Local {
    fn err(&self, p: [f64; 3]) -> f64 {
        let (q, x, y, z) = (&self.q, p[0] - self.c[0], p[1] - self.c[1], p[2] - self.c[2]);
        (q[0] * x * x + 2.0 * q[1] * x * y + 2.0 * q[2] * x * z + 2.0 * q[3] * x + q[4] * y * y + 2.0 * q[5] * y * z + 2.0 * q[6] * y + q[7] * z * z + 2.0 * q[8] * z + q[9]).max(0.0)
    }
    fn min(&self) -> Option<[f64; 3]> {
        let q = &self.q;
        let (a, b, c, d, e, f) = (q[0], q[1], q[2], q[4], q[5], q[7]);
        let det = a * (d * f - e * e) - b * (b * f - e * c) + c * (b * e - d * c);
        let s = a + d + f;
        if s <= 0.0 || det.abs() < 1e-5 * s * s * s {
            return None;
        }
        let (r0, r1, r2) = (-q[3], -q[6], -q[8]);
        let x = (r0 * (d * f - e * e) - b * (r1 * f - e * r2) + c * (r1 * e - d * r2)) / det;
        let y = (a * (r1 * f - e * r2) - r0 * (b * f - e * c) + c * (b * r2 - r1 * c)) / det;
        let z = (a * (d * r2 - r1 * e) - b * (b * r2 - r1 * c) + r0 * (b * e - d * c)) / det;
        Some([x + self.c[0], y + self.c[1], z + self.c[2]])
    }
}

fn shape(p: [V3; 3]) -> f32 {
    let l = [0, 1, 2].map(|k| { let d = sub(p[(k + 1) % 3], p[k]); dot(d, d) });
    len(cross(sub(p[1], p[0]), sub(p[2], p[0]))) / l[0].max(l[1]).max(l[2]).max(1e-30)
}

pub fn decimate(pos: &mut Vec<V3>, tris: &mut Vec<[u32; 3]>, target: usize, max_err: f32, freeze: &dyn Fn(V3) -> bool) -> f32 {
    until(pos, tris, target, max_err, freeze, (200, 3))
}

pub fn until(pos: &mut Vec<V3>, tris: &mut Vec<[u32; 3]>, target: usize, max_err: f32, freeze: &dyn Fn(V3) -> bool, (few, times): (usize, i32)) -> f32 {
    tris.retain(|t| t[0] != t[1] && t[1] != t[2] && t[0] != t[2]);
    let mut quad = vec![[0f64; 10]; pos.len()];
    let mut weight = vec![0f64; pos.len()];
    let mut edges: Vec<(u32, u32, u32)> = Vec::with_capacity(tris.len() * 3);
    for (t, x) in tris.iter().enumerate() {
        let p = x.map(|v| d3(pos[v as usize]));
        let (e, f) = ([0, 1, 2].map(|k| p[1][k] - p[0][k]), [0, 1, 2].map(|k| p[2][k] - p[0][k]));
        let n = [e[1] * f[2] - e[2] * f[1], e[2] * f[0] - e[0] * f[2], e[0] * f[1] - e[1] * f[0]];
        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if l > 0.0 {
            let n = n.map(|x| x / l);
            let k = plane(n, -(n[0] * p[0][0] + n[1] * p[0][1] + n[2] * p[0][2]), l * 0.5);
            for v in x {
                quad[*v as usize] = qadd(&quad[*v as usize], &k);
                weight[*v as usize] += l * 0.5;
            }
        }
        (0..3).for_each(|k| edges.push((x[k].min(x[(k + 1) % 3]), x[k].max(x[(k + 1) % 3]), t as u32)));
    }
    edges.sort_unstable();
    let mut locked = vec![false; pos.len()];
    let mut i = 0;
    while i < edges.len() {
        let mut j = i + 1;
        while j < edges.len() && (edges[j].0, edges[j].1) == (edges[i].0, edges[i].1) {
            j += 1;
        }
        if j - i != 2 {
            (locked[edges[i].0 as usize], locked[edges[i].1 as usize]) = (true, true);
        }
        i = j;
    }
    drop(edges);
    locked.iter_mut().zip(pos.iter()).for_each(|(l, p)| *l |= freeze(*p));
    let (mut worst, mut round, mut idle) = (0f32, 0, 0);
    while tris.len() > target && round < 200 {
        let lim = if max_err > 0.0 { max_err * (0.08 * 1.6f32.powi(round)).min(1.0) } else { f32::MAX };
        round += 1;
        let ring = Ring::new(pos.len(), tris);
        let (p, tr, q, w, lk) = (&*pos, &*tris, &quad, &weight, &locked);
        let mut cand: Vec<(f32, u32, u32, V3, f32)> = crate::par::rows(p.len().div_ceil(4096) as u32, &|r| {
            (r as usize * 4096..((r as usize + 1) * 4096).min(p.len())).filter_map(|a| {
                let mut best: Option<(f32, u32, u32, V3, f32)> = None;
                for b in ring.around(tr, a as u32) {
                    let bi = b as usize;
                    if lk[a] && lk[bi] {
                        continue;
                    }
                    let l = shift(&qadd(&q[a], &q[bi]), d3(p[a]));
                    let ww = (w[a] + w[bi]).max(1e-30);
                    let len2 = { let d = sub(p[a], p[bi]); dot(d, d) };
                    let mut pick = |to: V3| {
                        let e = (l.err(d3(to)) / ww).sqrt() as f32;
                        let k = e * e + len2 * 1e-4;
                        if e <= lim && best.is_none_or(|x| k < x.0) {
                            best = Some((k, a as u32, b, to, e));
                        }
                    };
                    if lk[a] { pick(p[a]) } else if lk[bi] { pick(p[bi]) } else {
                        pick(mul(add(p[a], p[bi]), 0.5));
                        pick(p[a]);
                        pick(p[bi]);
                        if let Some(o) = l.min() {
                            let o = o.map(|x| x as f32);
                            let d = sub(o, p[a]);
                            if dot(d, d) <= len2 * 2.0 {
                                pick(o);
                            }
                        }
                    }
                }
                best
            }).collect::<Vec<_>>()
        }).into_iter().flatten().collect();
        cand.sort_unstable_by(|x, y| x.0.total_cmp(&y.0).then((x.1, x.2).cmp(&(y.1, y.2))));
        let mut dirty = vec![false; pos.len()];
        let mut to = vec![u32::MAX; pos.len()];
        let (mut gone, room) = (0usize, tris.len().saturating_sub(target).div_ceil(2));
        for (_, a, b, at, e) in cand {
            if gone >= room {
                break;
            }
            if dirty[a as usize] || dirty[b as usize] {
                continue;
            }
            let (na, nb) = (ring.around(tris, a), ring.around(tris, b));
            let shared = ring.of(a).iter().filter(|t| tris[**t as usize].contains(&b)).count();
            let common = na.iter().filter(|x| nb.binary_search(x).is_ok()).count();
            if shared == 0 || shared > 2 || common != shared || na.len() + nb.len() < 7 + shared || na.len() + nb.len() > 18 {
                continue;
            }
            let ok = [a, b].iter().all(|v| ring.of(*v).iter().all(|t| {
                let x = tris[*t as usize];
                if x.contains(&a) && x.contains(&b) {
                    return true;
                }
                let p = x.map(|q| pos[q as usize]);
                let q = x.map(|q| if q == *v { at } else { pos[q as usize] });
                let (n0, n1) = (cross(sub(p[1], p[0]), sub(p[2], p[0])), cross(sub(q[1], q[0]), sub(q[2], q[0])));
                let (s0, s1) = (shape(p), shape(q));
                dot(n0, n1) > 0.4 * len(n0) * len(n1) && (s1 > 0.05 || s1 >= s0 * 0.9) && s1 > 1e-4
            }));
            if !ok {
                continue;
            }
            na.iter().chain(&nb).for_each(|x| dirty[*x as usize] = true);
            let (keep, lose) = if locked[b as usize] { (b, a) } else { (a, b) };
            pos[keep as usize] = at;
            quad[keep as usize] = qadd(&quad[a as usize], &quad[b as usize]);
            weight[keep as usize] = weight[a as usize] + weight[b as usize];
            to[lose as usize] = keep;
            worst = worst.max(e);
            gone += 1;
        }
        if gone * few < pos.len() {
            idle += 1;
        } else {
            idle = 0;
        }
        for x in tris.iter_mut().flatten() {
            if to[*x as usize] != u32::MAX {
                *x = to[*x as usize];
            }
        }
        tris.retain(|t| t[0] != t[1] && t[1] != t[2] && t[0] != t[2]);
        let mut map = vec![u32::MAX; pos.len()];
        let mut n = 0u32;
        for v in 0..pos.len() {
            if to[v] == u32::MAX {
                map[v] = n;
                let k = n as usize;
                (pos[k], quad[k], weight[k], locked[k]) = (pos[v], quad[v], weight[v], locked[v]);
                n += 1;
            }
        }
        let n = n as usize;
        pos.truncate(n);
        quad.truncate(n);
        weight.truncate(n);
        locked.truncate(n);
        tris.iter_mut().flatten().for_each(|x| *x = map[*x as usize]);
        if gone == 0 && (max_err <= 0.0 || lim >= max_err) || (idle > times && lim >= max_err) {
            break;
        }
    }
    worst
}
