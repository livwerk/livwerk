use crate::args;
use crate::fur::{Ground, Mark, Marks, Shy, Spread, Want, grow};
use crate::fur_comb::{Level, ribbons};
use crate::stage::{Obj, Stage, stage};
use engine_api::{ApiError, Registry, Value, json};
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use engine_core_trace::Feel;
use std::sync::Arc;

const SHOWN: f32 = 9000.0;
const FULL: f32 = 700_000.0;

fn whole(st: &Stage, ids: &[String]) -> Result<Vec<Mesh>, ApiError> {
    ids.iter().map(|i| Ok(st.obj(i)?.whole())).collect()
}

fn rgb(a: &Value, key: &str, d: V3) -> Result<V3, ApiError> {
    let c = args::color(a, key, [d[0], d[1], d[2], 1.0])?;
    Ok([c[0], c[1], c[2]])
}

fn part(a: &Value, key: &str, d: f32) -> f32 {
    args::f(a, key, d).clamp(0.0, 1.0)
}

fn want(a: &Value, size: f32) -> Result<Want, ApiError> {
    let length = args::pos(a, "length", size * 0.07)?;
    let width = args::pos(a, "width", (length / 220.0).clamp(2e-5, 0.01))?;
    let root = rgb(a, "color", [0.5, 0.3, 0.14])?;
    let density = match a["density"].as_f64() {
        Some(d) => d as f32 * 1e4,
        None => 7.0 * args::f(a, "thick", 1.0).clamp(0.05, 4.0) / (length * width),
    };
    let wet = match &a["wet"] {
        Value::Number(n) => vec![[0.0, n.as_f64().unwrap_or(0.0) as f32]],
        _ => args::v2s(a, "wet", 0).unwrap_or_default(),
    };
    Ok(Want {
        length,
        density,
        width,
        vary: part(a, "vary", 0.35),
        fluff: args::f(a, "fluff", 0.5).clamp(0.0, 2.0),
        frizz: args::f(a, "frizz", 0.4).clamp(0.0, 3.0),
        curl: args::f(a, "curl", 0.0).clamp(0.0, 3.0),
        clump: part(a, "clump", 0.35),
        wisps: part(a, "wisps", 0.3),
        ruffle: part(a, "ruffle", 0.35),
        lean: part(a, "lean", 0.35),
        droop: args::f(a, "droop", 0.15).clamp(0.0, 3.0),
        comb: norm_or(args::v3(a, "comb", [0.0, -1.0, 0.0])?, [0.0, -1.0, 0.0]),
        taper: part(a, "taper", 0.75),
        root: root.map(|x| x * 0.72),
        tip: rgb(a, "tip", root)?,
        shade: args::f(a, "shade", 0.3).clamp(0.0, 1.0),
        wet,
        gap: args::f(a, "gap", 0.0).max(0.0),
        seed: args::u(a, "seed", 1),
        feel: Feel { long: args::f(a, "rough", 0.3).clamp(0.08, 1.0), round: args::f(a, "soft", 0.35).clamp(0.08, 1.0), tilt: args::f(a, "tilt", 2.5).clamp(0.0, 10.0), gloss: args::f(a, "gloss", 1.0).clamp(0.0, 4.0) },
    })
}

