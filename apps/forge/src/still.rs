use crate::args;
use crate::cmd_film::posed_at;
use crate::flakes::{Fall, fall};
use crate::heaven::Heaven;
use crate::lantern::{self, Lantern};
use crate::scene::RScene;
use crate::stage::{Stage, Tex};
use engine_api::{ApiError, Registry, Value, json};
use engine_core_base::fm;
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use engine_core_trace::{Backdrop, Camera, Display, Fog, Frame, Lamp, Mat, Setup, Shot, Sky, display, frame, par, post};
use std::time::Instant;

fn v3(a: &Value, k: &str, d: V3) -> V3 {
    let l = args::floats(a, k);
    if l.len() == 3 { [l[0], l[1], l[2]] } else { d }
}

fn camera(a: &Value) -> Result<Camera, ApiError> {
    let l = args::floats(a, "cam");
    if l.len() != 12 {
        return Err(args::bad("cam", "must be 12 numbers: position, direction, up, field of view, focus, aperture", &a["cam"]));
    }
    let v = |i: usize| [l[i], l[i + 1], l[i + 2]];
    let fwd = norm_or(v(3), Z);
    let right = norm_or(cross(v(6), fwd), X);
    let flat = args::f(a, "ortho", 0.0);
    Ok(Camera { pos: v(0), fwd, right, up: cross(fwd, right), tan_half: l[9], ortho: (flat > 0.0).then_some(flat), shift: args::floats(a, "shift").try_into().unwrap_or([0.0; 2]), aperture: l[11], focus: l[10] })
}

fn floor(a: &Value) -> Option<(Mesh, Mat)> {
    let f = &a["floor"];
    f.is_object().then(|| {
        let r = args::f(f, "reach", 100.0);
        let mut m = engine_core_mesh::prims::plane("", r * 2.0, r * 2.0, 1, 1);
        m.transform(Xf::translate(v3(f, "at", [0.0; 3])));
        let c = v3(f, "rgb", [0.5; 3]);
        (m, Mat { base: [c[0], c[1], c[2], 1.0], rough: args::f(f, "rough", 0.5), spec: args::f(f, "spec", 1.0), two_sided: true, ..Default::default() })
    })
}

fn setup(a: &Value, cam: Camera) -> Setup {
    let lamps = a["lamps"].as_array().into_iter().flatten().map(|l| Lamp::Dir { to: v3(l, "to", Y), rgb: v3(l, "rgb", [1.0; 3]), size: rad(args::f(l, "size", 1.0)), aspect: args::f(l, "aspect", 1.0), boxy: 0.0, focus: args::f(l, "focus", 0.0) }).collect();
    let (s, g, d) = (&a["sky"], &a["fog"], &a["display"]);
    let sky = Sky { env: [v3(s, "top", [0.2; 3]), v3(s, "rim", [0.2; 3]), v3(s, "ground", [0.1; 3])], map: None };
    let fog = if g.is_object() { Fog { density: args::f(g, "density", 0.0), start: args::f(g, "start", 0.0), color: v3(g, "rgb", [0.5; 3]), low: args::f(g, "low", 0.0), height: args::f(g, "height", 0.0), falloff: args::f(g, "falloff", 2.0), patch: args::f(g, "patch", 0.0), ..Default::default() } } else { Fog::default() };
    let show = Display { exposure: args::f(d, "exposure", 1.0), contrast: args::f(d, "contrast", 1.25), white: args::f(d, "white", 16.0), saturation: args::f(d, "saturation", 1.0), agx: true, temp: args::f(d, "temp", 0.0), lift: args::f(d, "lift", 0.0), vignette: args::f(d, "vignette", 0.0), grain: args::f(d, "grain", 0.0), light: 1.0, auto: args::f(d, "auto", 0.0), ..Default::default() };
    Setup { cam, lamps, sky, backdrop: Backdrop::Gradient([0.0; 3], [0.0; 3]), fog, display: show, time: 0.0, open: 1.0 }
}

fn clean(mut fr: Frame, set: &Setup, view: Option<&crate::photo::View>, keep: f32) -> Frame {
    let (w, h, depth, normal) = (fr.w, fr.h, fr.depth.clone(), fr.normal.clone());
    let scale = crate::reel_clean::exposure(&fr.rgb);
    let split = crate::reel_clean::split(&mut fr, &set.cam, set, view);
    let raw = fr.rgb.clone();
    let smart = crate::gpu::still((w, h), &split.irr, &fr.normal, &fr.albedo, &split.behind, scale);
    let mut out = fr;
    match smart {
        Ok(rgb) => out.rgb = rgb,
        Err(_) => post::denoise(&mut out, 0.8, 0),
    }
    (out.depth, out.normal) = (depth, normal);
    out.rgb.iter_mut().zip(raw).for_each(|(c, r)| *c = lerp(*c, r, keep));
    out
}

