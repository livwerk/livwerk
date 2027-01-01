use crate::args;
use crate::bake::{dilate, raster_with};
use crate::color::to_byte;
use crate::stage::{Stage, Tex};
use crate::stock_wood::{ACROSS, Grain};
use engine_api::{ApiError, Value, json};
use engine_core_base::fm;
use engine_core_mesh::Mesh;
use engine_core_mesh::chan::Attr;
use engine_core_mesh::v::*;
use std::sync::Arc;

const Q: &str = "_STOCK";
const TAPS: usize = 4;

fn hyp(a: f32, b: f32) -> f32 {
    fm::sqrtf(a * a + b * b)
}

pub fn bake(st: &mut Stage, a: &Value) -> Result<Value, ApiError> {
    let (dense, most, room) = (args::f(a, "px", 900.0).max(16.0), args::u(a, "most", 4096).clamp(128, 8192), args::f(a, "room", 40e6).max(65536.0));
    let hewn = |st: &Stage, m: &Mesh| -> Vec<(u16, String)> { m.mats.iter().enumerate().filter(|(_, n)| st.mats.get(n).is_some_and(|x| x.params.get("stock.on") == Some(&vec![1.0]))).map(|(i, n)| (i as u16, n.clone())).collect() };
    let ids = args::strs(a, "ids");
    if ids.is_empty() {
        return Ok(json!({"raw": st.objs.iter().filter(|(_, o)| !o.mesh.uv2.is_empty() && !hewn(st, &o.mesh).is_empty()).map(|(k, _)| k.clone()).collect::<Vec<_>>()}));
    }
    let (mut told, mut jobs, mut all) = (Vec::new(), Vec::new(), 0f32);
    for id in ids {
        let o = st.obj(&id)?;
        let list = hewn(st, &o.mesh);
        if list.is_empty() || o.mesh.uv2.is_empty() {
            continue;
        }
        let area: f32 = (0..o.mesh.nt()).filter(|t| list.iter().any(|x| x.0 == o.mesh.tri_mat[*t])).map(|t| len(o.mesh.face_normal(t)) * 0.5).sum::<f32>() * o.xf.det().abs().cbrt().powi(2) / 0.62;
        all += area;
        jobs.push((id, list, area));
    }
    let dense = dense.min(fm::sqrtf(room / all.max(1e-6)));
    let near: Vec<f32> = jobs.iter().map(|(id, _, _)| {
        let (lo, hi) = st.objs.get(id).map_or(([0.0; 3], [0.0; 3]), |o| o.bounds());
        a["eyes"].as_array().into_iter().flatten().map(|e| {
            let e: Vec<f32> = e.as_array().into_iter().flatten().filter_map(|x| x.as_f64().map(|x| x as f32)).collect();
            if e.len() < 7 { return 0.0; }
            let d = [0, 1, 2].map(|k| (lo[k] - e[k]).max(e[k] - hi[k]).max(0.0));
            let mid = sub(mul(add(lo, hi), 0.5), [e[0], e[1], e[2]]);
            if dot(mid, [e[4], e[5], e[6]]) < -dist(lo, hi) { 0.0 } else { e[3] * 1.15 / len(d).max(0.02) }
        }).fold(dense, f32::max).min((dense * 5.0).max(900.0))
    }).collect();
    let want: f32 = jobs.iter().zip(&near).map(|(j, d)| j.2 * d * d).sum();
    let fit = fm::sqrtf((room * 1.5 / want.max(1.0)).min(1.0));
    for ((id, list, area), own) in jobs.into_iter().zip(near) {
        let dense = (own * fit).max(dense);
        let (mut m, xf) = { let o = st.obj(&id)?; (o.mesh.clone(), o.xf) };
        let size = ((fm::sqrtf(area) * dense) as u32).next_multiple_of(64).clamp(128, most);
        m.attrs.retain(|x| x.name != Q);
        let vals = (0..m.nv()).map(|i| [m.uv[i][0], m.uv2[i][1], m.uv2[i][0], m.uv[i][1]]).collect();
        m.attrs.push(Attr { name: Q.into(), dim: 4, dir: false, vals });
        m.uv2 = Vec::new();
        let done = crate::fastuv::atlas(&m, true, size, 4, 60.0);
        let mut m = done.mesh;
        let at = m.attr(Q).ok_or_else(|| ApiError::new("internal", "Stock coordinates are missing"))?;
        let vals = m.attrs[at].vals.clone();
        for (slot, name) in &list {
            let (g, mat) = (Grain::of(st, name)?, st.mat(name));
            let n = size as usize;
            let cells = raster_with(&m, &m.uv, size, &|t| m.tri_mat[t] == *slot);
            let rows = crate::par::rows(size, &|y| (0..n).map(|x| {
                let c = cells[y as usize * n + x]?;
                let t = m.tri(c.tri as usize);
                let (p, uv) = (t.map(|i| xf.point(m.pos[i])), t.map(|i| m.uv[i]));
                let (d1, d2) = ([uv[1][0] - uv[0][0], uv[1][1] - uv[0][1]], [uv[2][0] - uv[0][0], uv[2][1] - uv[0][1]]);
                let det = d1[0] * d2[1] - d1[1] * d2[0];
                if det.abs() < 1e-14 {
                    return None;
                }
                let step = 1.0 / n as f32;
                let turn = |du: f32, dv: f32| [(du * d2[1] - dv * d2[0]) / det, (dv * d1[0] - du * d1[1]) / det];
                let (sx, sy) = (turn(step, 0.0), turn(0.0, step));
                let q = t.map(|i| vals[i]);
                let slope = |s: [f32; 2]| [0, 1, 2, 3].map(|k| (q[1][k] - q[0][k]) * s[0] + (q[2][k] - q[0][k]) * s[1]);
                let side = |s: [f32; 2]| len(add(mul(sub(p[1], p[0]), s[0]), mul(sub(p[2], p[0]), s[1]))).max(1e-7);
                let (o, dx, dy) = (slope([c.u, c.v]), slope(sx), slope(sy));
                let at = [0, 1, 2, 3].map(|k| q[0][k] + o[k]);
                let real = |d: [f32; 4]| [d[0] * ACROSS, d[1], d[2]];
                let nq = norm_or(cross(real(slope([1.0, 0.0])), real(slope([0.0, 1.0]))), Z);
                let (a, b) = (hyp(real(dx)[0], dx[1]), hyp(real(dy)[0], dy[1]));
                let (main, less, (a, b)) = if a >= b { (dx, dy, (a, b)) } else { (dy, dx, (b, a)) };
                let even = b > a * 0.5;
                let foot = if even { a * 0.5 } else { (a * 0.25).max(b) };
                let r = { let v = [at[0] * ACROSS, at[1]]; let l = hyp(v[0], v[1]).max(1e-4); hyp((real(dx)[0] * v[0] + dx[1] * v[1]) / l, (real(dy)[0] * v[0] + dy[1] * v[1]) / l) };
                let level = |m: f32| (fm::logf((m / 1e-4).max(1.0)) * 1.442_695 + 0.5) as usize;
                let bend = g.bend(at, nq);
                let (mut col, mut rough, mut high) = ([0f32; 3], 0f32, 0f32);
                for k in 0..TAPS {
                    let (i, j) = if even { ((k % 2) as f32 * 0.5 - 0.25, (k / 2) as f32 * 0.5 - 0.25) } else { ((k as f32 + 0.5) / TAPS as f32 - 0.5, 0.0) };
                    let s = g.read([0, 1, 2, 3].map(|c| at[c] + main[c] * i + less[c] * j), &bend, [level(r * 0.25), level(foot)], foot);
                    (col, rough, high) = (add(col, s.color), rough + s.rough, high + s.height);
                }
                let k = 1.0 / TAPS as f32;
                Some((mul(col, k), rough * k, high * k, [side(sx), side(sy)]))
            }).collect::<Vec<_>>());
            let rows: Vec<_> = rows.into_iter().flatten().collect();
            let lift = |i: usize, up: Option<usize>, down: Option<usize>| {
                let read = |j: Option<usize>| j.and_then(|j| rows.get(j)).and_then(|x| x.as_ref()).map(|x| x.2);
                let here = rows[i].as_ref().map_or(0.0, |x| x.2);
                let (a, b) = (read(up), read(down));
                (a.unwrap_or(here) - b.unwrap_or(here)) / (a.is_some() as u8 + b.is_some() as u8).max(1) as f32
            };
            let mut out = [Tex::new(size, size, true), Tex::new(size, size, false), Tex::new(size, size, false)];
            let mut cov = vec![false; n * n];
            let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            for (i, s) in rows.iter().enumerate() {
                let Some((c, r, _, wide)) = s else { continue };
                let (c, r, x) = (*c, *r, i % n);
                let e = norm([-lift(i, (x + 1 < n).then_some(i + 1), (x > 0).then(|| i - 1)) / wide[0], lift(i, Some(i + n), i.checked_sub(n)) / wide[1], 1.0]);
                cov[i] = true;
                out[0].px[i * 4..i * 4 + 4].copy_from_slice(&[to_byte(c[0]), to_byte(c[1]), to_byte(c[2]), 255]);
                out[1].px[i * 4..i * 4 + 4].copy_from_slice(&[b(e[0] * 0.5 + 0.5), b(e[1] * 0.5 + 0.5), b(e[2] * 0.5 + 0.5), 255]);
                out[2].px[i * 4..i * 4 + 4].copy_from_slice(&[b(r), 128, 255, 0]);
            }
            out.iter_mut().for_each(|t| dilate(t, &mut cov.clone(), 4));
            let new = format!("{id}·{name}");
            let mut mt = mat;
            mt.params.retain(|k, _| !k.starts_with("stock."));
            (mt.base_tex, mt.normal_tex, mt.data_tex) = (Some(format!("{new}.base")), Some(format!("{new}.normal")), Some(format!("{new}.data")));
            for k in ["surf.rough_map", "surf.normal"] {
                mt.put(k, 1.0);
            }
            for (t, k) in out.into_iter().zip(["base", "normal", "data"]) {
                st.texs.insert(format!("{new}.{k}"), Arc::new(t));
            }
            st.mats.insert(new.clone(), mt);
            m.mats[*slot as usize] = new;
        }
        m.attrs.retain(|x| x.name != Q);
        told.push(json!({"id": id, "size": size, "px_per_m": done.density}));
        st.obj_mut(&id)?.mesh = m;
    }
    Ok(json!({"done": told}))
}
