use crate::ray::{Bvh, closest_on_tri};
use engine_core_mesh::v::*;

pub struct Opts {
    pub grid: u32,
    pub offset: f32,
    pub skin: f32,
}

impl Default for Opts {
    fn default() -> Opts {
        Opts { grid: 256, offset: 0.8, skin: 0.03 }
    }
}

pub struct Wrapped {
    pub pos: Vec<V3>,
    pub tris: Vec<[u32; 3]>,
    pub cell: f32,
}

pub fn puff(soup: &[[V3; 3]], o: &Opts) -> Wrapped {
    let (lo, hi) = soup.iter().flatten().fold(([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]), |(l, h), p| (vmin(l, *p), vmax(h, *p)));
    let ext = sub(hi, lo);
    let h = (ext[0].max(ext[1]).max(ext[2]) / o.grid.clamp(16, 512) as f32).max(1e-9);
    let margin = 3usize.max(o.offset.max(0.3).ceil() as usize + 2);
    let n: [usize; 3] = [0, 1, 2].map(|a| (ext[a] / h).ceil() as usize + 1 + 2 * margin);
    let org = sub(lo, [margin as f32 * h; 3]);
    let at = |i: usize, j: usize, k: usize| (k * n[1] + j) * n[0] + i;
    let total = n[0] * n[1] * n[2];
    let tau = o.offset.max(0.3) * h;
    let band = tau + 1.5 * h;
    let mut dist = vec![f32::MAX; total];
    for t in soup {
        let (tlo, thi) = (vmin(vmin(t[0], t[1]), t[2]), vmax(vmax(t[0], t[1]), t[2]));
        let a: [usize; 3] = [0, 1, 2].map(|k| (((tlo[k] - band - org[k]) / h).floor().max(0.0)) as usize);
        let b: [usize; 3] = [0, 1, 2].map(|k| ((((thi[k] + band - org[k]) / h).ceil()) as usize).min(n[k] - 1));
        for k in a[2]..=b[2] {
            for j in a[1]..=b[1] {
                for i in a[0]..=b[0] {
                    let p = add(org, [i as f32 * h, j as f32 * h, k as f32 * h]);
                    let q = closest_on_tri(p, t);
                    let d2 = dot(sub(p, q), sub(p, q));
                    let (cell, d) = (&mut dist[at(i, j, k)], d2.sqrt());
                    if d < *cell {
                        *cell = d;
                    }
                }
            }
        }
    }
    let mut outside = vec![false; total];
    let mut stack: Vec<[usize; 3]> = vec![[0, 0, 0]];
    outside[0] = true;
    while let Some([i, j, k]) = stack.pop() {
        let mut go = |i: usize, j: usize, k: usize, stack: &mut Vec<[usize; 3]>| {
            let c = at(i, j, k);
            if !outside[c] && dist[c] > tau {
                outside[c] = true;
                stack.push([i, j, k]);
            }
        };
        if i > 0 { go(i - 1, j, k, &mut stack) }
        if i + 1 < n[0] { go(i + 1, j, k, &mut stack) }
        if j > 0 { go(i, j - 1, k, &mut stack) }
        if j + 1 < n[1] { go(i, j + 1, k, &mut stack) }
        if k > 0 { go(i, j, k - 1, &mut stack) }
        if k + 1 < n[2] { go(i, j, k + 1, &mut stack) }
    }
    let s = |c: usize| if outside[c] { (dist[c].min(band + h) - tau).max(1e-6) } else { (dist[c].min(tau) - tau).min(-1e-6) };
    let cn = [n[0] - 1, n[1] - 1, n[2] - 1];
    let cat = |i: usize, j: usize, k: usize| (k * cn[1] + j) * cn[0] + i;
    let mut base = vec![u32::MAX; cn[0] * cn[1] * cn[2]];
    let mut groups: Vec<[u8; 8]> = Vec::new();
    let mut slot = vec![u32::MAX; base.len()];
    let mut pos: Vec<V3> = Vec::new();
    const CORNER: [[usize; 3]; 8] = [[0, 0, 0], [1, 0, 0], [0, 1, 0], [1, 1, 0], [0, 0, 1], [1, 0, 1], [0, 1, 1], [1, 1, 1]];
    const EDGE: [[usize; 2]; 12] = [[0, 1], [2, 3], [4, 5], [6, 7], [0, 2], [1, 3], [4, 6], [5, 7], [0, 4], [1, 5], [2, 6], [3, 7]];
    for k in 0..cn[2] {
        for j in 0..cn[1] {
            for i in 0..cn[0] {
                let ids = CORNER.map(|c| at(i + c[0], j + c[1], k + c[2]));
                let flags = ids.map(|c| outside[c]);
                if flags.iter().all(|f| *f) || flags.iter().all(|f| !*f) {
                    continue;
                }
                let mut g = [u8::MAX; 8];
                let mut ng = 0u8;
                for c in 0..8 {
                    if flags[c] || g[c] != u8::MAX {
                        continue;
                    }
                    g[c] = ng;
                    let mut changed = true;
                    while changed {
                        changed = false;
                        for e in EDGE {
                            if !flags[e[0]] && !flags[e[1]] && (g[e[0]] == ng) != (g[e[1]] == ng) {
                                g[e[0]] = ng;
                                g[e[1]] = ng;
                                changed = true;
                            }
                        }
                    }
                    ng += 1;
                }
                let cell = cat(i, j, k);
                base[cell] = pos.len() as u32;
                slot[cell] = groups.len() as u32;
                groups.push(g);
                for gi in 0..ng {
                    let (mut sum, mut cnt) = ([0f32; 3], 0f32);
                    for e in EDGE {
                        if flags[e[0]] != flags[e[1]] {
                            let inner = if flags[e[0]] { e[1] } else { e[0] };
                            if g[inner] != gi {
                                continue;
                            }
                            let (sa, sb) = (s(ids[e[0]]), s(ids[e[1]]));
                            let t = sa / (sa - sb);
                            let (ca, cb) = (CORNER[e[0]], CORNER[e[1]]);
                            sum = add(sum, [0, 1, 2].map(|a| ca[a] as f32 + (cb[a] as f32 - ca[a] as f32) * t));
                            cnt += 1.0;
                        }
                    }
                    pos.push(add(org, mul(add([i as f32, j as f32, k as f32], mul(sum, 1.0 / cnt.max(1.0))), h)));
                }
            }
        }
    }
    let mut tris: Vec<[u32; 3]> = Vec::new();
    for k in 1..cn[2] {
        for j in 1..cn[1] {
            for i in 1..cn[0] {
                let a = at(i, j, k);
                for axis in 0..3 {
                    let mut d = [0usize; 3];
                    d[axis] = 1;
                    let b = at(i + d[0], j + d[1], k + d[2]);
                    if outside[a] == outside[b] {
                        continue;
                    }
                    let inner = if outside[a] { [i + d[0], j + d[1], k + d[2]] } else { [i, j, k] };
                    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                    let cell = |du: usize, dv: usize| -> u32 {
                        let mut c = [i, j, k];
                        c[u] -= du;
                        c[v] -= dv;
                        let id = cat(c[0], c[1], c[2]);
                        if base[id] == u32::MAX {
                            return u32::MAX;
                        }
                        let corner = (inner[0] - c[0]) + 2 * (inner[1] - c[1]) + 4 * (inner[2] - c[2]);
                        let gi = groups[slot[id] as usize][corner];
                        if gi == u8::MAX { u32::MAX } else { base[id] + gi as u32 }
                    };
                    let q = [cell(1, 1), cell(0, 1), cell(0, 0), cell(1, 0)];
                    if q.contains(&u32::MAX) {
                        continue;
                    }
                    let mut dir = [0f32; 3];
                    dir[axis] = if outside[b] { 1.0 } else { -1.0 };
                    let p = q.map(|x| pos[x as usize]);
                    let fwd = dot(cross(sub(p[2], p[0]), sub(p[3], p[1])), dir) >= 0.0;
                    let short = dist2(p[0], p[2]) <= dist2(p[1], p[3]);
                    let pair = match (short, fwd) {
                        (true, true) => [[q[0], q[1], q[2]], [q[0], q[2], q[3]]],
                        (true, false) => [[q[0], q[2], q[1]], [q[0], q[3], q[2]]],
                        (false, true) => [[q[0], q[1], q[3]], [q[1], q[2], q[3]]],
                        (false, false) => [[q[0], q[3], q[1]], [q[1], q[3], q[2]]],
                    };
                    tris.extend(pair);
                }
            }
        }
    }
    Wrapped { pos, tris, cell: h }
}

pub fn wrap(soup: &[[V3; 3]], o: &Opts) -> Wrapped {
    let Wrapped { pos, tris, cell: h } = puff(soup, o);
    let bvh = Bvh::build(soup);
    let skin = o.skin.clamp(0.0, 0.5) * h;
    let reach = (o.offset.max(0.3) * 2.0 + 4.0) * h;
    let snapped = crate::par::rows(pos.len() as u32, &|i| {
        let p = pos[i as usize];
        match bvh.nearest(p, reach) {
            Some((_, q, _)) => madd(q, norm(sub(p, q)), skin),
            None => p,
        }
    });
    let w = engine_core_mesh::topo::weld(&snapped, 0.0);
    let pos: Vec<V3> = w.rep.iter().map(|r| snapped[*r as usize]).collect();
    let tris: Vec<[u32; 3]> = tris.iter().map(|t| t.map(|v| w.class[v as usize])).filter(|t| t[0] != t[1] && t[1] != t[2] && t[0] != t[2]).collect();
    Wrapped { pos, tris, cell: h }
}

fn dist2(a: V3, b: V3) -> f32 {
    let d = sub(a, b);
    dot(d, d)
}
