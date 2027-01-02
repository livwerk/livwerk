use engine_core_base::fm;
use engine_core_mesh::v::*;
use std::collections::BTreeMap;

const B: i32 = 8;
const N: usize = 9;
const ROOM: usize = N * N * N;

pub struct Sheet {
    pub pos: Vec<V3>,
    pub nrm: Vec<V3>,
    pub vel: Vec<V3>,
    pub tris: Vec<[u32; 3]>,
}

fn bump(q: f32) -> f32 {
    let t = 1.0 - q * q;
    if t > 0.0 { t * t * t } else { 0.0 }
}

struct Block {
    at: [i32; 3],
    far: Vec<f32>,
}

pub fn wrap(x: &[V3], v: Option<&[V3]>, size: &[f32], d: f32, cell: f32) -> Sheet {
    let reach = d * 2.1;
    let key = |p: V3| p.map(|c| (c / cell).floor() as i32);
    let mut owns: BTreeMap<[i32; 3], Vec<u32>> = BTreeMap::new();
    for (i, p) in x.iter().enumerate() {
        let (lo, hi) = (key(p.map(|c| c - reach)).map(|c| c.div_euclid(B)), key(p.map(|c| c + reach)).map(|c| c.div_euclid(B)));
        for z in lo[2]..=hi[2] {
            for y in lo[1]..=hi[1] {
                for x in lo[0]..=hi[0] {
                    owns.entry([x, y, z]).or_default().push(i as u32);
                }
            }
        }
    }
    let list: Vec<(&[i32; 3], &Vec<u32>)> = owns.iter().collect();
    let blocks: Vec<Option<Block>> = engine_core_trace::par::rows(list.len() as u32, if list.len() < 12 { 1 } else { 8 }, &|k| {
        let (at, who) = list[k as usize];
        let base = at.map(|c| (c * B) as f32 * cell);
        let (mut w, mut c, mut r) = (vec![0f32; ROOM], vec![[0f32; 3]; ROOM], vec![0f32; ROOM]);
        for i in who {
            let i = *i as usize;
            let p = sub(x[i], base);
            let lo = p.map(|c| (((c - reach) / cell).ceil() as i32).clamp(0, N as i32));
            let hi = p.map(|c| (((c + reach) / cell).floor() as i32).clamp(-1, N as i32 - 1));
            for z in lo[2]..=hi[2] {
                for y in lo[1]..=hi[1] {
                    for a in lo[0]..=hi[0] {
                        let q = sub([a as f32 * cell, y as f32 * cell, z as f32 * cell], p);
                        let s = dot(q, q);
                        if s < reach * reach {
                            let g = bump(fm::sqrtf(s) / reach);
                            let n = (z as usize * N + y as usize) * N + a as usize;
                            w[n] += g;
                            c[n] = madd(c[n], p, g);
                            r[n] += g * size[i];
                        }
                    }
                }
            }
        }
        let mut far = vec![d * 2.0; ROOM];
        let mut any = false;
        for n in 0..ROOM {
            if w[n] > 1e-6 {
                let q = [(n % N) as f32 * cell, (n / N % N) as f32 * cell, (n / N / N) as f32 * cell];
                far[n] = dist(q, mul(c[n], 1.0 / w[n])) - r[n] / w[n];
                any |= far[n] < 0.0;
            }
        }
        any.then_some(Block { at: *at, far })
    });
    let blocks: Vec<Block> = blocks.into_iter().flatten().collect();
    let mut s = mesh(&blocks, cell);
    if let Some(v) = v {
        let grid = crate::grid::Grid::new(x, d * 1.5);
        s.vel = s.pos.iter().map(|p| {
            let (mut s, mut w) = ([0f32; 3], 0f32);
            grid.near(*p, d * 1.5, |i| { let g = bump(dist(*p, x[i as usize]) / (d * 1.5)); s = madd(s, v[i as usize], g); w += g; });
            if w > 1e-6 { mul(s, 1.0 / w) } else { [0.0; 3] }
        }).collect();
    }
    s
}

struct Patch {
    pos: Vec<V3>,
    ids: Vec<u32>,
}

