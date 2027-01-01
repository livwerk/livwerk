use crate::args;
use crate::cling::cling;
use crate::cmd_mesh::{add, brief, placed};
use crate::feel::{find, xf};
use crate::loft::{Cut, How, loft};
use crate::stage::stage;
use crate::warp::{Way, warp};
use engine_api::{ApiError, Registry, Value};
use engine_core_base::fm;
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;

fn dressed(mut m: Mesh, a: &Value) -> Mesh {
    m.mats = vec![args::s(a, "mat", "default").to_string()];
    m
}

fn pair(v: &Value, or: f32) -> V2 {
    match v {
        Value::Number(n) => [n.as_f64().unwrap_or(1.0) as f32; 2],
        Value::Array(l) => [0, 1].map(|k| l.get(k).and_then(Value::as_f64).map_or(or, |x| x as f32)),
        _ => [or; 2],
    }
}

fn ring(v: &Value, who: &str) -> Result<Vec<V2>, ApiError> {
    let l: Vec<V2> = v.as_array().into_iter().flatten().filter(|p| p.is_array()).map(|p| pair(p, 0.0)).collect();
    if l.len() >= 3 {
        return Ok(l);
    }
    let r = pair(v, 0.0);
    if r[0] > 0.0 && r[1] > 0.0 {
        let wide = r[0].max(r[1]);
        let n = ((fm::PIF / fm::acosf(1.0 - (wide * 0.0003).clamp(2e-5, 2e-4) / wide).max(0.01) / 8.0).ceil() as usize * 8).clamp(48, 256);
        return Ok((0..n).map(|i| { let a = 2.0 * fm::PIF * i as f32 / n as f32; [r[0] * fm::cosf(a), r[1] * fm::sinf(a)] }).collect());
    }
    Err(args::bad(who, "must be a ring of points [[x, y], …], a radius, or [half width, half height]", v))
}

fn spread(v: &Value, t: f32) -> V2 {
    match v.as_array().filter(|l| !l.is_empty()) {
        Some(l) => glide(&l.iter().map(|x| pair(x, 1.0)).collect::<Vec<_>>(), t),
        None => pair(v, 1.0),
    }
}

pub fn along_list(l: &[f32], t: f32) -> f32 {
    glide(&l.iter().map(|x| [*x; 2]).collect::<Vec<_>>(), t)[0]
}

fn glide(l: &[V2], t: f32) -> V2 {
    if l.len() < 2 {
        return l.first().copied().unwrap_or([1.0; 2]);
    }
    let x = t.clamp(0.0, 1.0) * (l.len() - 1) as f32;
    let i = (x as usize).min(l.len() - 2);
    let at = |k: i64| l[k.clamp(0, l.len() as i64 - 1) as usize];
    let (p, q, r, s, u) = (at(i as i64 - 1), at(i as i64), at(i as i64 + 1), at(i as i64 + 2), x - i as f32);
    if l.len() == 2 {
        return [0, 1].map(|k| q[k] + (r[k] - q[k]) * u);
    }
    [0, 1].map(|k| (q[k] + 0.5 * u * (r[k] - p[k] + u * (2.0 * p[k] - 5.0 * q[k] + 4.0 * r[k] - s[k] + u * (3.0 * (q[k] - r[k]) + s[k] - p[k])))).max(0.0))
}

fn along(a: &Value) -> Result<Vec<Cut>, ApiError> {
    let path = args::v3s(a, "path", 2)?;
    let (from, looped) = (ring(&a["section"], "section")?, args::b(a, "loop", false));
    let to = if a["to"].is_null() { from.clone() } else { ring(&a["to"], "to")? };
    let twist = args::f(a, "twist", 0.0);
    let mut m = crate::loft::matched(&[from, to]);
    let (end, start) = (m.pop().unwrap_or_default(), m.pop().unwrap_or_default());
    let mut far = vec![0f32];
    for i in 1..path.len() {
        far.push(far[i - 1] + dist(path[i], path[i - 1]));
    }
    let all = far[path.len() - 1].max(1e-9);
    let rows = (fm::absf(twist) / 6.0).max(if a["to"].is_null() && !a["girth"].is_array() { 1.0 } else { 48.0 }) as usize;
    let mut stops: Vec<f32> = far.iter().map(|x| x / all).chain((0..=rows).map(|i| i as f32 / rows as f32)).collect();
    stops.sort_by(f32::total_cmp);
    stops.dedup_by(|a, b| *a - *b < 1e-4);
    if looped {
        stops.pop();
    }
    Ok(stops.into_iter().map(|t| {
        let i = far.partition_point(|x| *x / all <= t).clamp(1, path.len() - 1) - 1;
        let u = ((t * all - far[i]) / (far[i + 1] - far[i]).max(1e-9)).clamp(0.0, 1.0);
        Cut { at: lerp(path[i], path[i + 1], u), ring: start.iter().zip(&end).map(|(p, q)| [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]).collect(), turn: twist * t, scale: spread(&a["girth"], t), facing: None }
    }).collect())
}

