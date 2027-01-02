use super::{View, draw};
use crate::args;
use crate::reel_cast::{Cast, Slow};
use crate::reel_out::{Enc, bytes, paste, thumb};
use crate::reel_watch::Watch;
use crate::stage::Tex;
use engine_api::{ApiError, Value, json};
use engine_core_trace::{Camera, Frame, Setup, Shot};
use std::time::Instant;

pub struct Take<'a> {
    pub size: (u32, u32),
    pub many: usize,
    pub fps: f32,
    pub from: f32,
    pub eye: &'a dyn Fn(f32) -> Camera,
}

pub fn shoot(mut cast: Cast, mut set: Setup, a: &Value, t: &Take) -> Result<Value, ApiError> {
    let t0 = Instant::now();
    let path = args::path(a, "path")?;
    let (w, h) = t.size;
    let style = &a["style"];
    let hold = args::u(&style["shade"], "hold", 1).clamp(1, 12) as usize;
    let wide = args::u(a, "thumb", 384);
    let names = cast.ids.clone();
    let mut watch = Watch::new(&cast, &args::strs(a, "subject"), t.fps);
    let mut card = None;
    let mut device = "cpu".to_string();
    if args::s(a, "device", "auto") != "cpu" {
        let (hair, parts) = (cast.hair(t.from)?, cast.parts());
        if let Ok(x) = crate::gpu::guard(|| Ok((crate::gpu::live(&Shot::new(&cast.sc.sc, &set), &cast.sc, &hair, &parts, &cast.live(), w, h)?, crate::gpu::describe()?))) {
            (card, device) = (Some(x.0), x.1);
        }
    }
    let mut slow = Slow::new(&cast);
    let mut hand = super::Hand::default();
    let lit = crate::reel_skin::Lit::new(&set, &a["lights"]);
    let mut enc = Enc::new(&path, w, h, t.fps, 12, false)?;
    let picks = [t.many / 12, t.many / 2, t.many - 1 - t.many / 12];
    let (mut thumbs, mut told, mut last): (Vec<Tex>, Vec<String>, Option<Vec<u8>>) = (Vec::new(), Vec::new(), None);
    for f in 0..t.many {
        let now = t.from + f as f32 / t.fps;
        if last.is_none() || f % hold == 0 {
            set.cam = (t.eye)(f as f32);
            set.cam.aperture = 0.0;
            set.time = now;
            lit.shine(&mut set, now);
            let (eye, oops) = ((&set.cam, w as f32 / h as f32), |e: String| ApiError::new("gpu", e));
            let (at, own) = match &mut card {
                Some(l) => {
                    let keys = cast.keys(&[now])?;
                    l.keys(&keys).map_err(oops)?;
                    let at = crate::reel_fast::place(l, &mut cast, &keys, now, eye)?;
                    l.aim(&Shot::new(&cast.sc.sc, &set)).map_err(oops)?;
                    (at, None)
                }
                None => {
                    cast.paint(now);
                    let (at, _, tris) = cast.step(now, true, Some(eye))?;
                    let mut sc = slow.scene(&cast, &tris);
                    sc.dress(&cast.coats(now)?);
                    (at, Some(sc))
                }
            };
            let d = draw(&View { sc: own.as_ref().unwrap_or(&cast.sc.sc), set: &set, floor: u32::MAX, size: (w, h), seed: 1, time: now, at: Some(&at), card: card.as_ref() }, style, &mut hand);
            for x in d.told.as_array().into_iter().flatten().filter_map(Value::as_str) {
                if !told.iter().any(|y| y == x) {
                    told.push(x.into());
                }
            }
            let fr = Frame { w, h, rgb: Vec::new(), alpha: Vec::new(), albedo: Vec::new(), normal: Vec::new(), depth: d.depth, id: d.id };
            watch.see(&crate::reel_watch::Sight::of(&fr), d.rgb.iter().copied(), &set.cam, &at);
            last = Some(bytes(&d.rgb, w));
        }
        let px = last.as_ref().expect("a drawn frame");
        for _ in picks.iter().filter(|p| **p == f) {
            thumbs.push(thumb(px, w, h, wide));
        }
        enc.put(px)?;
    }
    enc.end()?;
    let (tw, th) = (thumbs[0].w, thumbs[0].h);
    let mut strip = Tex::new(tw * 3 + 8, th, true);
    strip.px.fill(255);
    thumbs.iter().take(3).enumerate().for_each(|(i, x)| paste(&mut strip, x, i as u32 * (tw + 4), 0));
    let pic = path.with_extension("png");
    crate::cmd_io::save_png(&pic, &strip)?;
    let mut issues = watch.tell(&names);
    issues.extend(told);
    if !cast.st.plumes.is_empty() {
        issues.push("Smoke and fire are left out: drawn styles do not show them yet. Use the realistic style for this shot".into());
    }
    Ok(json!({"path": path.display().to_string(), "passes": [pic.display().to_string()], "device": device, "frames": t.many, "secs": t.many as f32 / t.fps, "issues": issues, "style": style["name"], "ms": t0.elapsed().as_millis() as u64}))
}