fn corners(b: &Block, k: usize) -> Option<V3> {
    let o = [k % 8, k / 8 % 8, k / 64];
    let c: [f32; 8] = std::array::from_fn(|i| b.far[((o[2] + (i >> 2)) * N + o[1] + (i >> 1 & 1)) * N + o[0] + (i & 1)]);
    let inside = c.iter().filter(|x| **x < 0.0).count();
    if inside == 0 || inside == 8 {
        return None;
    }
    let (mut p, mut m) = ([0f32; 3], 0f32);
    for (i, j) in [(0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (1, 3), (4, 6), (5, 7), (0, 4), (1, 5), (2, 6), (3, 7)] {
        if (c[i] < 0.0) != (c[j] < 0.0) {
            let t = c[i] / (c[i] - c[j]);
            let q = |i: usize| [(i & 1) as f32, (i >> 1 & 1) as f32, (i >> 2) as f32];
            (p, m) = (add(p, lerp(q(i), q(j), t)), m + 1.0);
        }
    }
    Some([0, 1, 2].map(|a| (b.at[a] * B) as f32 + o[a] as f32 + p[a] / m))
}

fn mesh(blocks: &[Block], cell: f32) -> Sheet {
    let wide = if blocks.len() < 12 { 1 } else { 8 };
    let patches = engine_core_trace::par::rows(blocks.len() as u32, wide, &|b| {
        let (b, mut p) = (&blocks[b as usize], Patch { pos: Vec::new(), ids: vec![u32::MAX; 512] });
        for k in 0..512 {
            if let Some(q) = corners(b, k) {
                p.ids[k] = p.pos.len() as u32;
                p.pos.push(mul(q, cell));
            }
        }
        p
    });
    let spot: BTreeMap<[i32; 3], usize> = blocks.iter().enumerate().map(|(i, b)| (b.at, i)).collect();
    let mut first = vec![0u32];
    patches.iter().for_each(|p| first.push(first[first.len() - 1] + p.pos.len() as u32));
    let tris = engine_core_trace::par::rows(blocks.len() as u32, wide, &|k| {
        let b = &blocks[k as usize];
        let id = |o: [i32; 3]| -> Option<u32> {
            let (own, at) = if o.iter().all(|c| *c >= 0) {
                (k as usize, o)
            } else {
                let up = [0, 1, 2].map(|a| b.at[a] + o[a].div_euclid(B));
                (*spot.get(&up)?, o.map(|c| c.rem_euclid(B)))
            };
            let i = patches[own].ids[((at[2] * B + at[1]) * B + at[0]) as usize];
            (i != u32::MAX).then_some(first[own] + i)
        };
        let mut out = Vec::new();
        for z in 0..B {
            for y in 0..B {
                for x in 0..B {
                    let g = [x, y, z];
                    let at = |g: [i32; 3]| b.far[((g[2] as usize) * N + g[1] as usize) * N + g[0] as usize];
                    let here = at(g);
                    for a in 0..3 {
                        let mut up = g;
                        up[a] += 1;
                        if (here < 0.0) == (at(up) < 0.0) {
                            continue;
                        }
                        let (c, d) = ((a + 1) % 3, (a + 2) % 3);
                        let side = |x: i32, y: i32| { let mut q = g; q[c] -= x; q[d] -= y; id(q) };
                        if let (Some(p), Some(q), Some(r), Some(s)) = (side(0, 0), side(1, 0), side(1, 1), side(0, 1)) {
                            let quad = if here < 0.0 { [p, q, r, s] } else { [p, s, r, q] };
                            out.push([quad[0], quad[1], quad[2]]);
                            out.push([quad[0], quad[2], quad[3]]);
                        }
                    }
                }
            }
        }
        out
    }).concat();
    let mut pos: Vec<V3> = patches.into_iter().flat_map(|p| p.pos).collect();
    smooth(&mut pos, &tris);
    let mut nrm = vec![[0f32; 3]; pos.len()];
    for t in &tris {
        let [a, b, c] = t.map(|i| pos[i as usize]);
        let n = cross(sub(b, a), sub(c, a));
        t.iter().for_each(|i| nrm[*i as usize] = add(nrm[*i as usize], n));
    }
    for _ in 0..3 {
        let was = nrm.clone();
        for t in &tris {
            let sum = t.iter().fold([0.0; 3], |a, i| add(a, norm_or(was[*i as usize], Y)));
            t.iter().for_each(|i| nrm[*i as usize] = madd(nrm[*i as usize], sum, len(was[*i as usize]) * 0.12));
        }
    }
    nrm.iter_mut().for_each(|n| *n = norm_or(*n, Y));
    Sheet { pos, nrm, vel: Vec::new(), tris }
}

fn smooth(pos: &mut [V3], tris: &[[u32; 3]]) {
    for k in [0.55f32, -0.35, 0.55, -0.35, 0.5] {
        let mut sum = vec![([0f32; 3], 0f32); pos.len()];
        for t in tris {
            for i in 0..3 {
                let (a, b) = (t[i] as usize, t[(i + 1) % 3] as usize);
                (sum[a].0, sum[a].1) = (add(sum[a].0, pos[b]), sum[a].1 + 1.0);
                (sum[b].0, sum[b].1) = (add(sum[b].0, pos[a]), sum[b].1 + 1.0);
            }
        }
        for (p, (s, n)) in pos.iter_mut().zip(sum) {
            if n > 0.0 {
                *p = lerp(*p, mul(s, 1.0 / n), k);
            }
        }
    }
}
