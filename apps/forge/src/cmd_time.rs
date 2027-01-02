use crate::args;
use crate::cam::{self, Cam};
use crate::reel_cast::Cast;
use crate::reel_hit::{Now, Scan, clashes};
use crate::reel_skin::Skins;
use crate::scene::RScene;
use crate::stage::{Stage, Tex};
use crate::view::{self, Mode};
use crate::{color, ink};
use engine_api::{ApiError, Registry, Value, json};
use engine_core_mesh::v::*;
use std::collections::BTreeMap;

const TOUCH: f32 = 0.0015;

fn named(l: &[String], id: &str) -> bool {
    l.iter().any(|n| id.strip_prefix(n.as_str()).is_some_and(|r| r.is_empty() || r.starts_with('.')))
}

fn whose(c: &Cast, a: &Value, k: &str) -> Vec<usize> {
    let l = args::strs(a, k);
    (0..c.ids.len()).filter(|i| named(&l, &c.ids[*i])).collect()
}

fn few<'a>(st: &'a Stage, a: &Value) -> Result<Cast<'a>, ApiError> {
    let l = [args::strs(a, "a"), args::strs(a, "b")].concat();
    let ids: Vec<String> = st.objs.keys().filter(|i| named(&l, i)).cloned().collect();
    Cast::of(st, a, ids, false)
}

fn standing(st: &Stage, c: &Cast, n: &Now) -> BTreeMap<String, (Vec<V3>, Vec<V3>)> {
    let mut out = BTreeMap::new();
    for (i, id) in c.ids.iter().enumerate() {
        let x = n.at[i];
        let m = &st.objs[id];
        let (pos, nrm) = match n.shapes.get(id) {
            Some((p, q)) => (p.clone(), q.clone()),
            None if x != Xf::ID && m.inst.is_empty() => (m.mesh.pos.iter().map(|p| m.xf.point(*p)).collect(), m.mesh.nrm.iter().map(|q| m.xf.normal(*q)).collect()),
            None => continue,
        };
        out.insert(id.clone(), (pos.iter().map(|p| x.point(*p)).collect(), nrm.iter().map(|q| x.normal(*q)).collect()));
    }
    out
}

fn eye(k: &[f32]) -> Cam {
    let fwd = norm([k[3], k[4], k[5]]);
    let right = norm_or(cross([k[6], k[7], k[8]], fwd), X);
    Cam { pos: [k[0], k[1], k[2]], fwd, right, up: cross(fwd, right), tan_half: k[9], ortho: None }
}

fn strip(st: &Stage, a: &Value) -> Result<Value, ApiError> {
    let c = Cast::new(st, a)?;
    let scan = Scan::new(st, &c);
    let times = args::floats(a, "times");
    let only = args::strs(a, "ids");
    let ids: Vec<String> = if only.is_empty() { c.ids.clone() } else { only };
    let size = args::floats(a, "cell");
    let (w, h) = (size.first().map_or(320, |x| *x as u32).clamp(64, 1280), size.get(1).map_or(240, |x| *x as u32).clamp(64, 1280));
    let mut scenes = Vec::new();
    for t in &times {
        let mut posed = standing(st, &c, &scan.now(*t)?);
        posed.extend(c.poured(*t));
        let mut sc = RScene::build(st, &ids, &posed);
        let skins = Skins::new(&mut sc, &ids, &a["paints"]);
        skins.paint(&mut sc.sc.mats, *t);
        scenes.push(sc);
    }
    let cams: Vec<Vec<f32>> = a["cams"].as_array().into_iter().flatten().map(|k| k.as_array().into_iter().flatten().filter_map(|x| x.as_f64().map(|x| x as f32)).collect()).collect();
    let (lo, hi) = scenes.iter().fold(([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]), |(l, h), s| (vmin(l, s.lo), vmax(h, s.hi)));
    let n = times.len().max(1) as u32;
    let cols = args::u(a, "cols", (1..=n).find(|c| c * c >= n).unwrap_or(1)).clamp(1, n);
    let gap = 4;
    let mut img = Tex::new(cols * (w + gap) - gap, n.div_ceil(cols) * (h + gap) - gap, true);
    img.px.fill(255);
    for (k, sc) in scenes.iter().enumerate() {
        let cam = match cams.get(k).filter(|c| c.len() >= 10) { Some(c) => eye(c), None => cam::named(args::s(a, "view", "iso"), lo, hi, w as f32 / h as f32)? };
        let px = view::render(sc, &cam, w, h, 2, Mode::parse("shaded")?);
        let (ox, oy) = ((k as u32 % cols) * (w + gap), (k as u32 / cols) * (h + gap));
        for (i, p) in px.iter().enumerate() {
            img.put(ox + i as u32 % w, oy + i as u32 / w, [color::to_byte(p[0]), color::to_byte(p[1]), color::to_byte(p[2]), 255]);
        }
        ink::text(&mut img, ox as f32 + 8.0, oy as f32 + 20.0, 15.0, ink::DARK, &format!("{:.2} s", times[k]));
    }
    let path = args::path(a, "path")?;
    crate::cmd_io::save_png(&path, &img)?;
    Ok(json!({"path": path.display().to_string(), "size": [img.w, img.h], "times": times}))
}

