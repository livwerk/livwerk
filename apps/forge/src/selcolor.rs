use crate::color;
use crate::stage::Stage;
use engine_api::Value;
use engine_core_mesh::Mesh;

pub fn hsv(c: [f32; 3]) -> [f32; 3] {
    let (mx, mn) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
    let d = mx - mn;
    let h = if d <= 1e-6 {
        0.0
    } else if mx == c[0] {
        60.0 * ((c[1] - c[2]) / d).rem_euclid(6.0)
    } else if mx == c[1] {
        60.0 * ((c[2] - c[0]) / d + 2.0)
    } else {
        60.0 * ((c[0] - c[1]) / d + 4.0)
    };
    [h, if mx <= 1e-6 { 0.0 } else { d / mx }, mx]
}

pub fn tri_colors(st: &Stage, m: &Mesh) -> Vec<[f32; 3]> {
    let lut = color::lut();
    let mats: Vec<_> = m.mats.iter().map(|n| st.mat(n)).collect();
    let texs: Vec<_> = mats.iter().map(|x| x.base_tex.as_ref().and_then(|t| st.texs.get(t))).collect();
    const AT: [[f32; 3]; 4] = [[1.0 / 3.0, 1.0 / 3.0, 1.0 / 3.0], [2.0 / 3.0, 1.0 / 6.0, 1.0 / 6.0], [1.0 / 6.0, 2.0 / 3.0, 1.0 / 6.0], [1.0 / 6.0, 1.0 / 6.0, 2.0 / 3.0]];
    (0..m.nt()).map(|t| {
        let (tri, mi) = (m.tri(t), m.tri_mat[t] as usize);
        let base = mats.get(mi).map_or([1.0; 4], |x| x.base);
        let mut sum = [0f32; 3];
        for b in AT {
            let lin: [f32; 3] = match texs.get(mi).copied().flatten() {
                Some(tex) => {
                    let (u, v) = ((0..3).map(|k| m.uv[tri[k]][0] * b[k]).sum::<f32>(), (0..3).map(|k| m.uv[tri[k]][1] * b[k]).sum::<f32>());
                    let px = tex.at((u.rem_euclid(1.0) * tex.w as f32) as u32, (v.rem_euclid(1.0) * tex.h as f32) as u32);
                    core::array::from_fn(|k| if tex.srgb { lut[px[k] as usize] } else { px[k] as f32 / 255.0 })
                }
                None => core::array::from_fn(|k| (0..3).map(|i| m.col[tri[i]][k] as f32 / 255.0 * b[i]).sum::<f32>()),
            };
            for k in 0..3 {
                sum[k] += color::to_srgb(lin[k] * base[k]) * 0.25;
            }
        }
        sum
    }).collect()
}

fn range(v: &Value, key: &str, hi: f32) -> Result<Option<(f32, f32)>, String> {
    if v[key].is_null() {
        return Ok(None);
    }
    let r = v[key].as_array().filter(|r| r.len() == 2).ok_or_else(|| format!("color.{key} must be [min, max] (null = no limit)"))?;
    Ok(Some((r[0].as_f64().map_or(0.0, |x| x as f32), r[1].as_f64().map_or(hi, |x| x as f32))))
}

pub fn tris(st: &Stage, m: &Mesh, v: &Value) -> Result<Vec<bool>, String> {
    let o = v.as_object().ok_or("color must be {h?: [min, max], s?: [min, max], v?: [min, max]}")?;
    if let Some(k) = o.keys().find(|k| !["h", "s", "v"].contains(&k.as_str())) {
        return Err(format!("color does not know {k} (use h, s, v)"));
    }
    let (h, s, val) = (range(v, "h", 360.0)?, range(v, "s", 1.0)?, range(v, "v", 1.0)?);
    if h.is_none() && s.is_none() && val.is_none() {
        return Err("color needs at least one of h, s, v".into());
    }
    let inside = |r: Option<(f32, f32)>, x: f32| r.is_none_or(|(lo, hi)| x >= lo && x <= hi);
    Ok(tri_colors(st, m).into_iter().map(|c| {
        let x = hsv(c);
        let hue = h.is_none_or(|(lo, hi)| if lo <= hi { x[0] >= lo && x[0] <= hi } else { x[0] >= lo || x[0] <= hi });
        hue && inside(s, x[1]) && inside(val, x[2])
    }).collect())
}

pub fn palette(st: &Stage, m: &Mesh, pick: Option<&[bool]>, top: usize) -> Value {
    let cols = tri_colors(st, m);
    let mut bins: std::collections::BTreeMap<(u32, u32, u32), (f64, [f64; 3], usize)> = Default::default();
    let mut total = 0f64;
    for t in 0..m.nt() {
        if pick.is_some_and(|p| !p[t]) {
            continue;
        }
        let p = m.tri_pos(t);
        let area = engine_core_mesh::v::len(engine_core_mesh::v::cross(engine_core_mesh::v::sub(p[1], p[0]), engine_core_mesh::v::sub(p[2], p[0]))) as f64 * 0.5;
        let x = hsv(cols[t]);
        let (si, vi) = (((x[1] * 4.0) as u32).min(3), ((x[2] * 5.0) as u32).min(4));
        let hi = if x[1] < 0.08 { 12 } else { ((x[0] / 30.0) as u32).min(11) };
        let e = bins.entry((hi, si, vi)).or_insert((0.0, [0.0; 3], 0));
        e.0 += area;
        for k in 0..3 {
            e.1[k] += x[k] as f64 * area;
        }
        e.2 += 1;
        total += area;
    }
    let mut list: Vec<_> = bins.into_iter().collect();
    list.sort_by(|a, b| b.1.0.total_cmp(&a.1.0).then(a.0.cmp(&b.0)));
    let out: Vec<Value> = list.into_iter().take(top).map(|((hi, si, vi), (area, sum, n))| {
        let w = area.max(1e-30);
        let mut range = serde_json::json!({"s": [si as f32 * 0.25, (si + 1) as f32 * 0.25], "v": [vi as f32 * 0.2, (vi + 1) as f32 * 0.2]});
        if hi < 12 {
            range["h"] = serde_json::json!([hi * 30, (hi + 1) * 30]);
        }
        serde_json::json!({"share": area / total.max(1e-30), "tris": n, "h": sum[0] / w, "s": sum[1] / w, "v": sum[2] / w, "color": range})
    }).collect();
    serde_json::json!({"area": total, "colors": out})
}
