use crate::rig::Rig;
use engine_core_mesh::mesh::mix_skin;
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, topo};

pub struct Opts {
    pub grid: u32,
    pub falloff: f32,
    pub diffuse: u32,
    pub smooth: u32,
    pub allow: Vec<bool>,
    pub mat_allow: Vec<(u16, Vec<bool>)>,
    pub max_influences: usize,
    pub thick: bool,
}

impl Default for Opts {
    fn default() -> Opts {
        Opts { grid: 64, falloff: 3.0, diffuse: 2, smooth: 2, allow: Vec::new(), mat_allow: Vec::new(), max_influences: 4, thick: false }
    }
}

pub struct Stats {
    pub cells: usize,
    pub owned: Vec<usize>,
    pub unreached: usize,
}

type Tied = ([u16; 4], [f32; 4]);

const BLOCK: usize = 4096;

fn spread<T: Send>(many: usize, each: &(dyn Fn(usize) -> T + Sync)) -> Vec<T> {
    crate::par::rows(many.div_ceil(BLOCK) as u32, &|c| (c as usize * BLOCK..(c as usize * BLOCK + BLOCK).min(many)).map(each).collect::<Vec<T>>()).into_iter().flatten().collect()
}

fn seg_dist(p: V3, a: V3, b: V3) -> f32 {
    let ab = sub(b, a);
    let t = if dot(ab, ab) > 1e-20 { (dot(sub(p, a), ab) / dot(ab, ab)).clamp(0.0, 1.0) } else { 0.0 };
    dist(p, madd(a, ab, t))
}

fn mask<'a>(m: &Mesh, nb: usize, o: &'a Opts) -> impl Fn(usize, usize) -> bool + 'a {
    let mut vm: Vec<Option<usize>> = vec![None; m.nv()];
    if !o.mat_allow.is_empty() {
        for t in 0..m.nt() {
            if let Some(k) = o.mat_allow.iter().position(|x| x.0 == m.tri_mat[t]) {
                for v in m.tri(t) {
                    vm[v].get_or_insert(k);
                }
            }
        }
    }
    move |v: usize, b: usize| b < nb && o.allow.get(b) != Some(&false) && vm[v].is_none_or(|k| o.mat_allow[k].1.get(b) != Some(&false))
}

