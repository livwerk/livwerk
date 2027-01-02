use crate::sampler::Smp;
use crate::trace::{Sample, Shot};
use engine_core_mesh::noise::{Rng, hash3};
use engine_core_mesh::v::*;

#[derive(Clone)]
pub struct Frame {
    pub w: u32,
    pub h: u32,
    pub rgb: Vec<V3>,
    pub alpha: Vec<f32>,
    pub albedo: Vec<V3>,
    pub normal: Vec<V3>,
    pub depth: Vec<f32>,
    pub id: Vec<u32>,
    pub spot: Vec<[u32; 2]>,
    pub pure: Vec<f32>,
}

pub fn render(shot: &Shot, w: u32, h: u32, spp: u32) -> Frame {
    render_ex(shot, w, h, spp, None).0
}

pub fn render_ex(shot: &Shot, w: u32, h: u32, spp: u32, adaptive: Option<(u32, f32)>) -> (Frame, u64) {
    let aspect = w as f32 / h as f32;
    let spp = spp.max(1);
    let row = |y: u32| -> Vec<(Sample, u32, f32)> {
        (0..w).map(|x| {
            let mut acc = Sample::default();
            let (mut s1, mut s2, mut n, mut same) = (0f32, 0f32, 0u32, 0u32);
            for k in 0..spp {
                let pcg = Rng::new(((hash3(x as i32, y as i32, k as i32, shot.seed) as u64) << 32) | hash3(k as i32, x as i32, y as i32, shot.seed ^ 0x9e37_79b9) as u64);
                let mut r = if shot.sobol { Smp::sobol(hash3(x as i32, y as i32, 0x50b0, shot.seed), k, pcg) } else { Smp::pcg(pcg) };
                let (jx, jy) = (r.f32(), r.f32());
                let s = shot.sample((x as f32 + jx) / w as f32 * 2.0 - 1.0, 1.0 - (y as f32 + jy) / h as f32 * 2.0, aspect, &mut r);
                acc.rgb = add(acc.rgb, s.rgb);
                acc.alpha += s.alpha;
                acc.albedo = add(acc.albedo, s.albedo);
                acc.normal = add(acc.normal, s.normal);
                if k == 0 {
                    (acc.depth, acc.id, acc.spot) = (s.depth, s.id, s.spot);
                }
                same += (s.id == acc.id) as u32;
                n = k + 1;
                if let Some((min, tol)) = adaptive {
                    let l = 0.2126 * s.rgb[0] + 0.7152 * s.rgb[1] + 0.0722 * s.rgb[2];
                    (s1, s2) = (s1 + l, s2 + l * l);
                    if n >= min && n % 8 == 0 {
                        let m = s1 / n as f32;
                        let se = engine_core_base::fm::sqrtf((s2 / n as f32 - m * m).max(0.0) / n as f32);
                        if se <= tol * m.max(0.05) {
                            break;
                        }
                    }
                }
            }
            let k = 1.0 / n as f32;
            (Sample { rgb: mul(acc.rgb, k), alpha: acc.alpha * k, albedo: mul(acc.albedo, k), normal: norm(acc.normal), depth: acc.depth, id: acc.id, spot: acc.spot }, n, same as f32 * k)
        }).collect()
    };
    let rows = crate::par::rows(h, shot.threads, &row);
    let mut f = Frame { w, h, rgb: Vec::new(), alpha: Vec::new(), albedo: Vec::new(), normal: Vec::new(), depth: Vec::new(), id: Vec::new(), spot: Vec::new(), pure: Vec::new() };
    let mut total = 0u64;
    for (s, n, pure) in rows.into_iter().flatten() {
        total += n as u64;
        f.rgb.push(s.rgb);
        f.alpha.push(s.alpha);
        f.albedo.push(s.albedo);
        f.normal.push(s.normal);
        f.depth.push(s.depth);
        f.id.push(s.id);
        f.spot.push(s.spot);
        f.pure.push(pure);
    }
    (f, total)
}

impl Frame {
    pub fn average(frames: Vec<Frame>) -> Option<Frame> {
        let n = frames.len() as f32;
        let mut it = frames.into_iter();
        let mut acc = it.next()?;
        for f in it {
            for k in 0..acc.rgb.len() {
                acc.rgb[k] = add(acc.rgb[k], f.rgb[k]);
                acc.alpha[k] += f.alpha[k];
                acc.albedo[k] = add(acc.albedo[k], f.albedo[k]);
                acc.pure[k] += if f.id[k] == acc.id[k] { f.pure[k] } else { 0.0 };
            }
        }
        if n > 1.0 {
            for k in 0..acc.rgb.len() {
                acc.rgb[k] = mul(acc.rgb[k], 1.0 / n);
                acc.alpha[k] /= n;
                acc.albedo[k] = mul(acc.albedo[k], 1.0 / n);
                acc.pure[k] /= n;
            }
        }
        Some(acc)
    }
}