fn behind(a: &Value, fr: &mut Frame, cam: &Camera) {
    let b = &a["back"];
    let (w, h) = (fr.w, fr.h);
    let aspect = w as f32 / h as f32;
    let px = 2.0 * cam.tan_half / h as f32;
    let (top, rim) = (v3(b, "top", [0.0; 3]), v3(b, "rim", [0.0; 3]));
    let night = b["stars"].is_number().then(|| Heaven { top, rim, stars: args::f(b, "stars", 1.0), cloud: args::f(b, "cloud", 0.3), moon: norm_or(v3(b, "moon", Y), Y), moon_rgb: v3(b, "moon_rgb", [1.0; 3]), moon_size: rad(args::f(b, "moon_size", 0.8)), seed: args::f(a, "seed", 1.0) });
    let rows = par::rows(h, 0, &|y| (0..w).map(|x| {
        let i = (y * w + x) as usize;
        let a = fr.alpha[i];
        if a >= 0.9995 {
            return fr.rgb[i];
        }
        let d = cam.ray((x as f32 + 0.5) / w as f32 * 2.0 - 1.0, 1.0 - (y as f32 + 0.5) / h as f32 * 2.0, aspect).1;
        let c = match &night {
            Some(n) => n.at(d, px),
            None => lerp(rim, top, engine_core_trace::dirs::smooth(0.0, 0.5, d[1])),
        };
        madd(fr.rgb[i], c, 1.0 - a)
    }).collect::<Vec<V3>>());
    fr.rgb = rows.into_iter().flatten().collect();
}

fn halve(src: &[V3], w: usize, h: usize) -> (Vec<V3>, usize, usize) {
    let (nw, nh) = (w.div_ceil(2), h.div_ceil(2));
    let out = par::rows(nh as u32, 0, &|y| (0..nw).map(|x| {
        let mut s = [0f32; 3];
        for (dy, ky) in [(-1i64, 0.125f32), (0, 0.375), (1, 0.375), (2, 0.125)] {
            for (dx, kx) in [(-1i64, 0.125f32), (0, 0.375), (1, 0.375), (2, 0.125)] {
                let (xx, yy) = ((x as i64 * 2 + dx).clamp(0, w as i64 - 1) as usize, (y as i64 * 2 + dy).clamp(0, h as i64 - 1) as usize);
                s = madd(s, src[yy * w + xx], kx * ky);
            }
        }
        s
    }).collect::<Vec<V3>>());
    (out.into_iter().flatten().collect(), nw, nh)
}

fn bloom(rgb: &mut [V3], w: usize, h: usize, amount: f32) {
    if amount <= 0.0 {
        return;
    }
    let mut levels = vec![(rgb.to_vec(), w, h)];
    while levels.len() < 8 && levels[levels.len() - 1].2 > 12 {
        let l = &levels[levels.len() - 1];
        let next = halve(&l.0, l.1, l.2);
        levels.push(next);
    }
    let deep = levels.len();
    let mut up = levels[deep - 1].clone();
    for k in (1..deep - 1).rev() {
        let (own, lw, lh) = &levels[k];
        let (src, sw, sh) = &up;
        let rows = par::rows(*lh as u32, 0, &|y| (0..*lw).map(|x| lerp(own[y as usize * lw + x], tap(src, *sw, *sh, x as f32 * 0.5 - 0.25, y as f32 * 0.5 - 0.25), 0.62)).collect::<Vec<V3>>());
        up = (rows.into_iter().flatten().collect(), *lw, *lh);
    }
    let (src, sw, sh) = &up;
    let rows = par::rows(h as u32, 0, &|y| (0..w).map(|x| lerp(rgb[y as usize * w + x], tap(src, *sw, *sh, x as f32 * 0.5 - 0.25, y as f32 * 0.5 - 0.25), amount)).collect::<Vec<V3>>());
    rgb.copy_from_slice(&rows.into_iter().flatten().collect::<Vec<V3>>());
}

fn tap(s: &[V3], w: usize, h: usize, x: f32, y: f32) -> V3 {
    let (x, y) = (x.clamp(0.0, w as f32 - 1.0), y.clamp(0.0, h as f32 - 1.0));
    let (i, j) = (x as usize, y as usize);
    let (i1, j1) = ((i + 1).min(w - 1), (j + 1).min(h - 1));
    let (u, v) = (x - i as f32, y - j as f32);
    lerp(lerp(s[j * w + i], s[j * w + i1], u), lerp(s[j1 * w + i], s[j1 * w + i1], u), v)
}

