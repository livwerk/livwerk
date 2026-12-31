use crate::drift::{Land, Want, noise};
use crate::tnoise::sm;
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use std::collections::HashMap;

fn blur(src: &[f32], nx: usize, nz: usize, r: usize) -> Vec<f32> {
    let line = |get: &dyn Fn(usize) -> f32, n: usize| -> Vec<f32> {
        let (mut sum, mut many) = (vec![0f64; n + 1], vec![0u32; n + 1]);
        for i in 0..n {
            let v = get(i);
            (sum[i + 1], many[i + 1]) = if v.is_finite() { (sum[i] + v as f64, many[i] + 1) } else { (sum[i], many[i]) };
        }
        (0..n).map(|i| { let (a, b) = (i.saturating_sub(r), (i + r + 1).min(n)); if many[b] > many[a] { ((sum[b] - sum[a]) / (many[b] - many[a]) as f64) as f32 } else { f32::NEG_INFINITY } }).collect()
    };
    let wide = crate::par::rows(nz as u32, &|j| line(&|i| src[j as usize * nx + i], nx)).concat();
    let tall = crate::par::rows(nx as u32, &|i| line(&|j| wide[j * nx + i as usize], nz));
    crate::par::rows(nz as u32, &|j| (0..nx).map(|i| tall[i][j as usize]).collect::<Vec<f32>>()).concat()
}