pub fn auto(m: &mut Mesh, rig: &Rig, o: &Opts) -> Stats {
    let nb = rig.bones.len();
    let rest = rig.rest_world();
    let segs: Vec<(V3, V3)> = rig.bones.iter().zip(&rest).map(|(b, w)| (w.t, b.tail)).collect();
    let (lo, hi) = m.bounds();
    let ext = sub(hi, lo);
    let h = (ext[0].max(ext[1]).max(ext[2]) / o.grid.clamp(8, 256) as f32).max(1e-9);
    let margin = 2usize;
    let n: [usize; 3] = [0, 1, 2].map(|a| (ext[a] / h).ceil() as usize + 1 + 2 * margin);
    let org = sub(lo, [margin as f32 * h; 3]);
    let at = |c: [usize; 3]| (c[2] * n[1] + c[1]) * n[0] + c[0];
    let cell_of = |p: V3| -> [usize; 3] { [0, 1, 2].map(|a| (((p[a] - org[a]) / h).round().max(0.0) as usize).min(n[a] - 1)) };
    let total = n[0] * n[1] * n[2];
    let mut wall = vec![false; total];
    for t in 0..m.nt() {
        let p = m.tri_pos(t);
        let (tlo, thi) = (vmin(vmin(p[0], p[1]), p[2]), vmax(vmax(p[0], p[1]), p[2]));
        let (a, b) = (cell_of(sub(tlo, [h * 0.5; 3])), cell_of(add(thi, [h * 0.5; 3])));
        for k in a[2]..=b[2] {
            for j in a[1]..=b[1] {
                for i in a[0]..=b[0] {
                    let (c, id) = (add(org, [i as f32 * h, j as f32 * h, k as f32 * h]), at([i, j, k]));
                    wall[id] = wall[id] || dist(c, crate::ray::closest_on_tri(c, &p)) <= h * 0.87;
                }
            }
        }
    }
    let mut outside = vec![false; total];
    let mut stack = vec![[0usize; 3]];
    outside[0] = true;
    while let Some(c) = stack.pop() {
        for a in 0..3 {
            for d in [-1i64, 1] {
                let v = c[a] as i64 + d;
                if v < 0 || v >= n[a] as i64 {
                    continue;
                }
                let mut q = c;
                q[a] = v as usize;
                let id = at(q);
                if !outside[id] && !wall[id] {
                    outside[id] = true;
                    stack.push(q);
                }
            }
        }
    }
    let inside: Vec<bool> = outside.iter().map(|x| !*x).collect();
    let cells = inside.iter().filter(|x| **x).count();
    let ids: Vec<u32> = (0..total as u32).filter(|c| inside[*c as usize]).collect();
    let mut slot = vec![u32::MAX; total];
    ids.iter().enumerate().for_each(|(k, c)| slot[*c as usize] = k as u32);
    let hops: Vec<(i64, f32)> = (0..27i64).filter(|k| *k != 13).map(|k| {
        let d = [k % 3 - 1, k / 3 % 3 - 1, k / 9 - 1];
        ((d[2] * n[1] as i64 + d[1]) * n[0] as i64 + d[0], [0.0, 1.0, 1.414_213_5, 1.732_050_8][d.iter().map(|x| x.unsigned_abs() as usize).sum::<usize>()] * h)
    }).collect();
    let field = crate::par::rows(nb as u32, &|bi| {
        let (a, b) = segs[bi as usize];
        let mut d = vec![f32::INFINITY; ids.len()];
        if o.allow.get(bi as usize) == Some(&false) {
            return d;
        }
        let mut ring: [Vec<(f32, u32)>; 4] = Default::default();
        let steps = ((dist(a, b) / h) * 2.0).ceil() as usize + 1;
        for s in 0..=steps {
            let k = slot[at(cell_of(lerp(a, b, s as f32 / steps as f32)))];
            if k != u32::MAX && d[k as usize] > 0.0 {
                d[k as usize] = 0.0;
                ring[0].push((0.0, k));
            }
        }
        let mut turn = 0;
        while ring.iter().any(|l| !l.is_empty()) {
            while let Some((dd, k)) = ring[turn % 4].pop() {
                if dd > d[k as usize] {
                    continue;
                }
                for (hop, step) in &hops {
                    let q = slot[(ids[k as usize] as i64 + hop) as usize];
                    if q != u32::MAX && dd + step < d[q as usize] {
                        d[q as usize] = dd + step;
                        ring[((dd + step) / h) as usize % 4].push((dd + step, q));
                    }
                }
            }
            turn += 1;
        }
        d
    });
    let wide: Vec<f32> = if o.thick {
        let mut deep: Vec<u32> = outside.iter().map(|x| if *x { 0 } else { u32::MAX }).collect();
        let mut line: std::collections::VecDeque<u32> = (0..total as u32).filter(|c| outside[*c as usize]).collect();
        let hop = [1, n[0], n[0] * n[1]];
        while let Some(c) = line.pop_front() {
            for s in hop {
                for q in [c.checked_sub(s as u32), c.checked_add(s as u32)].into_iter().flatten().filter(|q| (*q as usize) < total) {
                    if deep[q as usize] == u32::MAX {
                        deep[q as usize] = deep[c as usize] + 1;
                        line.push_back(q);
                    }
                }
            }
        }
        segs.iter().map(|(a, b)| {
            let mut l: Vec<u32> = (0..=12).map(|k| deep[at(cell_of(lerp(*a, *b, k as f32 / 12.0)))]).filter(|d| *d > 0).collect();
            l.sort_unstable();
            l.get(l.len() / 2).map_or(h, |d| *d as f32 * h)
        }).collect()
    } else {
        vec![1.0; nb]
    };
    let cells_of = |each: &(dyn Fn(usize, &mut [f32]) + Sync)| crate::par::rows(ids.len().div_ceil(BLOCK) as u32, &|c| {
        let from = c as usize * BLOCK;
        let mut l = vec![0f32; (ids.len() - from).min(BLOCK) * nb];
        l.chunks_exact_mut(nb).enumerate().for_each(|(k, r)| each(from + k, r));
        l
    }).concat();
    let mut w = cells_of(&|k, r| {
        let near = (0..nb).map(|b| (field[b][k] + 0.5 * h) / wide[b]).fold(f32::INFINITY, f32::min);
        if !near.is_finite() {
            return;
        }
        for (b, x) in r.iter_mut().enumerate().filter(|(b, _)| field[*b][k].is_finite()) {
            *x = engine_core_base::fm::powf((field[b][k] + 0.5 * h) / wide[b] / near, -o.falloff);
        }
        let sum: f32 = r.iter().sum();
        r.iter_mut().for_each(|x| *x /= sum);
    });
    let faces = [1, n[0], n[0] * n[1]];
    for _ in 0..o.diffuse {
        w = cells_of(&|k, r| {
            r.copy_from_slice(&w[k * nb..][..nb]);
            let (c, mut cnt) = (ids[k] as usize, 1.0f32);
            for s in faces.iter().flat_map(|f| [slot[c - f], slot[c + f]]).filter(|s| *s != u32::MAX) {
                r.iter_mut().zip(&w[s as usize * nb..][..nb]).for_each(|(x, y)| *x += y);
                cnt += 1.0;
            }
            r.iter_mut().for_each(|x| *x /= cnt);
        });
    }
    let ok = mask(m, nb, o);
    let pick = |v: usize| -> (Tied, bool) {
        let p = m.pos[v];
        let g = [0, 1, 2].map(|a| ((p[a] - org[a]) / h).max(0.0));
        let base = [0, 1, 2].map(|a| (g[a].floor() as usize).min(n[a] - 2));
        let fr = [0, 1, 2].map(|a| (g[a] - base[a] as f32).clamp(0.0, 1.0));
        let mut acc = vec![0f32; nb];
        let mut got = 0f32;
        for corner in 0..8usize {
            let d = [corner & 1, (corner >> 1) & 1, (corner >> 2) & 1];
            let s = slot[at([base[0] + d[0], base[1] + d[1], base[2] + d[2]])];
            if s == u32::MAX {
                continue;
            }
            let k: f32 = (0..3).map(|a| if d[a] == 1 { fr[a] } else { 1.0 - fr[a] }).product();
            for b in 0..nb {
                acc[b] += k * w[s as usize * nb + b];
            }
            got += k;
        }
        let mut cand: Vec<(f32, u16)> = (0..nb).map(|b| (acc[b], b as u16)).filter(|c| c.0 > 0.0 && ok(v, c.1 as usize)).collect();
        if got <= 1e-6 || cand.is_empty() {
            let mut by: Vec<(f32, u16)> = (0..nb).filter(|b| ok(v, *b) || (0..nb).all(|x| !ok(v, x))).map(|b| (seg_dist(p, segs[b].0, segs[b].1), b as u16)).collect();
            by.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)));
            return (([by[0].1, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]), true);
        }
        cand.sort_by(|x, y| y.0.total_cmp(&x.0).then(x.1.cmp(&y.1)));
        cand.truncate(o.max_influences.clamp(1, 4));
        let top = cand[0].0;
        let (mut j, mut wt) = ([0u16; 4], [0f32; 4]);
        let mut sum = 0.0;
        for (k, c) in cand.iter().enumerate() {
            if c.0 >= 0.02 * top {
                j[k] = c.1;
                wt[k] = c.0;
                sum += c.0;
            }
        }
        ((j, wt.map(|x| x / sum)), false)
    };
    let raw = spread(m.nv(), &pick);
    let unreached = raw.iter().filter(|r| r.1).count();
    let weld = topo::weld(&m.pos, 0.0);
    let hs = topo::halves(&m.idx, &weld.class);
    let mut cls: Vec<Tied> = weld.rep.iter().map(|r| raw[*r as usize].0).collect();
    let mut edges: Vec<(u32, u32)> = hs.iter().map(|e| (e.lo, e.hi)).collect();
    edges.dedup();
    let near = |a: u32, b: u32| {
        let l = dist(m.pos[weld.rep[a as usize] as usize], m.pos[weld.rep[b as usize] as usize]) / (2.0 * h);
        engine_core_base::fm::expf(-l * l)
    };
    let pull: Vec<f32> = edges.iter().map(|(a, b)| near(*a, *b)).collect();
    let mut total = vec![0f32; cls.len()];
    let mut start = vec![0u32; cls.len() + 1];
    for ((a, b), k) in edges.iter().zip(&pull) {
        for v in [*a as usize, *b as usize] {
            total[v] += k;
            start[v + 1] += 1;
        }
    }
    (0..cls.len()).for_each(|i| start[i + 1] += start[i]);
    let (mut at, mut ties) = (start.clone(), vec![(0u32, 0f32); edges.len() * 2]);
    for ((a, b), k) in edges.iter().zip(&pull) {
        for (v, q) in [(*a as usize, *b), (*b as usize, *a)] {
            ties[at[v] as usize] = (q, 0.3 * k / total[v].max(1.0));
            at[v] += 1;
        }
    }
    for _ in 0..o.smooth {
        cls = spread(cls.len(), &|v| mix_skin(std::iter::once((cls[v].0, cls[v].1, 0.7)).chain(ties[start[v] as usize..start[v + 1] as usize].iter().map(|(q, k)| (cls[*q as usize].0, cls[*q as usize].1, *k)))));
    }
    m.joints = weld.class.iter().map(|c| cls[*c as usize].0).collect();
    m.weights = weld.class.iter().map(|c| cls[*c as usize].1).collect();
    if !o.allow.is_empty() || !o.mat_allow.is_empty() || o.max_influences < 4 {
        for v in 0..m.nv() {
            let (j, w) = (m.joints[v], m.weights[v]);
            let mut l: Vec<(u16, f32)> = (0..4).filter(|k| w[*k] > 0.0 && ok(v, j[*k] as usize)).map(|k| (j[k], w[k])).collect();
            if l.is_empty() {
                continue;
            }
            l.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
            l.truncate(o.max_influences.clamp(1, 4));
            let s: f32 = l.iter().map(|x| x.1).sum();
            let (mut jj, mut ww) = ([0u16; 4], [0f32; 4]);
            for (k, x) in l.iter().enumerate() {
                (jj[k], ww[k]) = (x.0, x.1 / s);
            }
            (m.joints[v], m.weights[v]) = (jj, ww);
        }
    }
    let mut owned = vec![0usize; nb];
    for v in 0..m.nv() {
        owned[m.joints[v][0] as usize] += 1;
    }
    Stats { cells, owned, unreached }
}