fn weather(a: &Value, fr: &mut Frame, set: &Setup, l: &[Lantern]) {
    let s = &a["snow"];
    fall(fr, set, l, &Fall { amount: args::f(s, "amount", 0.0), size: args::f(s, "size", 0.008), wind: v3(s, "wind", [0.3, -1.0, 0.1]), far: args::f(s, "far", 26.0), sky: v3(s, "sky", [0.05; 3]), moon: v3(s, "moon", [0.0; 3]), seed: args::f(a, "seed", 1.0) as i32 });
}

fn quick(st: &Stage, a: &Value) -> Result<(Tex, Value), ApiError> {
    let t0 = Instant::now();
    let c = camera(a)?;
    let size = args::floats(a, "size");
    let (w, h) = (size.first().map_or(640, |x| *x as u32).clamp(8, 1600), size.get(1).map_or(360, |x| *x as u32).clamp(8, 1600));
    let ids: Vec<String> = st.objs.keys().cloned().collect();
    let sc = RScene::quick(st, &ids);
    let cam = crate::cam::Cam { pos: c.pos, fwd: c.fwd, right: c.right, up: c.up, tan_half: c.tan_half, ortho: c.ortho };
    let world = crate::space::World::of(st);
    let look = crate::panel::Look { st, w: &world, sc: &sc, lo: sc.lo, hi: sc.hi };
    let img = crate::panel::shaded(&look, &cam, 1e-3, w, h, crate::view::Mode::Lit);
    Ok((img, json!({"device": "quick", "size": [w, h], "ms": (t0.elapsed().as_secs_f64() * 1000.0).round()})))
}

