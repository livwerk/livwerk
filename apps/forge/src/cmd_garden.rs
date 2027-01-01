use crate::args;
use crate::cmd_crowd::{ban, ground};
use crate::crowd_ban::Ban;
use crate::garden::{Ground, Plant, plant, suns};
use crate::ray::Bvh;
use crate::stage::{Stage, stage};
use engine_api::{ApiError, Registry, Value, json};
use engine_core_base::fm;
use engine_core_mesh::v::*;

fn span(a: &Value, k: &str) -> V2 {
    let v = args::floats(a, k);
    [v.first().copied().unwrap_or(-1e3), v.get(1).copied().unwrap_or(1e3)]
}

fn within(edge: &[V2], p: V2) -> bool {
    (0..edge.len()).filter(|i| {
        let (a, b) = (edge[*i], edge[(i + 1) % edge.len()]);
        (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
    }).count() % 2 == 1
}

fn away(line: &[V2], loops: bool, p: V2) -> f32 {
    (0..line.len() - !loops as usize).map(|i| {
        let (a, b) = (line[i], line[(i + 1) % line.len()]);
        let d = [b[0] - a[0], b[1] - a[1]];
        let t = (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / (d[0] * d[0] + d[1] * d[1]).max(1e-9)).clamp(0.0, 1.0);
        fm::sqrtf((a[0] + d[0] * t - p[0]).powi(2) + (a[1] + d[1] * t - p[1]).powi(2))
    }).fold(f32::MAX, f32::min)
}

fn run(st: &mut Stage, a: &Value) -> Result<Value, ApiError> {
    let kinds: Vec<Plant> = a["plants"].as_array().into_iter().flatten().map(|p| {
        let (wide, tall) = (args::f(p, "width", 0.4).max(0.03), args::f(p, "height", 0.4).max(0.01));
        Plant { name: args::s(p, "name", "").to_string(), wide, tall, sun: span(p, "sun"), wet: span(p, "wet"), back: span(p, "back"), salt: args::f(p, "salt", 1.0), slope: args::f(p, "slope", 40.0), herd: args::f(p, "herd", 5.0).max(1.0), share: args::f(p, "share", 1.0).max(0.0), apart: args::f(p, "apart", 0.92).clamp(0.3, 3.0) }
    }).collect();
    if kinds.is_empty() {
        return Err(args::bad("plants", "needs at least one plant", &a["plants"]));
    }
    let areas: Vec<Vec<V2>> = a["areas"].as_array().into_iter().flatten().map(|l| args::v2s(&json!({"l": l}), "l", 3)).collect::<Result<_, _>>()?;
    let land = ground(st, a)?;
    let all = areas.iter().flatten().copied().chain(land.iter().flatten().filter(|_| areas.is_empty()).map(|p| [p[0], p[2]]));
    let (lo, hi) = all.fold(([f32::MAX; 2], [f32::MIN; 2]), |(l, h), p| ([l[0].min(p[0]), l[1].min(p[1])], [h[0].max(p[0]), h[1].max(p[1])]));
    if lo[0] > hi[0] {
        return Err(args::bad("areas", "needs a place: areas with rings of [x, z], or on with the ground", &a["areas"]));
    }
    let cell = args::f(a, "cell", 0.12).max((hi[0] - lo[0]).max(hi[1] - lo[1]) / 900.0);
    let n = [0, 1].map(|k| ((hi[k] - lo[k]) / cell).ceil().max(1.0) as usize);
    let b = ban(st, a, lo, hi)?;
    let near = |key: &str| -> Result<Ban, ApiError> { ban(st, &json!({"avoid": a[key]}), lo, hi) };
    let (water, sea) = (near("water")?, near("sea")?);
    let front: Vec<Vec<V2>> = a["front"].as_array().into_iter().flatten().map(|l| args::v2s(&json!({"l": l}), "l", 2)).collect::<Result<_, _>>()?;
    let clear = args::f(a, "clear", 0.05);
    let tree = (!land.is_empty()).then(|| Bvh::build(&land));
    let top = land.iter().flatten().fold(f32::MIN, |m, p| m.max(p[1])) + 1.0;
    let base = args::f(a, "y", 0.0);
    let many = n[0] * n[1];
    let mut g = Ground { lo, cell, n, open: vec![false; many], high: vec![base; many], steep: vec![0.0; many], sun: vec![1.0; many], wet: vec![0.0; many], salt: vec![0.0; many], back: vec![0.0; many] };
    let reach = args::f(a, "spray", 6.0).max(0.1);
    for i in 0..many {
        let p = [lo[0] + ((i % n[0]) as f32 + 0.5) * cell, lo[1] + ((i / n[0]) as f32 + 0.5) * cell];
        if !areas.is_empty() && !areas.iter().any(|l| within(l, p)) || b.room(p) < clear {
            continue;
        }
        if let Some(t) = &tree {
            let Some(h) = t.hit([p[0], top, p[1]], [0.0, -1.0, 0.0], 0.0, 1e5) else { continue };
            let f = land[h.tri as usize];
            (g.high[i], g.steep[i]) = (top - h.t, fm::acosf(norm_or(cross(sub(f[1], f[0]), sub(f[2], f[0])), Y)[1].abs().min(1.0)).to_degrees());
        }
        g.open[i] = true;
        g.back[i] = if front.is_empty() { areas.iter().map(|l| away(l, true, p)).fold(1e3, f32::min) } else { front.iter().map(|l| away(l, false, p)).fold(1e3, f32::min) };
        g.wet[i] = args::f(a, "moist", 0.35) + 0.5 * fm::expf(-water.room(p).min(60.0) / 1.2);
        g.salt[i] = fm::expf(-sea.room(p).min(400.0) / reach);
    }
    let shade: std::collections::BTreeSet<String> = args::strs(a, "shade").into_iter().collect();
    let mut soup: Vec<[V3; 3]> = Vec::new();
    for o in st.objs.iter().filter(|(k, _)| a["shade"].is_null() || shade.contains(*k)).map(|x| x.1) {
        for x in o.places() {
            soup.extend((0..o.mesh.nt()).map(|t| o.mesh.tri_pos(t).map(|p| x.point(p))));
        }
    }
    if !soup.is_empty() {
        let north = norm_or({ let v = args::floats(a, "north"); [v.first().copied().unwrap_or(0.0), 0.0, v.get(1).copied().unwrap_or(-1.0)] }, [0.0, 0.0, -1.0]);
        g.light(&Bvh::build(&soup), &suns(args::f(a, "lat", 38.0), north));
    }
    let puts = plant(&g, &b, &kinds, args::u(a, "seed", 1), args::f(a, "full", 0.9).clamp(0.05, 1.5));
    let r3 = |x: f32| (x as f64 * 1000.0).round() / 1000.0;
    let list: Vec<Value> = puts.iter().map(|p| json!({"kind": kinds[p.kind].name, "at": p.at.map(r3), "spin": r3(p.spin), "scale": r3(p.scale)})).collect();
    if !a["path"].is_null() {
        let path = args::path(a, "path")?;
        crate::fence::write(&path)?;
        std::fs::write(&path, serde_json::to_string(&list).unwrap_or_default()).map_err(|e| crate::cmd_io::io_err("write manifest", &path, e))?;
    }
    let mut count = serde_json::Map::new();
    kinds.iter().enumerate().for_each(|(k, s)| drop(count.insert(s.name.clone(), json!(puts.iter().filter(|p| p.kind == k).count()))));
    let open = g.open.iter().filter(|x| **x).count();
    let mean = |v: &[f32]| r3(v.iter().zip(&g.open).filter(|x| *x.1).map(|x| *x.0).sum::<f32>() / open.max(1) as f32);
    Ok(json!({"list": list, "kinds": count, "area": r3(open as f32 * cell * cell), "sun": mean(&g.sun), "wet": mean(&g.wet), "salt": mean(&g.salt)}))
}

pub fn register(reg: &mut Registry) {
    reg.command("scatter.garden", "种一片花境:每种植物说清多大、喜阳喜阴、耐不耐盐、该在前在后,按现场的日照、湿度、盐雾成片落位,空处补低矮的", |ctx, a| run(stage(ctx), a)).open().inner();
}
