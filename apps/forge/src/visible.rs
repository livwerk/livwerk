use crate::ray::Bvh;
use engine_core_base::fm;
use engine_core_mesh::v::*;

pub struct Opts {
    pub ortho: usize,
    pub near: Vec<f32>,
    pub per_near: usize,
    pub res: u32,
    pub ring: u32,
}

impl Default for Opts {
    fn default() -> Opts {
        Opts { ortho: 96, near: vec![1.05, 1.2, 1.6], per_near: 48, res: 512, ring: 2 }
    }
}

pub fn sphere_dirs(n: usize) -> Vec<V3> {
    let golden = fm::PIF * (3.0 - fm::sqrtf(5.0));
    (0..n).map(|i| {
        let y = 1.0 - 2.0 * (i as f32 + 0.5) / n as f32;
        let r = fm::sqrtf(fm::maxf(0.0, 1.0 - y * y));
        let a = golden * i as f32;
        [r * fm::cosf(a), y, r * fm::sinf(a)]
    }).collect()
}

pub fn visible(pos: &[V3], tris: &[[u32; 3]], o: &Opts) -> Vec<bool> {
    let soup: Vec<[V3; 3]> = tris.iter().map(|t| t.map(|v| pos[v as usize])).collect();
    let bvh = Bvh::build(&soup);
    let (lo, hi) = pos.iter().fold(([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]), |(l, h), p| (vmin(l, *p), vmax(h, *p)));
    let (c, r) = (mul(add(lo, hi), 0.5), len(sub(hi, lo)) * 0.5 * 1.001 + 1e-6);
    let mut cams: Vec<(V3, f32)> = sphere_dirs(o.ortho).into_iter().map(|d| (d, 0.0)).collect();
    for k in &o.near {
        cams.extend(sphere_dirs(o.per_near).into_iter().map(|d| (d, *k * r)));
    }
    let res = o.res.max(8);
    let shot = |i: u32| -> Vec<u32> {
        let (d, far) = cams[i as usize];
        let (rt, fwd) = (perp(d), mul(d, -1.0));
        let up = cross(fwd, rt);
        let mut seen: Vec<u32> = Vec::new();
        let tan = if far > 0.0 { fm::minf(1.732, r / fm::sqrtf(fm::maxf(far * far - r * r, 1e-12))) } else { 0.0 };
        for y in 0..res {
            for x in 0..res {
                let (sx, sy) = ((x as f32 + 0.5) / res as f32 * 2.0 - 1.0, (y as f32 + 0.5) / res as f32 * 2.0 - 1.0);
                let (org, dir) = if far > 0.0 {
                    (madd(c, d, far), norm(add(fwd, add(mul(rt, sx * tan), mul(up, sy * tan)))))
                } else {
                    (add(madd(c, d, 2.0 * r), add(mul(rt, sx * r), mul(up, sy * r))), fwd)
                };
                if let Some(h) = bvh.hit_tol(org, dir, 0.0, 8.0 * r, 1e-5) {
                    seen.push(h.tri);
                }
            }
        }
        seen.sort_unstable();
        seen.dedup();
        seen
    };
    let mut vis = vec![false; tris.len()];
    for list in crate::par::rows(cams.len() as u32, &shot) {
        for t in list {
            vis[t as usize] = true;
        }
    }
    for _ in 0..o.ring {
        let mut touched = vec![false; pos.len()];
        for (t, tri) in tris.iter().enumerate() {
            if vis[t] {
                for v in tri {
                    touched[*v as usize] = true;
                }
            }
        }
        for (t, tri) in tris.iter().enumerate() {
            if tri.iter().any(|v| touched[*v as usize]) {
                vis[t] = true;
            }
        }
    }
    vis
}