fn shoot(st: &Stage, a: &Value) -> Result<(Tex, Value), ApiError> {
    let t0 = Instant::now();
    let ids = st.pick(&[])?;
    let posed = posed_at(st, a, &ids, 0.0)?;
    let mut sc = RScene::staged(st, &ids, &posed, floor(a));
    let size = args::floats(a, "size");
    let (w, h) = (size.first().map_or(1280, |x| *x as u32).clamp(8, 8192), size.get(1).map_or(720, |x| *x as u32).clamp(8, 8192));
    let mut set = setup(a, camera(a)?);
    let furs = sc.comb(st, &posed, &[set.cam], h);
    let (view, env) = crate::photo::View::light(&a["photo"])?.unzip();
    set.sky.map = env.map(std::sync::Arc::new);
    let view = view.filter(|_| args::b(&a["photo"], "show", true));
    let r = |x: f64| (x * 1000.0).round();
    let m = &a["mats"];
    if m.is_object() || a["toon"].is_object() || a["sheet"].is_object() {
        let n = sc.sc.mats.len() - a["floor"].is_object() as usize;
        crate::drawing::plain(&mut sc, n, m.is_object().then(|| (v3(m, "rgb", [0.6; 3]), args::f(m, "rough", 0.8))));
    }
    let drawn = if a["toon"].is_object() { Some(crate::drawing::cartoon(a, &sc, &set, ids.len() as u32 + 1, w, h)) } else if a["sheet"].is_object() { Some(crate::drawing::sheet(a, &sc, &set, w, h)) } else { None };
    if let Some(img) = drawn {
        return Ok((img, json!({"device": "cpu", "size": [w, h], "tris": sc.tris(), "ms": r(t0.elapsed().as_secs_f64())})));
    }
    if crate::style::flat(&a["style"]) {
        let card = crate::gpu::guard(|| Ok((crate::gpu::live(&Shot::new(&sc.sc, &set), &sc, &[], &[], &[], w, h)?, crate::gpu::describe()?))).ok();
        if card.is_some() { sc.sc.stretch(&sc.coats) } else { sc.sc.dress(&sc.coats) }
        let v = crate::style::View { card: card.as_ref().map(|c| &c.0), sc: &sc.sc, set: &set, floor: if a["floor"].is_object() { ids.len() as u32 + 1 } else { u32::MAX }, size: (w, h), seed: args::u(a, "seed", 1), time: 0.0, at: None };
        let crate::style::Drawn { rgb, told, .. } = crate::style::draw(&v, &a["style"], &mut Default::default());
        return Ok((crate::style::picture(&rgb, w, h), json!({"device": card.as_ref().map_or("cpu", |c| &c.1), "size": [w, h], "tris": sc.tris(), "ms": r(t0.elapsed().as_secs_f64()), "changed": told})));
    }
    let g = &a["glow"];
    let mut lights = lantern::find(&sc, args::f(g, "gain", 0.0), args::u(g, "most", 1600) as usize);
    set.lamps.extend(lights.iter().map(Lantern::lamp));
    if !lights.is_empty() {
        sc.sc.mats.iter_mut().filter(|m| m.emit > 0.0 || m.emit_rgb.iter().any(|x| *x > 0.0)).for_each(|m| m.casts = false);
    }
    lantern::look_from(&mut lights, &sc, set.cam.pos);
    let aim = |sc: &RScene| -> (u32, bool, u32, Option<f32>) { (args::u(a, "bounces", if sc.sc.mats.iter().any(|m| m.transmit > 0.0) { 16 } else { 5 }).min(32), lights.is_empty(), args::u(a, "seed", 1), view.as_ref().map(|_| args::f(&a["photo"], "low", 0.0))) };
    fn shot<'s>(sc: &'s RScene, set: &'s Setup, (bounces, glow, seed, catcher): (u32, bool, u32, Option<f32>)) -> Shot<'s> {
        Shot { bounces, backdrop: false, glow, seed, catcher, ..Shot::new(&sc.sc, set) }
    }
    let spp = args::u(a, "spp", 256).clamp(1, 65536);
    let built = t0.elapsed().as_secs_f64();
    crate::voice::lap("成片:场景摆好");
    let on_gpu = || crate::gpu::guard(|| Ok((crate::gpu::describe()?, crate::gpu::render(&shot(&sc, &set, aim(&sc)), &sc, w, h, spp)?.0)));
    let wet = if st.pools.is_empty() { None } else {
        let mut b = a.clone();
        (b["cam"], b["bounces"]) = (json!([a["cam"], a["cam"]]), json!(args::u(a, "bounces", 8)));
        Some(crate::reel::one(st, set.clone(), view.is_none(), &b, (w, h), spp)?)
    };
    let (device, fr, why) = if let Some((fr, device, why)) = wet { (device, fr, why) } else { match on_gpu() {
        Ok((d, f)) => (d, f, None),
        Err(e) => {
            crate::voice::err(format!("Rendering this image on the CPU, which is much slower: {e}"));
            sc.sc.dress(&sc.coats);
            ("cpu".to_string(), frame::render_ex(&shot(&sc, &set, aim(&sc)), w, h, spp.min(64), None).0, Some(format!("Using the CPU with at most 64 samples per pixel: {e}")))
        }
    } };
    let traced = t0.elapsed().as_secs_f64();
    crate::voice::lap("成片:光线追踪");
    let mut fr = clean(fr, &set, view.as_ref(), ((spp as f32 - 96.0) / 480.0).clamp(0.0, 0.4));
    if view.is_none() {
        behind(a, &mut fr, &set.cam);
    }
    lantern::haze(&mut fr, &set, &lights, args::f(&a["fog"], "air", 0.0));
    weather(a, &mut fr, &set, &lights);
    bloom(&mut fr.rgb, w as usize, h as usize, args::f(&a["display"], "bloom", 0.0));
    let auto = display::meter(&fr, set.display.auto);
    let auto = args::floats(&a["display"], "auto_range").get(..2).map_or(auto, |r| auto.clamp(r[0], r[1]));
    let mut shown = display::present(&fr, &set.display, &set.cam, auto);
    let told = crate::style::after(&mut shown, w as usize, &a["style"], (args::u(a, "seed", 1), 0.0), None);
    let mut img = Tex::new(w, h, true);
    for (px, c) in img.px.chunks_exact_mut(4).zip(&shown) {
        px.copy_from_slice(&[crate::color::to_byte(c[0]), crate::color::to_byte(c[1]), crate::color::to_byte(c[2]), 255]);
    }
    let mut out = json!({"device": device, "size": [w, h], "spp": spp, "tris": sc.tris(), "lamps": lights.len(), "exposure": fm::roundf(auto * 100.0) / 100.0, "ms": r(t0.elapsed().as_secs_f64()), "spent": {"scene": r(built), "trace": r(traced - built), "post": r(t0.elapsed().as_secs_f64() - traced)}});
    out["changed"] = told;
    if !sc.coats.is_empty() {
        out["fur"] = furs;
    }
    if let Some(e) = why {
        out["fallback"] = json!(e);
    }
    Ok((img, out))
}

pub fn register(reg: &mut Registry) {
    reg.command("style.pack", "记下场景用的风格包(scene.style 用的),写进 GLB 给网页查看器", |ctx, a| {
        crate::stage::stage(ctx).style = a["style"].clone();
        Ok(json!({"style": a["style"]["name"]}))
    }).open().inner();
    reg.command("film.still", "照一套布景出一张成片(render(…) 用的)", |ctx, a| {
        let path = args::path(a, "path")?;
        let (img, mut out) = if a["quick"] == true { quick(ctx.get::<Stage>(), a)? } else { shoot(ctx.get::<Stage>(), a)? };
        let (cam, asp) = (camera(a)?, img.w as f32 / img.h as f32);
        out["cells"] = json!([{"rect": [0, 0, img.w, img.h], "lens": crate::imprint::lens(&|x, y| cam.ray(x, y, asp))}]);
        crate::cmd_io::save_png(&path, &img)?;
        out["path"] = json!(path.display().to_string());
        Ok(out)
    }).open().inner().readonly();
}
