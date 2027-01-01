pub(crate) mod backs;

use crate::cam;
use crate::color;
use crate::ray::Bvh;
use crate::scene::RScene;
use crate::stage::Tex;
use crate::view::{self, Mode};
use engine_api::ApiError;
use engine_core_mesh::noise::Rng;
use engine_core_mesh::v::*;

#[derive(Clone, Copy, Debug, Default)]
pub struct Dist {
    pub mean: f32,
    pub p95: f32,
    pub max: f32,
}

pub fn deviation(a: &[[V3; 3]], b: &Bvh, samples: usize) -> Dist {
    let areas: Vec<f64> = a.iter().map(|t| 0.5 * len(cross(sub(t[1], t[0]), sub(t[2], t[0]))) as f64).collect();
    let total: f64 = areas.iter().sum();
    if total <= 0.0 || b.is_empty() || samples == 0 {
        return Dist::default();
    }
    let (lo, hi) = a.iter().flatten().fold(([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]), |(l, h), p| (vmin(l, *p), vmax(h, *p)));
    let reach = len(sub(hi, lo)) * 2.0 + 1.0;
    let mut pts: Vec<V3> = Vec::with_capacity(samples);
    let (mut t, mut acc) = (0usize, areas[0]);
    let mut rng = Rng::new(0x5eed);
    for k in 0..samples {
        let want = (k as f64 + 0.5) / samples as f64 * total;
        while acc < want && t + 1 < a.len() {
            t += 1;
            acc += areas[t];
        }
        let (mut u, mut v) = (rng.f32(), rng.f32());
        if u + v > 1.0 {
            (u, v) = (1.0 - u, 1.0 - v);
        }
        pts.push(add(add(mul(a[t][0], 1.0 - u - v), mul(a[t][1], u)), mul(a[t][2], v)));
    }
    let mut d: Vec<f32> = crate::par::rows(pts.len() as u32, &|i| b.nearest(pts[i as usize], reach).map(|x| x.2.sqrt()).unwrap_or(reach));
    d.sort_by(|x, y| x.total_cmp(y));
    Dist { mean: (d.iter().map(|x| *x as f64).sum::<f64>() / d.len() as f64) as f32, p95: d[(d.len() * 95 / 100).min(d.len() - 1)], max: d[d.len() - 1] }
}

pub fn image_diff(a: &[V3], b: &[V3]) -> (f32, f32) {
    let (mut abs, mut sq) = (0f64, 0f64);
    for (x, y) in a.iter().zip(b) {
        for k in 0..3 {
            let d = (color::to_srgb(x[k]) - color::to_srgb(y[k])) as f64;
            abs += d.abs();
            sq += d * d;
        }
    }
    let n = (a.len() * 3).max(1) as f64;
    let mse = sq / n;
    ((abs / n) as f32, if mse > 0.0 { (10.0 * engine_core_base::fm::log(1.0 / mse) / engine_core_base::fm::log(10.0)) as f32 } else { 99.0 })
}

pub struct Compare {
    pub views: Vec<(f32, f32)>,
    pub sheet: Tex,
}

pub fn backface_share(sc: &RScene, views: &[String], cell: u32, frame: (V3, V3)) -> Result<f32, ApiError> {
    let far = len(sub(sc.hi, sc.lo)) * 20.0 + 1000.0;
    let (mut hit, mut back) = (0u64, 0u64);
    for v in views {
        let c = cam::named(v, frame.0, frame.1, 1.0)?;
        let rows = crate::par::rows(cell, &|y| {
            let (mut h, mut b) = (0u64, 0u64);
            for x in 0..cell {
                let (o, d) = c.ray((x as f32 + 0.5) / cell as f32 * 2.0 - 1.0, 1.0 - (y as f32 + 0.5) / cell as f32 * 2.0, 1.0);
                if let Some(hh) = sc.bvh.closest(o, d, 1e-4, far, &mut |t, u, v, _| sc.solid_at(t, u, v)) {
                    let s = sc.surf(&hh);
                    h += 1;
                    if !sc.mat_of(&s).two_sided && dot(s.ng, d) > 0.0 {
                        b += 1;
                    }
                }
            }
            (h, b)
        });
        for (h, b) in rows {
            hit += h;
            back += b;
        }
    }
    Ok(if hit == 0 { 0.0 } else { back as f32 / hit as f32 })
}

