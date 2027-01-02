use crate::ray::Bvh;
use engine_core_base::fm;
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, topo};
use std::collections::HashMap;

pub struct Opts {
    pub steps: u32,
    pub dt: f32,
    pub iters: u32,
    pub gravity: f32,
    pub stretch: f32,
    pub bend: f32,
    pub thickness: f32,
    pub friction: f32,
    pub damping: f32,
    pub ground: Option<f32>,
}

pub struct Stats {
    pub speed: f32,
    pub inside: usize,
    pub stretch: f32,
}

fn stick(x: V3, prev: V3, n: V3, depth: f32, mu: f32) -> V3 {
    let dx = sub(x, prev);
    let t = sub(dx, mul(n, dot(dx, n)));
    let l = len(t);
    if l < 1e-12 {
        return x;
    }
    let k = if l <= mu * depth { 1.0 } else { (mu * depth / l).min(1.0) };
    madd(x, t, -k)
}

pub fn drape(m: &Mesh, pin: &[bool], colliders: &[[V3; 3]], o: &Opts) -> (Vec<V3>, Stats) {
    let w = topo::weld(&m.pos, 0.0);
    let mut x: Vec<V3> = w.rep.iter().map(|r| m.pos[*r as usize]).collect();
    let fixed: Vec<bool> = { let mut f = vec![false; w.n]; for (v, p) in pin.iter().enumerate() { if *p { f[w.class[v] as usize] = true; } } f };
    let mut edges: HashMap<(u32, u32), Vec<u32>> = HashMap::new();
    for t in m.idx.chunks_exact(3) {
        let c = [t[0], t[1], t[2]].map(|v| w.class[v as usize]);
        for k in 0..3 {
            let (a, b, opp) = (c[k], c[(k + 1) % 3], c[(k + 2) % 3]);
            if a != b {
                edges.entry((a.min(b), a.max(b))).or_default().push(opp);
            }
        }
    }
    let mut keys: Vec<(u32, u32)> = edges.keys().copied().collect();
    keys.sort_unstable();
    let stretch: Vec<(u32, u32, f32)> = keys.iter().map(|(a, b)| (*a, *b, dist(x[*a as usize], x[*b as usize]))).collect();
    let bend: Vec<(u32, u32, f32)> = keys.iter().filter(|k| edges[k].len() == 2 && edges[k][0] != edges[k][1]).map(|k| { let (c, d) = (edges[k][0], edges[k][1]); (c, d, dist(x[c as usize], x[d as usize])) }).collect();
    let bvh = (!colliders.is_empty()).then(|| Bvh::build(colliders));
    let mut v = vec![[0f32; 3]; w.n];
    let mut speed = 0f32;
    let solve = |x: &mut [V3], cons: &[(u32, u32, f32)], k: f32| {
        for &(a, b, rest) in cons {
            let (ia, ib) = (a as usize, b as usize);
            let (fa, fb) = (fixed[ia], fixed[ib]);
            if fa && fb {
                continue;
            }
            let d = sub(x[ib], x[ia]);
            let l = fm::sqrtf(dot(d, d));
            if l < 1e-12 {
                continue;
            }
            let c = (l - rest) / l * k;
            let (wa, wb) = if fa { (0.0, 1.0) } else if fb { (1.0, 0.0) } else { (0.5, 0.5) };
            x[ia] = madd(x[ia], d, c * wa);
            x[ib] = madd(x[ib], d, -c * wb);
        }
    };
    let h = o.dt / o.iters.max(1) as f32;
    for _ in 0..o.steps * o.iters.max(1) {
        let prev = x.clone();
        for i in 0..w.n {
            if !fixed[i] {
                v[i][1] -= o.gravity * h;
                x[i] = madd(x[i], v[i], h);
            }
        }
        solve(&mut x, &stretch, o.stretch);
        solve(&mut x, &bend, o.bend);
        for i in 0..w.n {
            if fixed[i] {
                continue;
            }
            if let Some(b) = &bvh {
                if let Some((t, q, _)) = b.nearest(x[i], o.thickness * 4.0 + 0.05) {
                    let tri = colliders[t as usize];
                    let n = norm_or(cross(sub(tri[1], tri[0]), sub(tri[2], tri[0])), Y);
                    let s = dot(sub(x[i], q), n);
                    if s < o.thickness {
                        x[i] = madd(x[i], n, o.thickness - s);
                        x[i] = stick(x[i], prev[i], n, o.thickness - s, o.friction);
                    }
                }
            }
            if let Some(g) = o.ground {
                if x[i][1] < g + o.thickness {
                    let d = g + o.thickness - x[i][1];
                    x[i][1] = g + o.thickness;
                    x[i] = stick(x[i], prev[i], Y, d, o.friction);
                }
            }
        }
        speed = 0.0;
        for i in 0..w.n {
            if !fixed[i] {
                v[i] = mul(sub(x[i], prev[i]), (1.0 - o.damping) / h);
                speed = speed.max(len(v[i]));
            }
        }
    }
    let inside = bvh.as_ref().map(|b| (0..w.n).filter(|i| b.nearest(x[*i], 0.05).is_some_and(|(t, q, _)| { let tri = colliders[t as usize]; dot(sub(x[*i], q), cross(sub(tri[1], tri[0]), sub(tri[2], tri[0]))) < 0.0 })).count()).unwrap_or(0);
    let worst = stretch.iter().map(|(a, b, r)| dist(x[*a as usize], x[*b as usize]) / r.max(1e-9) - 1.0).fold(0f32, f32::max);
    ((0..m.nv()).map(|i| x[w.class[i] as usize]).collect(), Stats { speed, inside, stretch: worst })
}