pub fn register(reg: &mut Registry) {
    reg.command("fur.probe", "绒毛的遮罩、长短、颜色在哪些点上取样(fur 的 mask、long、paint 用的)", |ctx, a| {
        let st = ctx.get::<Stage>();
        let l = whole(st, &args::strs(a, "on"))?;
        let mut m = Mesh::new();
        l.iter().for_each(|x| m.append(x, Xf::ID));
        let (s, nrm) = (Spread::new(&m), crate::ride::Ride::on(&m, Vec::new()));
        let n = nrm.normals(&m.pos);
        if s.area <= 0.0 {
            return Err(ApiError::new("empty", "The surface has no area"));
        }
        let cut = |v: V3| v.map(|x| (x as f64 * 1e5).round() / 1e5);
        let seats: Vec<Xf> = (0..args::u(a, "count", 6000).clamp(16, 20_000)).map(|k| nrm.seat(&s.pick(k, 91), &m.pos, &n)).collect();
        Ok(json!({"at": seats.iter().flat_map(|x| cut(x.t)).collect::<Vec<f64>>(), "to": seats.iter().flat_map(|x| cut(x.z)).collect::<Vec<f64>>()}))
    }).open().inner().aside();

    reg.command("fur.sway", "绒毛动起来:引导毛跟着身体的运动、风和碰到的东西摆,出片前先算一遍(kit 的 fur 用的)", |ctx, a| {
        let st = stage(ctx);
        let (wind, gust) = (args::v3(a, "wind", [0.0; 3])?, args::f(a, "gust", 0.5).clamp(0.0, 2.0));
        let secs = args::f(a, "secs", 0.0).clamp(0.0, 600.0);
        let list = a["list"].as_array().into_iter().flatten().map(|x| {
            let id = args::s(x, "id", "").to_string();
            let f = st.furs.get(&id).cloned().ok_or_else(|| ApiError::not_found(format!("No fur named {id}")))?;
            let f = match crate::fur_soak::Soak::run(st, &f, secs) {
                Some(s) => Arc::new(crate::fur::Fur { soak: Some(Arc::new(s)), ..(*f).clone() }),
                None => f,
            };
            Ok((id, f, crate::fur_sway::Air { wind, gust, stiff: part(x, "stiff", 0.5), drag: part(x, "drag", 0.3) }))
        }).collect::<Result<Vec<_>, ApiError>>()?;
        let c = crate::reel_cast::Cast::of(st, a, st.objs.keys().cloned().collect(), false)?;
        let made = crate::fur_sway::run(&list.iter().map(|(_, f, air)| (&**f, *air)).collect::<Vec<_>>(), &c, secs)?;
        drop(c);
        let told: Vec<Value> = list.iter().zip(&made).map(|((id, f, _), s)| json!({"id": id, "guides": f.guides.len(), "bent": (s.most * 100.0).round() / 100.0})).collect();
        for ((id, f, _), s) in list.into_iter().zip(made) {
            st.furs.insert(id, Arc::new(crate::fur::Fur { sway: Some(Arc::new(s)), ..(*f).clone() }));
        }
        Ok(json!({"list": told}))
    }).open().inner().aside();

    reg.command("fur.grow", "绒毛:长在 on 这些物体的表面上,出图和出片时展开成一根根发丝,平时是一份稀的扁带网格(kit 的 fur 用的)", |ctx, a| {
        let st = stage(ctx);
        let (id, on, mat) = (args::s(a, "id", "").to_string(), args::strs(a, "on"), args::s(a, "mat", "fur").to_string());
        let l = whole(st, &on)?;
        let mut rest = Mesh::new();
        l.iter().for_each(|x| rest.append(x, Xf::ID));
        let (lo, hi) = rest.bounds();
        let mut w = want(a, len(sub(hi, lo)) / 1.732)?;
        let over = (Spread::new(&rest).area as f32 * w.density / FULL).max(1.0);
        if a["density"].is_null() {
            (w.width, w.density) = (w.width * over, w.density / over);
        }
        let marks = a["marks"]["list"].as_array().map(|l| {
            let x = args::floats(&a["marks"], "at");
            let at: Vec<V3> = x.chunks_exact(3).map(|p| [p[0], p[1], p[2]]).collect();
            let list = l.iter().map(|k| Ok(Mark { thick: part(k, "thick", 1.0), long: args::f(k, "long", 1.0).clamp(0.0, 4.0), root: if k["color"].is_null() { w.root } else { rgb(k, "color", w.root)?.map(|x| x * 0.72) }, tip: if k["tip"].is_null() && k["color"].is_null() { w.tip } else { rgb(k, if k["tip"].is_null() { "color" } else { "tip" }, w.tip)? } })).collect::<Result<Vec<Mark>, ApiError>>()?;
            if at.len() != list.len() || list.is_empty() {
                return Err(ApiError::bad_args("marks needs one entry for each point"));
            }
            Ok(Marks::new(&at, list))
        }).transpose()?;
        let own: Vec<Option<Shy>> = if l.len() > 1 { l.iter().map(|m| Shy::new(std::slice::from_ref(m))).collect() } else { Vec::new() };
        let g = Ground { on: on.iter().cloned().zip(l.iter().map(Mesh::nv)).collect(), marks, clear: Shy::new(&whole(st, &args::strs(a, "clear"))?), own: &own, rest };
        let f = grow(g, w, &mat).map_err(|e| ApiError::new("fur", e))?;
        let wide = (f.roots.len() as f32 / SHOWN).max(1.0);
        let c = f.coat(&f.rest.pos, 0.0, &Level { count: (f.roots.len() as f32 / wide) as usize, wide: wide.min(26.0), segs: 3 }, (0, 0), &[]);
        let m = ribbons(&c, &mat);
        let mut look = st.mat(&mat);
        (look.kind, look.two_sided, look.base) = ("hair".into(), true, [1.0; 4]);
        st.mats.insert(mat, look);
        let told = json!({"id": id, "strands": f.roots.len(), "guides": f.guides.len(), "clumps": f.clumps, "length": f.want.length, "width": f.want.width, "per_cm2": (f.want.density * 1e-4).round()});
        st.objs.insert(id.clone(), Obj::new(m));
        st.furs.insert(id, Arc::new(f));
        Ok(told)
    }).open().inner().aside();
}