pub fn flipped(sc: &RScene, ids: &[String], cell: u32) -> Result<Vec<(String, f32)>, ApiError> {
    let far = len(sub(sc.hi, sc.lo)) * 20.0 + 1000.0;
    let mut sum = vec![(0u32, 0u32); ids.len()];
    for v in ["iso", "iso2", "front", "right", "top"] {
        let c = cam::named(v, sc.lo, sc.hi, 1.0)?;
        let rows = crate::par::rows(cell, &|y| {
            let mut n = vec![(0u32, 0u32); ids.len()];
            for x in 0..cell {
                let (o, d) = sample_ray(&c, x, y, cell);
                if let Some((obj, back)) = face(sc, o, d, far) {
                    let e = &mut n[obj as usize];
                    *e = (e.0 + 1, e.1 + back as u32);
                }
            }
            n
        });
        rows.iter().flat_map(|r| r.iter().enumerate()).for_each(|(k, n)| sum[k] = (sum[k].0 + n.0, sum[k].1 + n.1));
    }
    Ok(flagged(ids, sum))
}

fn sample_ray(c: &cam::Cam, x: u32, y: u32, cell: u32) -> (V3, V3) {
    c.ray((x as f32 + 0.5) / cell as f32 * 2.0 - 1.0, 1.0 - (y as f32 + 0.5) / cell as f32 * 2.0, 1.0)
}

fn face(sc: &RScene, o: V3, d: V3, far: f32) -> Option<(u32, bool)> {
    let h = sc.bvh.closest(o, d, 1e-4, far, &mut |t, u, v, _| sc.solid_at(t, u, v))?;
    let s = sc.surf(&h);
    Some((sc.obj_at(h.tri), !sc.mat_of(&s).two_sided && dot(s.ng, d) > 0.0))
}

fn flagged(ids: &[String], sum: Vec<(u32, u32)>) -> Vec<(String, f32)> {
    ids.iter().zip(sum).filter(|(_, n)| n.1 >= 12 && n.1 * 4 > n.0).map(|(i, n)| (i.clone(), n.1 as f32 / n.0 as f32)).collect()
}

pub fn compare(a: &RScene, b: &RScene, views: &[String], cell: u32, aa: u32) -> Result<Compare, ApiError> {
    let gap = 2;
    let cols = views.len().max(1) as u32;
    let mut sheet = Tex::new(cols * cell + (cols - 1) * gap, 3 * cell + 2 * gap, true);
    sheet.px.fill(255);
    let mut out = Vec::new();
    for (k, v) in views.iter().enumerate() {
        let c = cam::named(v, a.lo, a.hi, 1.0)?;
        let (pa, pb) = (view::render(a, &c, cell, cell, aa, Mode::Shaded), view::render(b, &c, cell, cell, aa, Mode::Shaded));
        out.push(image_diff(&pa, &pb));
        let ox = k as u32 * (cell + gap);
        for y in 0..cell {
            for x in 0..cell {
                let i = (y * cell + x) as usize;
                let put = |s: &mut Tex, row: u32, c: V3| s.put(ox + x, row * (cell + gap) + y, [color::to_byte(c[0]), color::to_byte(c[1]), color::to_byte(c[2]), 255]);
                put(&mut sheet, 0, pa[i]);
                put(&mut sheet, 1, pb[i]);
                let d: V3 = core::array::from_fn(|j| {
                    let e = (color::to_srgb(pa[i][j]) - color::to_srgb(pb[i][j])).abs() * 4.0;
                    e.min(1.0)
                });
                sheet.put(ox + x, 2 * (cell + gap) + y, [(d[0] * 255.0) as u8, (d[1] * 255.0) as u8, (d[2] * 255.0) as u8, 255]);
            }
        }
    }
    Ok(Compare { views: out, sheet })
}
