use crate::quant::Src;
use crate::split::Tri;
use engine_assets::img::Rgba;
use engine_assets::lod_vis::{Cam, Hit, raster, sphere};
use glam::Vec3;

const VIEWS: usize = 16;
const SKIP: usize = 5;
const FINE: usize = 2;
const MOST: usize = 1400;
const BLOCK: usize = 8;
const LIGHTS: usize = 3;
const NONE: f32 = -1.0;

pub struct Skin<'a> {
    pub tex: &'a [Rgba],
    pub tint: [f32; 3],
    pub gloss: f32,
}

pub struct Eye {
    cams: Vec<Cam>,
    away: Vec<Vec3>,
    size: usize,
}

pub type Shots = Vec<Vec<[f32; LIGHTS]>>;

fn suns() -> [Vec3; LIGHTS] {
    [0.6f32, 2.7, 4.8].map(|a| Vec3::new(a.cos() * 0.9, 0.43, a.sin() * 0.9).normalize())
}

fn dir(k: usize) -> Vec3 {
    let z = 1.0 - (2 * k + 1) as f32 / VIEWS as f32;
    let (s, phi) = ((1.0 - z * z).max(0.0).sqrt(), k as f32 * 2.399_963 + 0.7);
    Vec3::new(s * phi.cos(), z, s * phi.sin())
}

impl Eye {
    pub fn new(src: &Src, dense: f32) -> Eye {
        let (c, r) = sphere(&src.pos);
        let cells = ((2.0 * r * dense).ceil() as usize).clamp(BLOCK * 2, MOST / FINE).next_multiple_of(BLOCK);
        let size = cells * FINE;
        Eye { cams: (SKIP..VIEWS).map(|k| Cam::ortho(k, VIEWS, 0.7, c, r, size)).collect(), away: (SKIP..VIEWS).map(dir).collect(), size }
    }

    pub fn spots(src: &Src, dense: f32) -> Vec<Eye> {
        const CELLS: usize = 256;
        const SPOTS: usize = 8;
        let (_, r) = sphere(&src.pos);
        if 2.0 * r * dense <= CELLS as f32 {
            let mut e = Eye::new(src, dense);
            let pick = |k: &usize| k % 2 == 0;
            e.cams = e.cams.into_iter().enumerate().filter(|x| pick(&x.0)).map(|x| x.1).collect();
            e.away = e.away.into_iter().enumerate().filter(|x| pick(&x.0)).map(|x| x.1).collect();
            return vec![e];
        }
        let size = CELLS * FINE;
        let corner = |t: &Tri| t.map(|i| Vec3::from(src.pos[i as usize]));
        let areas: Vec<f32> = src.levels[0].iter().map(|t| { let [a, b, c] = corner(t); (b - a).cross(c - a).length() }).collect();
        let mean = areas.iter().map(|a| *a as f64).sum::<f64>() / areas.len().max(1) as f64;
        let step = mean * areas.len() as f64 * 2.0 / SPOTS as f64;
        let (mut left, mut out) = (step * 0.37, Vec::new());
        for (t, a) in src.levels[0].iter().zip(&areas) {
            left -= *a as f64 + mean;
            while left <= 0.0 && out.len() < SPOTS {
                let [a, b, c] = corner(t);
                let views: Vec<usize> = (SKIP..VIEWS).skip(out.len() % 4).step_by(4).collect();
                out.push(Eye { cams: views.iter().map(|k| Cam::ortho(*k, VIEWS, 0.7, ((a + b + c) / 3.0).to_array(), CELLS as f32 * 0.5 / dense, size)).collect(), away: views.into_iter().map(dir).collect(), size });
                left += step;
            }
        }
        out
    }