pub(crate) fn lay(l: &Land, w: &Want) -> Mesh {
    let (nx, nz, c) = (l.nx, l.nz, l.c);
    let mut own: Vec<f32> = l.seats.iter().map(|s| if s.up < 0.0 { f32::NEG_INFINITY } else { s.y }).collect();
    let r = ((w.melt / c).round() as usize).max(1);
    let crown = blur(&blur(&crate::drift::sweep(&own, nx, nz, (r / 2).max(1), true), nx, nz, r), nx, nz, (r / 2).max(1));
    let shut = crate::drift::sweep(&crate::drift::sweep(&own, nx, nz, (r / 2).max(1), true), nx, nz, (r / 2).max(1), false);
    for k in 0..own.len() {
        if !own[k].is_finite() && shut[k].is_finite() && l.seats[k].up >= 0.0 {
            own[k] = crown[k] - w.depth * 1.6;
        }
    }
    let s = w.patch;
    let cloud = |p: [f32; 2]| {
        let bend = [0.35 * (noise(p[0] / s * 1.7, p[1] / s * 1.7, w.seed + 5) - 0.5), 0.35 * (noise(p[0] / s * 1.7, p[1] / s * 1.7, w.seed + 6) - 0.5)];
        let q = [p[0] / s + bend[0], p[1] / s + bend[1]];
        0.55 * noise(q[0], q[1], w.seed + 31) + 0.27 * noise(q[0] * 2.3, q[1] * 2.3, w.seed + 37) + 0.12 * noise(q[0] * 5.1, q[1] * 5.1, w.seed + 41) + 0.06 * noise(q[0] * 11.0, q[1] * 11.0, w.seed + 43)
    };
    let much: Vec<f32> = crate::par::rows(nz as u32, &|j| (0..nx).map(|i| if own[j as usize * nx + i].is_finite() { cloud(l.at(i, j as usize)) } else { -1.0 }).collect::<Vec<f32>>()).concat();
    let mut by: Vec<f32> = much.iter().copied().filter(|x| *x >= 0.0).step_by(7).collect();
    if by.is_empty() {
        return Mesh::new();
    }
    by.sort_by(f32::total_cmp);
    let line = by[(((1.0 - w.cover.clamp(0.0, 1.0)) * (by.len() - 1) as f32) as usize).min(by.len() - 1)];
    let top: Vec<f32> = crate::par::rows(nz as u32, &|j| (0..nx).map(|i| {
        let k = j as usize * nx + i;
        if !own[k].is_finite() || !crown[k].is_finite() {
            return f32::NEG_INFINITY;
        }
        let p = l.at(i, j as usize);
        let t = sm(line - 0.05, line + 0.055, much[k]);
        let rough = crate::drift::swell(p[0], p[1], 0.12, w.seed) - 0.5;
        let y = crown[k] - w.depth * 0.9 + w.depth * 1.9 * t + w.depth * w.lumps * 0.5 * rough * t;
        if l.press.is_empty() || t < 0.05 { y } else { y.min(l.squash(p[0], p[1]).max(crown[k] + 0.12 * w.depth)) }
    }).collect::<Vec<f32>>()).concat();
    crate::voice::lap("雪:化开");
    let over = |k: usize| if own[k].is_finite() && top[k].is_finite() { top[k] - own[k] } else { -1.0 };
    let mut m = Mesh::new();
    let mat = m.mat("default");
    let mut node = vec![u32::MAX; nx * nz];
    let mut cut: HashMap<(usize, bool), u32> = HashMap::new();
    for j in 0..nz - 1 {
        for i in 0..nx - 1 {
            let q = [j * nx + i, j * nx + i + 1, (j + 1) * nx + i + 1, (j + 1) * nx + i];
            let g = q.map(over);
            if g.iter().all(|x| *x <= 0.0) {
                continue;
            }
            let mut ring: Vec<u32> = Vec::new();
            for a in 0..4 {
                let b = (a + 1) % 4;
                if g[a] > 0.0 {
                    if node[q[a]] == u32::MAX {
                        let p = l.at(q[a] % nx, q[a] / nx);
                        node[q[a]] = m.push([p[0], top[q[a]], p[1]], Y, [p[0], p[1]], [255; 4]);
                    }
                    ring.push(node[q[a]]);
                }
                if (g[a] > 0.0) != (g[b] > 0.0) {
                    let key = (q[a].min(q[b]), q[a].abs_diff(q[b]) == 1);
                    ring.push(*cut.entry(key).or_insert_with(|| {
                        let (pa, pb) = (l.at(q[a] % nx, q[a] / nx), l.at(q[b] % nx, q[b] / nx));
                        let whole = own[q[a]].is_finite() && own[q[b]].is_finite();
                        let t = if whole { (g[a] / (g[a] - g[b])).clamp(0.02, 0.98) } else { 0.5 };
                        let y = if whole { own[q[a]] + (own[q[b]] - own[q[a]]) * t } else { (if own[q[a]].is_finite() { own[q[a]] } else { own[q[b]] }) - 0.002 };
                        let p = [pa[0] + (pb[0] - pa[0]) * t, pa[1] + (pb[1] - pa[1]) * t];
                        m.push([p[0], y, p[1]], Y, p, [255; 4])
                    }));
                }
            }
            for k in 1..ring.len() - 1 {
                m.push_tri(ring[0], ring[k + 1], ring[k], mat);
            }
        }
    }
    crate::voice::lap("雪:起网");
    let (mut pos, mut tris) = (m.pos.clone(), m.idx.as_chunks::<3>().0.to_vec());
    crate::decim_wide::thin(&mut pos, &mut tris, (w.depth * 0.02).max(c * 0.05));
    crate::voice::lap("雪:减面");
    let mut out = crate::unwrap::from_positions(&pos, &tris, "default", 180.0);
    out.uv = out.pos.iter().map(|p| [p[0], p[2]]).collect();
    let (x0, z0) = (l.at(0, 0)[0], l.at(0, 0)[1]);
    out.col = out.pos.iter().map(|p| {
        let k = (((p[2] - z0) / c).round().max(0.0) as usize).min(nz - 1) * nx + (((p[0] - x0) / c).round().max(0.0) as usize).min(nx - 1);
        let thick = if own[k].is_finite() { p[1] - own[k] } else { 0.0 };
        let (a, wet) = (sm(0.0, w.depth * 0.42, thick), sm(w.depth * 0.7, 0.0, thick));
        [255.0 - 46.0 * wet, 255.0 - 34.0 * wet, 255.0 - 22.0 * wet, 60.0 + 195.0 * a].map(|x| x as u8)
    }).collect();
    crate::voice::lap("雪:薄边");
    out
}