fn stacked(a: &Value) -> Result<Vec<Cut>, ApiError> {
    a["sections"].as_array().into_iter().flatten().enumerate().map(|(i, s)| {
        let who = format!("section {}", i + 1);
        Ok(Cut { at: args::v3(s, "at", [0.0; 3])?, ring: if args::b(s, "point", false) { vec![[0.0; 2]] } else { ring(&s["section"], &who)? }, turn: args::f(s, "turn", 0.0), scale: pair(&s["scale"], 1.0), facing: if s["facing"].is_null() { None } else { Some(args::v3(s, "facing", Z)?) } })
    }).collect()
}

fn rail_surface(a: &Value) -> Result<Mesh, ApiError> {
    use engine_core_mesh::surface::{MAX_VERTS, rails};
    let input = a["rails"].as_array().ok_or_else(|| ApiError::bad_args("rails must be a list of 3D polylines"))?;
    let n = input.first().and_then(Value::as_array).map_or(0, Vec::len);
    if input.len() < 2 || n < 2 || input.len() > MAX_VERTS / n {
        return Err(ApiError::bad_args("rails needs at least two rows of at least two points, up to one million points in total"));
    }
    let steps = match a.get("steps") {
        None => 1,
        Some(v) => v.as_f64().filter(|x| *x >= 1.0 && x.fract() == 0.0 && *x <= MAX_VERTS as f64)
            .ok_or_else(|| args::bad("steps", "must be a positive integer up to one million", v))? as usize,
    };
    let mut rows = Vec::with_capacity(input.len());
    for (i, row) in input.iter().enumerate() {
        let points = row.as_array().filter(|r| r.len() == n)
            .ok_or_else(|| ApiError::bad_args(format!("rails[{i}] must have {n} points")))?;
        let mut out = Vec::with_capacity(n);
        for (j, p) in points.iter().enumerate() {
            let bad = || ApiError::bad_args(format!("rails[{i}][{j}] must be [x, y, z]"));
            let xyz = p.as_array().filter(|v| v.len() == 3).ok_or_else(bad)?;
            let mut point = [0.0; 3];
            for k in 0..3 {
                point[k] = xyz[k].as_f64().ok_or_else(bad)? as f32;
            }
            out.push(point);
        }
        rows.push(out);
    }
    rails(&rows, steps, args::b(a, "closed", false), args::b(a, "flip", false)).map_err(ApiError::bad_args)
}

pub fn register(reg: &mut Registry) {
    placed(reg.command("mesh.rails", "沿等点数空间折线插值生成曲面", |ctx, a| {
        add(ctx, a, dressed(rail_surface(a)?, a))
    })
    .arg("id", "string", "物体名(已有就接进去)")
    .arg("rails", "number[][][]", "各排对应的空间点(米)")
    .opt("steps", "number", "1", "相邻排之间的分段数")
    .opt("closed", "boolean", "false", "每排首尾相接,不重复首点")
    .opt("flip", "boolean", "false", "翻转绕序和法线"));

    placed(reg.command("mesh.loft", "放样:几个截面连成一个面(loft、tube 的变截面用的)", |ctx, a| {
        let cuts = if a["path"].is_array() { along(a)? } else { stacked(a)? };
        let big = cuts.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), c| (vmin(l, c.at), vmax(h, c.at)));
        let wide = cuts.iter().flat_map(|c| c.ring.iter().map(move |p| fm::absf(p[0] * c.scale[0]).max(fm::absf(p[1] * c.scale[1])))).fold(0.0, f32::max);
        let how = How { curve: args::b(a, "curve", false) && !a["path"].is_array(), looped: args::b(a, "loop", false), caps: args::b(a, "caps", true), crease: args::f(a, "crease", 35.0), slack: args::f(a, "slack", ((dist(big.0, big.1) + wide * 2.0) * 0.00012).clamp(2e-5, 0.001)), up: if a["up"].is_null() { None } else { Some(args::v3(a, "up", Y)?) } };
        let m = loft(&cuts, &how).map_err(ApiError::bad_args)?;
        add(ctx, a, dressed(m, a))
    })).inner().open();

    reg.command("mesh.warp", "整件弯、拧、收(bend、twist、taper 用的):边自动加密,法线跟着转", |ctx, a| {
        let id = args::s(a, "id", "");
        let ob = stage(ctx).obj_mut(id)?;
        let way = match args::s(a, "how", "") {
            "bend" => Way::Bend(args::v3(a, "to", Z)?, args::f(a, "deg", 0.0)),
            "twist" => Way::Twist(args::f(a, "deg", 0.0)),
            _ => Way::Taper(a["scales"].as_array().into_iter().flatten().filter_map(|x| x.as_f64().map(|x| x as f32)).collect()),
        };
        let (lo, hi) = ob.mesh.bounds();
        warp(&mut ob.mesh, &way, norm_or(args::v3(a, "axis", Y)?, Y), args::f(a, "still", 0.0), args::f(a, "slack", dist(lo, hi) * 2e-4));
        Ok(brief(id, &ob.mesh))
    }).inner().open();

    reg.command("mesh.cling", "整件贴到另一件的表面上(wrap 用的):沿表面走同样的长度,厚度和法线跟着转", |ctx, a| {
        let id = args::s(a, "id", "");
        let ob = stage(ctx).obj_mut(id)?;
        cling(&mut ob.mesh, &*find(a)?, &xf(&a["frame"]), args::v3(a, "pivot", [0.0; 3])?, args::f(a, "gap", 0.0003).max(0.0));
        Ok(brief(id, &ob.mesh))
    }).inner().open();
}
