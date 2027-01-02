use crate::land::{Plan, Shape, colors, crag, facing, plunge, raise, wash};
use crate::{args, cmd_mesh};
use engine_api::{ApiError, Registry, Value, json};
use engine_core_mesh::{Mesh, v::*};

fn plan(a: &Value) -> Result<Plan, ApiError> {
    let shape = match args::s(a, "shape", "hills") {
        "hills" => Shape::Hills,
        "island" => Shape::Island,
        "valley" => Shape::Valley,
        "cliffs" => Shape::Cliffs,
        _ => return Err(args::bad("shape", "must be hills, island, valley or cliffs", &a["shape"])),
    };
    Ok(Plan {
        n: args::u(a, "cells", 256).clamp(16, 1024) as usize + 1, size: args::f(a, "size", 200.0).max(1.0), seed: args::u(a, "seed", 1), height: args::f(a, "height", 24.0), shape,
        sea: args::f(a, "sea", 0.0), erode: args::f(a, "erode", 0.5).clamp(0.0, 3.0), rough: args::f(a, "rough", 0.45).clamp(0.0, 1.0),
    })
}

pub fn register(reg: &mut Registry) {
    cmd_mesh::placed(reg.command("mesh.land", "地形:起伏、水流侵蚀、按坡度和高度上色(岩石、草、沙、雪)。hold 是一串 [x, z, 半径, 过渡宽度, 高度],把那一块垫平;不写高度就取那一块偏高的一侧", |ctx, a| {
        let p = plan(a)?;
        let mut h = raise(&p);
        let laid = if p.erode > 0.0 { wash(&mut h, &p) } else { vec![0.0; h.len()] };
        plunge(&mut h, &p);
        let (n, step, half) = (p.n, p.size / (p.n - 1) as f32, p.size * 0.5);
        let at = |i: usize| [(i % n) as f32 * step - half, (i / n) as f32 * step - half];
        for k in a["hold"].as_array().into_iter().flatten() {
            let v: Vec<f32> = k.as_array().into_iter().flatten().filter_map(|x| x.as_f64().map(|x| x as f32)).collect();
            let (x, z, r, soft, y) = match v[..] {
                [x, z, r, soft] => {
                    let mut near: Vec<f32> = h.iter().enumerate().filter(|(i, _)| { let q = at(*i); (q[0] - x).powi(2) + (q[1] - z).powi(2) <= r * r }).map(|(_, y)| *y).collect();
                    near.sort_by(f32::total_cmp);
                    (x, z, r, soft, near.get(near.len() * 3 / 4).copied().unwrap_or(p.sea))
                }
                [x, z, r, soft, y] => (x, z, r, soft, y),
                _ => return Err(args::bad("hold", "needs [x, z, radius, blend, height] entries; leave the height out to keep the local one", k)),
            };
            for (i, y0) in h.iter_mut().enumerate() {
                let q = at(i);
                let d = ((q[0] - x).powi(2) + (q[1] - z).powi(2)).sqrt();
                let t = ((r + soft.max(0.01) - d) / soft.max(0.01)).clamp(0.0, 1.0);
                *y0 += (y - *y0) * t * t * (3.0 - 2.0 * t);
            }
        }
        let flat: Vec<V3> = (0..n * n).map(|i| [at(i)[0], h[i], at(i)[1]]).collect();
        let pos = crag(&flat, &facing(&flat, n), &p);
        let nrm = facing(&pos, n);
        let tint = |k: &str, d: V3| -> Result<V3, ApiError> { if a[k].is_null() { Ok(d) } else { args::color(a, k, [d[0], d[1], d[2], 1.0]).map(|c| [c[0], c[1], c[2]]) } };
        let col = colors(&h, &laid, &nrm, &p, &[tint("grass", [0.1, 0.15, 0.035])?, tint("rock", [0.2, 0.18, 0.16])?, tint("sand", [0.5, 0.4, 0.25])?, [0.82, 0.86, 0.9]], args::f(a, "snow", 1e6));
        let mut m = Mesh::new();
        let mat = m.mat(args::s(a, "mat", "default"));
        for i in 0..n * n {
            m.push(pos[i], nrm[i], [pos[i][0] / 4.0, pos[i][2] / 4.0], col[i]);
        }
        for z in 0..n - 1 {
            for x in 0..n - 1 {
                let i = (z * n + x) as u32;
                let (b, c, d) = (i + 1, i + n as u32, i + n as u32 + 1);
                if len(sub(pos[i as usize], pos[d as usize])) < len(sub(pos[b as usize], pos[c as usize])) {
                    m.push_tri(i, c, d, mat);
                    m.push_tri(i, d, b, mat);
                } else {
                    m.push_tri(i, c, b, mat);
                    m.push_tri(b, c, d, mat);
                }
            }
        }
        cmd_mesh::add(ctx, a, m)?;
        Ok(json!({"n": n, "step": step, "level": h.iter().map(|y| (y * 1000.0).round() / 1000.0).collect::<Vec<_>>()}))
    })).inner().open();
}
