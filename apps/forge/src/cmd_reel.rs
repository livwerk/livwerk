use crate::args;
use crate::digest::{Hash, Sink};
use crate::reel_out::{Bit, join, measure, paste, peek};
use crate::reel_post::Post;
use crate::stage::{Stage, Tex, stage};
use engine_api::{ApiError, Registry, json};
use engine_core_trace::Setup;
use std::sync::Arc;

fn mark(s: &Setup) -> String {
    let mut h = Hash::default();
    h.text(&format!("{:?}{:?}{:?}{:?}{:?}", s.lamps, s.sky.env, s.backdrop, s.fog, s.display));
    if let Some(e) = &s.sky.map {
        h.text(&format!("{} {} {:?} {}", e.w, e.h, e.cs, e.power));
        e.px.iter().flatten().for_each(|x| h.word(x.to_bits()));
    }
    format!("{:032x}", h.end())
}

fn read(p: &std::path::Path) -> Result<Tex, ApiError> {
    let b = std::fs::read(p).map_err(|e| crate::cmd_io::io_err("read image", p, e))?;
    let im = engine_assets::img::decode(&b).map_err(|e| ApiError::new("bad_file", e))?;
    Ok(Tex { w: im.width, h: im.height, px: im.data, srgb: true })
}

fn row(b: &Bit, from: f32, (w, h): (u32, u32)) -> Result<Tex, ApiError> {
    let (tw, th) = (256, 256 * h / w.max(1));
    let mut t = Tex::new(tw * 3 + 8, th, true);
    t.px.fill(255);
    for i in 0..3 {
        paste(&mut t, &peek(&b.path, from + b.secs * (0.08 + 0.42 * i as f32), (tw, th))?, i * (tw + 4), 0);
    }
    Ok(t)
}

pub fn register(reg: &mut Registry) {
    reg.command("film.clip", "Length and size of a video file", |_, a| {
        let m = measure(&args::path(a, "path")?.display().to_string())?;
        Ok(json!({"secs": m.secs, "size": [m.size.0, m.size.1]}))
    }).open().inner().aside();

    reg.command("film.mark", "记下此刻的灯、天光、背景、雾,给 film.shot 用", |ctx, a| {
        let s = crate::runtime::setup(ctx);
        let (mut hash, auto) = (mark(&s), s.display.auto);
        let st = stage(ctx);
        let p = &a["photo"];
        let view = match p["path"].as_str() {
            Some(path) => {
                if !st.photos.contains_key(path) {
                    st.photos.insert(path.to_string(), Arc::new(crate::photo::Photo::load(std::path::Path::new(path))?));
                }
                hash += &p.to_string();
                Some(crate::photo::View::of(st.photos[path].clone(), p))
            }
            None => None,
        };
        st.looks.push((Arc::new(s), view));
        Ok(json!({"look": st.looks.len() - 1, "hash": hash, "auto": auto}))
    }).open().inner().aside();

    reg.command("clip.lamps", "Names of the lights, in order", |ctx, _| {
        Ok(json!({"lamps": crate::runtime::names(ctx)}))
    }).open().inner().readonly();

    reg.command("film.shot", "拍一个镜头存成视频(shot(…) 用的)", |ctx, a| {
        let st = ctx.get::<Stage>();
        let (set, view) = st.looks.get(args::u(&a["look"], "look", 0) as usize).cloned().ok_or_else(|| ApiError::bad_args("Run film.mark first"))?;
        crate::reel::shoot(st, (*set).clone(), view, &mark(&set), a)
    }).open().inner().readonly();

    reg.command("film.meter", "量一个镜头开头有多亮,几个镜头用同一个曝光基准(shot(…) 用的)", |ctx, a| {
        let st = ctx.get::<Stage>();
        let (set, view) = st.looks.get(args::u(&a["look"], "look", 0) as usize).cloned().ok_or_else(|| ApiError::bad_args("Run film.mark first"))?;
        crate::reel::probe(st, (*set).clone(), view, a)
    }).open().inner().readonly();

    reg.command("film.cut", "把几个镜头接成一部片子,出一张分镜图", |ctx, a| {
        let st = stage(ctx);
        args::strs(a, "drop").iter().for_each(|n| drop(st.objs.remove(n)));
        let path = args::path(a, "path")?;
        let l: Vec<Bit> = a["shots"].as_array().into_iter().flatten().map(|s| Bit { path: args::s(s, "path", "").into(), secs: args::f(s, "secs", 1.0), fade: args::f(s, "fade", 0.0), from: s["from"].as_f64().map(|x| x as f32) }).collect();
        if l.is_empty() {
            return Err(args::bad("shots", "No shots", &a["shots"]));
        }
        let s = &a["sound"];
        let sound = s["path"].as_str().map(|p| (p, args::f(s, "from", 0.0), args::f(s, "gain", 1.0)));
        let total = l.iter().map(|b| b.secs).sum::<f32>() - l.iter().skip(1).map(|b| b.fade).sum::<f32>();
        let home = path.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(std::path::Path::new("."));
        let post = if cfg!(target_arch = "wasm32") { Post::default() } else { Post::read(a, home, total)? };
        if !cfg!(target_arch = "wasm32") {
            join(&l, &path, args::f(a, "fps", 24.0), sound, false, &post)?;
        }
        let hdr = args::b(a, "hdr", false).then(|| path.with_extension("hdr.mp4"));
        if let Some(p) = &hdr {
            let wide: Vec<Bit> = l.iter().map(|b| Bit { path: std::path::Path::new(&b.path).with_extension("hdr.mp4").display().to_string(), secs: b.secs, fade: b.fade, from: None }).collect();
            join(&wide, p, args::f(a, "fps", 24.0), sound, true, &post)?;
        }
        post.left.iter().for_each(|p| drop(std::fs::remove_file(p)));
        let rows: Vec<Tex> = l.iter().map(|b| match b.from { Some(from) => row(b, from, post.size.unwrap_or((16, 9))), None => read(&std::path::Path::new(&b.path).with_extension("png")) }).collect::<Result<_, _>>()?;
        let cols = if rows.len() > 5 { 2 } else { 1 };
        let (w, h) = rows.iter().fold((0, 0), |(w, h), r| (w.max(r.w), h.max(r.h)));
        let down = (rows.len() as u32).div_ceil(cols);
        let mut t = Tex::new(cols * w + (cols - 1) * 16, down * (h + 6) - 6, true);
        t.px.fill(255);
        rows.iter().enumerate().for_each(|(i, r)| paste(&mut t, r, i as u32 / down * (w + 16), i as u32 % down * (h + 6)));
        let pic = path.with_extension("png");
        crate::cmd_io::save_png(&pic, &t)?;
        for b in l.iter().filter(|b| b.from.is_none()) {
            let p = std::path::Path::new(&b.path);
            let _ = (std::fs::remove_file(p), std::fs::remove_file(p.with_extension("png")), std::fs::remove_file(p.with_extension("hdr.mp4")));
            let _ = p.parent().map(std::fs::remove_dir);
        }
        let outs: Vec<String> = [Some(&pic), hdr.as_ref()].into_iter().flatten().map(|p| p.display().to_string()).collect();
        Ok(json!({"path": path.display().to_string(), "passes": outs, "film": {"secs": l.iter().map(|b| b.secs).sum::<f32>() - l.iter().skip(1).map(|b| b.fade).sum::<f32>(), "shots": l.len(), "issues": a["issues"], "device": a["device"]}}))
    }).open().inner().aside();
}
