pub const ORTHO: usize = 96;
pub const NEAR: [f32; 3] = [1.05, 1.2, 1.6];
pub const PER_NEAR: usize = 48;
pub const RES: usize = 512;
pub const RING: usize = 2;
pub const MIN_HIDDEN: f32 = 0.1;

#[derive(Clone, Copy)]
pub struct Hit {
    pub tri: u32,
    pub l1: f32,
    pub l2: f32,
    pub depth: f32,
}

pub struct Cam {
    eye: Option<[f32; 3]>,
    c: [f32; 3],
    d: [f32; 3],
    r: [f32; 3],
    u: [f32; 3],
    k: f32,
    half: f32,
}

impl Cam {
    fn dir(k: usize, n: usize, twist: f32) -> [f32; 3] {
        let z = 1.0 - (2 * k + 1) as f32 / n as f32;
        let (s, phi) = ((1.0 - z * z).max(0.0).sqrt(), k as f32 * 2.399_963 + twist);
        [s * phi.cos(), z, s * phi.sin()]
    }

    fn new(d: [f32; 3], eye: Option<[f32; 3]>, c: [f32; 3], k: f32, res: usize) -> Cam {
        let a = if d[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
        let r = unit(cross(a, d));
        Cam { eye, c, d, r, u: cross(d, r), k, half: res as f32 / 2.0 }
    }

    pub fn ortho(k: usize, n: usize, twist: f32, c: [f32; 3], radius: f32, res: usize) -> Cam {
        Cam::new(Cam::dir(k, n, twist), None, c, res as f32 / (2.0 * radius), res)
    }

    pub fn persp(k: usize, n: usize, twist: f32, dist: f32, c: [f32; 3], radius: f32, res: usize) -> Cam {
        let d = Cam::dir(k, n, twist).map(|x| -x);
        let eye = [c[0] - d[0] * dist * radius, c[1] - d[1] * dist * radius, c[2] - d[2] * dist * radius];
        Cam::new(d, Some(eye), c, res as f32 / 2.0 * (dist * dist - 1.0).max(1e-6).sqrt(), res)
    }

    pub fn project(&self, p: [f32; 3]) -> [f32; 3] {
        let o = self.eye.unwrap_or(self.c);
        let q = [p[0] - o[0], p[1] - o[1], p[2] - o[2]];
        let z = dot(q, self.d);
        match self.eye {
            None => [dot(q, self.r) * self.k + self.half, dot(q, self.u) * self.k + self.half, z],
            Some(_) => {
                let z = z.max(1e-6);
                [dot(q, self.r) / z * self.k + self.half, dot(q, self.u) / z * self.k + self.half, -1.0 / z]
            }
        }
    }
}

pub fn cams(c: [f32; 3], radius: f32, res: usize) -> Vec<Cam> {
    let ortho = (0..ORTHO).map(|k| Cam::ortho(k, ORTHO, 0.0, c, radius, res));
    ortho.chain(NEAR.iter().flat_map(|dist| (0..PER_NEAR).map(move |k| Cam::persp(k, PER_NEAR, 0.0, *dist, c, radius, res)))).collect()
}

fn scan(res: usize, proj: &[[f32; 3]], idx: &[u32], mut emit: impl FnMut(usize, u32, f32, f32, f32)) {
    let top = res as f32 - 0.5;
    for (t, tri) in idx.chunks_exact(3).enumerate() {
        let (a, b, c) = (proj[tri[0] as usize], proj[tri[1] as usize], proj[tri[2] as usize]);
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if !(area.abs() >= 1e-12 && area.is_finite()) {
            continue;
        }
        let lo = |k: usize| (a[k].min(b[k]).min(c[k]).max(0.0) - 0.5).ceil();
        let hi = |k: usize| (a[k].max(b[k]).max(c[k]).min(top) - 0.5).floor();
        let (x0, x1, y0, y1) = (lo(0), hi(0), lo(1), hi(1));
        if !(x1 >= x0 && y1 >= y0) {
            continue;
        }
        let inv = 1.0 / area;
        let (e1x, e1y, e2x, e2y) = ((c[1] - a[1]) * inv, (a[0] - c[0]) * inv, (a[1] - b[1]) * inv, (b[0] - a[0]) * inv);
        let (zb, zc) = (b[2] - a[2], c[2] - a[2]);
        for y in y0 as usize..=y1 as usize {
            let dy = y as f32 + 0.5 - a[1];
            for x in x0 as usize..=x1 as usize {
                let dx = x as f32 + 0.5 - a[0];
                let (l1, l2) = (dx * e1x + dy * e1y, dx * e2x + dy * e2y);
                if l1 < 0.0 || l2 < 0.0 || l1 + l2 > 1.0 {
                    continue;
                }
                emit(y * res + x, t as u32, l1, l2, a[2] + l1 * zb + l2 * zc);
            }
        }
    }
}

pub fn raster(res: usize, proj: &[[f32; 3]], idx: &[u32], out: &mut Vec<Hit>) {
    out.clear();
    out.resize(res * res, Hit { tri: u32::MAX, l1: 0.0, l2: 0.0, depth: f32::MAX });
    scan(res, proj, idx, |i, tri, l1, l2, depth| {
        if depth < out[i].depth {
            out[i] = Hit { tri, l1, l2, depth };
        }
    });
}

pub fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn unit(a: [f32; 3]) -> [f32; 3] {
    let l = dot(a, a).sqrt().max(1e-20);
    [a[0] / l, a[1] / l, a[2] / l]
}

pub fn sphere(positions: &[[f32; 3]]) -> ([f32; 3], f32) {
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for p in positions {
        (0..3).for_each(|k| (lo[k], hi[k]) = (lo[k].min(p[k]), hi[k].max(p[k])));
    }
    let d = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
    ([0.5 * (lo[0] + hi[0]), 0.5 * (lo[1] + hi[1]), 0.5 * (lo[2] + hi[2])], (0.5 * dot(d, d).sqrt()).max(1e-6))
}

pub fn visible(positions: &[[f32; 3]], indices: &[u32], remap: &[u32]) -> Vec<bool> {
    let (c, radius) = sphere(positions);
    visible_with(positions, indices, remap, &cams(c, radius, RES), RES, RING)
}

pub fn visible_with(positions: &[[f32; 3]], indices: &[u32], remap: &[u32], cams: &[Cam], res: usize, ring: usize) -> Vec<bool> {
    let mut seen = vec![false; indices.len() / 3];
    for ids in per_cam(cams, |_, cam| depth_ids(cam, res, positions, indices).1) {
        ids.iter().filter(|t| **t != u32::MAX).for_each(|t| seen[*t as usize] = true);
    }
    for _ in 0..ring {
        let mut near = vec![false; positions.len()];
        for (t, tri) in indices.chunks_exact(3).enumerate() {
            if seen[t] {
                tri.iter().for_each(|v| near[remap[*v as usize] as usize] = true);
            }
        }
        for (t, tri) in indices.chunks_exact(3).enumerate() {
            seen[t] |= tri.iter().any(|v| near[remap[*v as usize] as usize]);
        }
    }
    seen
}

fn depth_ids(cam: &Cam, res: usize, positions: &[[f32; 3]], indices: &[u32]) -> (Vec<[f32; 3]>, Vec<u32>) {
    let proj: Vec<[f32; 3]> = positions.iter().map(|p| cam.project(*p)).collect();
    let (mut depth, mut id) = (vec![f32::MAX; res * res], vec![u32::MAX; res * res]);
    scan(res, &proj, indices, |i, t, _, _, z| {
        if z < depth[i] {
            (depth[i], id[i]) = (z, t);
        }
    });
    (proj, id)
}

fn per_cam<T: Send>(cams: &[Cam], f: impl Fn(usize, &Cam) -> T + Sync) -> Vec<T> {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).clamp(1, 8);
    let (f, back) = (&f, engine_core_lane::is_back());
    let mut parts: Vec<Vec<(usize, T)>> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..threads).map(|w| s.spawn(move || {
            engine_core_lane::follow(back);
            cams.iter().enumerate().skip(w).step_by(threads).map(|(k, c)| (k, f(k, c))).collect()
        })).collect();
        handles.into_iter().map(|h| h.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect()
    });
    let mut all: Vec<(usize, T)> = parts.drain(..).flatten().collect();
    all.sort_by_key(|x| x.0);
    all.into_iter().map(|x| x.1).collect()
}