pub fn transfer(from: &Mesh, to: &mut Mesh) -> f32 {
    let soup: Vec<[V3; 3]> = (0..from.nt()).map(|t| from.tri_pos(t)).collect();
    let bvh = crate::ray::Bvh::build(&soup);
    let reach = len(sub(from.bounds().1, from.bounds().0)) * 4.0 + 1.0;
    let mut far = 0f32;
    let (mut joints, mut weights) = (Vec::with_capacity(to.nv()), Vec::with_capacity(to.nv()));
    for p in &to.pos {
        let Some((t, q, d2)) = bvh.nearest(*p, reach) else {
            joints.push([0; 4]);
            weights.push([1.0, 0.0, 0.0, 0.0]);
            continue;
        };
        far = far.max(d2.sqrt());
        let tri = from.tri(t as usize);
        let tp = soup[t as usize];
        let (e1, e2, d) = (sub(tp[1], tp[0]), sub(tp[2], tp[0]), sub(q, tp[0]));
        let (d11, d12, d22, r1, r2) = (dot(e1, e1), dot(e1, e2), dot(e2, e2), dot(d, e1), dot(d, e2));
        let det = (d11 * d22 - d12 * d12).max(1e-30);
        let (u, v) = (((r1 * d22 - r2 * d12) / det).clamp(0.0, 1.0), ((r2 * d11 - r1 * d12) / det).clamp(0.0, 1.0));
        let w = [(1.0 - u - v).max(0.0), u, v];
        let (j, x) = mix_skin((0..3).map(|k| (from.joints[tri[k]], from.weights[tri[k]], w[k])));
        joints.push(j);
        weights.push(x);
    }
    to.joints = joints;
    to.weights = weights;
    far
}