fn hit(st: &Stage, a: &Value) -> Result<Value, ApiError> {
    let c = few(st, a)?;
    let scan = Scan::new(st, &c);
    let (x, y) = (whose(&c, a, "a"), whose(&c, a, "b"));
    let (from, to, fps) = (args::f(a, "start", 0.0), args::f(a, "to", 1.0), 60.0);
    let look = |t: f32| -> Result<Option<(V3, f32)>, ApiError> { Ok(scan.gap(&x, &y, &scan.now(t)?).map(|g| (mul(add(g.a, g.b), 0.5), g.d))) };
    let near = |t: f32| -> Result<Option<V3>, ApiError> { Ok(look(t)?.filter(|g| g.1 <= TOUCH).map(|g| g.0)) };
    let mut left = args::u(a, "nth", 1).max(1);
    let mut was = near(from)?.is_some();
    for k in 1..=((to - from) * fps).ceil().max(1.0) as usize {
        let t = (from + k as f32 / fps).min(to);
        let now = near(t)?;
        if now.is_some() && !was {
            left -= 1;
            if left == 0 {
                let (mut ok, mut bad) = ((t - 1.0 / fps).max(from), t);
                let mut at = now.unwrap_or_default();
                for _ in 0..6 {
                    let mid = (ok + bad) * 0.5;
                    match near(mid)? { Some(p) => (bad, at) = (mid, p), None => ok = mid }
                }
                return Ok(json!({"time": (bad as f64 * 1e4).round() / 1e4, "point": at}));
            }
        }
        was = now.is_some() || was && look(t)?.is_some_and(|g| g.1 < TOUCH * 3.0);
    }
    Ok(Value::Null)
}

pub fn register(reg: &mut Registry) {
    reg.command("clip.motion", "Where simulated objects are at given moments", |ctx, a| {
        let st = ctx.get::<Stage>();
        let times = args::floats(a, "times");
        Ok(json!(args::strs(a, "ids").iter().map(|i| st.motions.get(i).map(|m| times.iter().map(|t| m.at(*t).map(|x| [x.x, x.y, x.z, x.t].concat())).collect::<Vec<_>>())).collect::<Vec<_>>()))
    }).open().inner().readonly();

    reg.command("clip.clash", "Pieces that pass through each other while moving", |ctx, a| {
        let st = ctx.get::<Stage>();
        let l = clashes(st, &Cast::of(st, a, st.objs.keys().cloned().collect(), false)?, args::f(a, "from", 0.0), args::f(a, "to", 1.0), args::f(a, "fps", 24.0), &args::strs(a, "skip"))?;
        Ok(json!({"rows": l.iter().take(40).map(|c| c.json()).collect::<Vec<_>>(), "issues": l.iter().take(8).map(|c| c.say()).collect::<Vec<_>>()}))
    }).open().inner().readonly();

    reg.command("clip.meet", "Distance and overlap of two sets of objects at given moments", |ctx, a| {
        let st = ctx.get::<Stage>();
        let c = few(st, a)?;
        let scan = Scan::new(st, &c);
        let (x, y) = (whose(&c, a, "a"), whose(&c, a, "b"));
        Ok(json!(args::floats(a, "times").iter().map(|t| { let n = scan.now(*t)?; Ok(json!([scan.gap(&x, &y, &n).map(|g| g.d), scan.meets(&x, &y, &n).0])) }).collect::<Result<Vec<_>, ApiError>>()?))
    }).open().inner().readonly();

    reg.command("clip.faults", "First moment each simulated object went wrong", |ctx, _| {
        let st = ctx.get::<Stage>();
        Ok(json!(crate::sim_watch::review(st.motions.iter().map(|(k, m)| (k, m.as_ref(), st.objs.get(k).map_or([0.0; 3], |o| { let (lo, hi) = o.bounds(); mul(add(lo, hi), 0.5) })))).iter().take(8).map(|f| json!({"time": f.at, "who": f.who, "text": f.say()})).collect::<Vec<_>>()))
    }).open().inner().readonly();

    reg.command("clip.act", "The animation to store in the GLB", |ctx, a| {
        let set = crate::runtime::setup(ctx);
        let mut act = a.clone();
        let mut lamps = Vec::new();
        for x in act["lights"].as_array_mut().into_iter().flatten() {
            if let Some(engine_core_trace::Lamp::Local { pos, rgb, range, radius, cone, axis, .. }) = x["who"].as_u64().and_then(|k| set.lamps.get(k as usize)) {
                let top = rgb[0].max(rgb[1]).max(rgb[2]).max(1e-9);
                x["slot"] = json!(lamps.len());
                lamps.push(json!([pos[0], pos[1], pos[2], rgb[0] / top, rgb[1] / top, rgb[2] / top, top, range, radius, cone.to_degrees(), axis[0], axis[1], axis[2]]));
            }
        }
        act["lamps"] = json!(lamps);
        crate::stage::stage(ctx).act = act;
        Ok(Value::Null)
    }).open().inner();

    reg.command("clip.hit", "First moment two sets of objects touch", |ctx, a| hit(ctx.get::<Stage>(), a)).open().inner().readonly();

    reg.command("clip.strip", "Moments of an animation in one picture", |ctx, a| strip(ctx.get::<Stage>(), a)).open().inner().readonly();
}