fn facing(proj: &[[f32; 3]], indices: &[u32], ids: &[u32]) -> Vec<u8> {
    ids.iter()
        .map(|t| {
            if *t == u32::MAX {
                return 0;
            }
            let k = *t as usize * 3;
            let (a, b, c) = (proj[indices[k] as usize], proj[indices[k + 1] as usize], proj[indices[k + 2] as usize]);
            if (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]) < 0.0 { 1 } else { 2 }
        })
        .collect()
}

pub struct Gate {
    cams: Vec<Cam>,
    front: Vec<Vec<u8>>,
}

const GATE_CAMS: (usize, usize) = (32, 16);

impl Gate {
    pub fn new(positions: &[[f32; 3]], base: &[u32]) -> Gate {
        let (c, radius) = sphere(positions);
        let ortho = (0..GATE_CAMS.0).map(|k| Cam::ortho(k, GATE_CAMS.0, 2.3, c, radius, RES));
        let cams: Vec<Cam> = ortho.chain((0..GATE_CAMS.1).map(|k| Cam::persp(k, GATE_CAMS.1, 3.1, 1.3, c, radius, RES))).collect();
        let front = per_cam(&cams, |_, cam| {
            let (proj, ids) = depth_ids(cam, RES, positions, base);
            facing(&proj, base, &ids)
        });
        Gate { cams, front }
    }

    pub fn back_ppm(&self, positions: &[[f32; 3]], level: &[u32]) -> f64 {
        let counts = per_cam(&self.cams, |k, cam| {
            let (proj, ids) = depth_ids(cam, RES, positions, level);
            let now = facing(&proj, level, &ids);
            self.front[k].iter().zip(&now).fold((0u64, 0u64), |(n, bad), (was, is)| {
                let both = *was != 0 && *is != 0;
                (n + both as u64, bad + (*was == 1 && *is == 2) as u64)
            })
        });
        let (n, bad) = counts.iter().fold((0u64, 0u64), |a, c| (a.0 + c.0, a.1 + c.1));
        bad as f64 * 1e6 / n.max(1) as f64
    }
}