    pub fn see(&self, src: &Src, skin: &Skin, tris: &[Tri]) -> Shots {
        let suns = suns();
        let flat: Vec<u32> = tris.iter().flatten().copied().collect();
        let size = skin.tex.first().map_or([1.0; 2], |t| [t.width as f32, t.height as f32]);
        let mut hits: Vec<Hit> = Vec::new();
        self.cams.iter().zip(&self.away).map(|(cam, away)| {
            let proj: Vec<[f32; 3]> = src.pos.iter().map(|p| cam.project(*p)).collect();
            raster(self.size, &proj, &flat, &mut hits);
            let mips: Vec<usize> = tris.iter().map(|t| {
                let [a, b, c] = t.map(|i| (proj[i as usize], src.uv[i as usize]));
                let px = ((b.0[0] - a.0[0]) * (c.0[1] - a.0[1]) - (b.0[1] - a.0[1]) * (c.0[0] - a.0[0])).abs();
                let tx = ((b.1[0] - a.1[0]) * (c.1[1] - a.1[1]) - (b.1[1] - a.1[1]) * (c.1[0] - a.1[0])).abs() * size[0] * size[1];
                ((tx / px.max(1e-9)).max(1.0).log2() * 0.5).round() as usize
            }).collect();
            let half = self.size / FINE;
            let mut out = vec![[0.0f32; LIGHTS]; half * half];
            let mut full = vec![0u8; half * half];
            for (i, h) in hits.iter().enumerate().filter(|h| h.1.tri != u32::MAX) {
                let t = tris[h.tri as usize].map(|v| v as usize);
                let w = [1.0 - h.l1 - h.l2, h.l1, h.l2];
                let mut n = Vec3::ZERO;
                let (mut uv, mut col) = ([0.0f32; 2], [0.0f32; 3]);
                for (v, w) in t.iter().zip(w) {
                    n += Vec3::from(src.nrm[*v]) * w;
                    (0..2).for_each(|k| uv[k] += src.uv[*v][k] * w);
                    (0..3).for_each(|k| col[k] += src.color[*v][k] as f32 / 255.0 * w);
                }
                let n = n.normalize_or_zero();
                let n = if n.dot(*away) > 0.0 { -n } else { n };
                let base = texel(skin.tex, mips[h.tri as usize], uv);
                let body = [0.3, 0.59, 0.11].iter().enumerate().map(|(k, w)| w * base[k] * col[k] * skin.tint[k]).sum::<f32>();
                let back = *away - n * 2.0 * away.dot(n);
                let sky = skin.gloss * (0.08 + 0.92 * ((back.y + 0.12) / 0.24).clamp(0.0, 1.0));
                let body = body * (1.0 - skin.gloss * 0.6);
                let at = i / self.size / FINE * half + i % self.size / FINE;
                full[at] += 1;
                (0..LIGHTS).for_each(|l| out[at][l] += sky + body * (0.3 + 0.1 * n.y + 1.1 * n.dot(suns[l]).max(0.0)));
            }
            let share = (FINE * FINE) as f32;
            out.iter_mut().zip(&full).for_each(|(o, n)| {
                let bare = (share - *n as f32) * 0.45;
                *o = if *n == 0 { [NONE; LIGHTS] } else { o.map(|x| ((x + bare) / share).max(0.0).sqrt() * 255.0) };
            });
            out
        }).collect()
    }

    pub fn gap(&self, a: &Shots, b: &Shots) -> f32 {
        self.gaps(a, b).0
    }

    pub fn gaps(&self, a: &Shots, b: &Shots) -> (f32, f32) {
        let half = self.size / FINE;
        let sky = 0.45f32.sqrt() * 255.0;
        let (mut sum, mut n, mut all) = (0.0f64, 0u32, Vec::new());
        for (a, b) in a.iter().zip(b) {
            for y in (0..half).step_by(BLOCK) {
                for x in (0..half).step_by(BLOCK) {
                    let (mut d, mut seen) = (0.0f32, 0u32);
                    for j in y..y + BLOCK {
                        for i in x..x + BLOCK {
                            let (p, q) = (a[j * half + i], b[j * half + i]);
                            if p[0] == NONE && q[0] == NONE {
                                continue;
                            }
                            seen += 1;
                            d += (0..LIGHTS).map(|l| ((if p[l] == NONE { sky } else { p[l] }) - (if q[l] == NONE { sky } else { q[l] })).abs()).sum::<f32>();
                        }
                    }
                    if seen > 0 {
                        let e = d / (BLOCK * BLOCK * LIGHTS) as f32;
                        all.push(e);
                        sum += (e * e) as f64;
                        n += 1;
                    }
                }
            }
        }
        all.sort_by(f32::total_cmp);
        ((sum / n.max(1) as f64).sqrt() as f32, all.get(all.len() * 985 / 1000).copied().unwrap_or(0.0))
    }
}

fn texel(tex: &[Rgba], mip: usize, uv: [f32; 2]) -> [f32; 3] {
    let Some(t) = tex.get(mip.min(tex.len().saturating_sub(1))) else { return [0.5; 3] };
    let at = |x: f32, n: u32| ((x - x.floor()) * n as f32) as usize % n as usize;
    let i = (at(uv[1], t.height) * t.width as usize + at(uv[0], t.width)) * 4;
    [0, 1, 2].map(|k| {
        let c = t.data[i + k] as f32 / 255.0;
        c * c
    })
}
