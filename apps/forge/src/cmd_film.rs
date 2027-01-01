use crate::args;
use crate::cam;
use crate::scene::RScene;
use crate::stage::{Stage, Tex};
use engine_api::{ApiError, Registry, Value, json};
use engine_core_mesh::v::*;
use engine_core_trace::{Frame, Setup, Shot, display, frame, post};
use std::collections::BTreeMap;
use std::time::Instant;

pub(crate) fn posed_at(st: &Stage, a: &Value, ids: &[String], t: f32) -> Result<BTreeMap<String, (Vec<V3>, Vec<V3>)>, ApiError> {
    if let Some(cn) = a["clip"].as_str() {
        let clip = st.clip(cn)?;
        let mut poses = BTreeMap::new();
        if !clip.rig.is_empty() {
            poses.insert(clip.rig.clone(), clip.pose(st.rig(&clip.rig)?, t));
        }
        return Ok(crate::morph::posed_with(st, ids, &poses, &crate::morph::clip_weights(clip, t)));
    }
    if ids.iter().any(|i| st.objs.get(i).is_some_and(|o| o.mesh.morphs.iter().any(|m| m.weight != 0.0))) {
        return Ok(crate::morph::posed_with(st, ids, &BTreeMap::new(), &BTreeMap::new()));
    }
    Ok(BTreeMap::new())
}

struct Ran {
    fr: Frame,
    rays: u64,
    device: String,
    fallback: Option<String>,
}

fn device_default() -> &'static str {
    if crate::studio::on() { "auto" } else { "cpu" }
}

fn gpu_block(a: &Value, adaptive: bool, direct: engine_core_trace::lobes::Direct) -> Option<ApiError> {
    if adaptive {
        return Some(ApiError::bad_args("device: gpu does not support adaptive sampling").hint("Remove adaptive or use device: cpu"));
    }
    (direct != engine_core_trace::lobes::Direct::Mis).then(|| ApiError::bad_args("device: gpu supports only direct: mis").with("direct", a["direct"].clone()).hint("Remove direct or use device: cpu"))
}

pub(crate) fn rgb(a: &Value, key: &str, default: V3) -> Result<V3, ApiError> {
    let c = args::color(a, key, [default[0], default[1], default[2], 1.0])?;
    Ok([c[0], c[1], c[2]])
}

fn render_all(set: &Setup, scenes: &[RScene], a: &Value, w: u32, h: u32, spp: u32, toon: bool) -> Result<Ran, ApiError> {
    let direct = engine_core_trace::lobes::Direct::parse(args::s(a, "direct", "mis")).ok_or_else(|| args::bad("direct", "must be mis, lamp or bsdf", &a["direct"]))?;
    let sobol = match args::s(a, "sampler", "sobol") {
        "sobol" => true,
        "pcg" => false,
        _ => return Err(args::bad("sampler", "must be sobol or pcg", &a["sampler"])),
    };
    let catcher = match &a["catcher"] {
        Value::Bool(true) => Some(scenes[0].lo[1]),
        Value::Number(n) => Some(n.as_f64().unwrap_or(0.0) as f32),
        _ => None,
    };
    let backdrop = !(args::b(a, "transparent", false) || a["plate"].is_string() || catcher.is_some());
    fn shot_of<'s>(sc: &'s RScene, set: &'s Setup, a: &Value, i: usize, catcher: Option<f32>, backdrop: bool, direct: engine_core_trace::lobes::Direct, sobol: bool) -> Shot<'s> {
        let mut s = Shot::new(&sc.sc, set);
        (s.bounces, s.catcher, s.backdrop, s.direct, s.sobol) = (args::u(a, "bounces", 4).min(32), catcher, backdrop, direct, sobol);
        s.seed = args::u(a, "seed", 1).wrapping_add(i as u32 * 7919);
        s
    }
    if toon {
        let o = crate::toon::Toon { bands: args::u(a, "bands", 3).clamp(1, 16), outline: args::f(a, "outline", 1.5).max(0.0), line: rgb(a, "line", [0.004, 0.003, 0.004])?, rim: args::f(a, "rim", 0.25), ambient: args::f(a, "ambient", 0.6), aa: args::u(a, "aa", 2), crease: args::f(a, "crease", 50.0), thin: 1.0, flat: None, ground: 0 };
        let fr = crate::toon::render(&shot_of(&scenes[0], set, a, 0, catcher, backdrop, direct, sobol), &scenes[0], w, h, &o);
        return Ok(Ran { fr, rays: (w * h) as u64, device: "cpu".into(), fallback: None });
    }
    let adaptive = a["adaptive"].as_object().map(|_| (args::u(&a["adaptive"], "min", 16).max(1), args::f(&a["adaptive"], "tol", 0.02).max(1e-4))).or(if a["adaptive"].as_bool() == Some(true) { Some((16, 0.02)) } else { None });
    let n = scenes.len() as u32;
    let each = (spp / n).max(1);
    let on_gpu = || -> Result<Ran, String> {
        let device = crate::gpu::describe()?;
        let (mut frames, mut rays) = (Vec::new(), 0u64);
        for (i, sc) in scenes.iter().enumerate() {
            let (f, r) = crate::gpu::render(&shot_of(sc, set, a, i, catcher, backdrop, direct, sobol), sc, w, h, each)?;
            rays += r;
            frames.push(f);
        }
        Ok(Ran { fr: Frame::average(frames).expect("至少一份场景"), rays, device, fallback: None })
    };
    let block = gpu_block(a, adaptive.is_some(), direct);
    let fallback = match args::s(a, "device", device_default()) {
        "cpu" => None,
        "gpu" => return block.map_or_else(|| on_gpu().map_err(|e| ApiError::new("gpu", e)), Err),
        "auto" => match block {
            Some(e) => Some(format!("Using the CPU: {}", e.msg)),
            None => match crate::gpu::guard(on_gpu) {
                Ok(r) => return Ok(r),
                Err(e) => Some(format!("Using the CPU: {e}")),
            },
        },
        _ => return Err(args::bad("device", "must be \"auto\", \"cpu\" or \"gpu\"", &a["device"])),
    };
    let (mut frames, mut rays) = (Vec::new(), 0u64);
    for (i, sc) in scenes.iter().enumerate() {
        let (f, r) = frame::render_ex(&shot_of(sc, set, a, i, catcher, backdrop, direct, sobol), w, h, each, adaptive);
        rays += r;
        frames.push(f);
    }
    Ok(Ran { fr: Frame::average(frames).expect("至少一份场景"), rays, device: "cpu".into(), fallback })
}

fn setup_for(ctx: &engine_api::Ctx, a: &Value, sc: &RScene, w: u32, h: u32) -> Result<Setup, ApiError> {
    let mut set = crate::runtime::setup(ctx);
    if let Some(n) = a["ref"].as_str() {
        let c = crate::cmd_ref::get(ctx.get::<Stage>(), n)?.cam;
        let (aperture, focus) = (set.cam.aperture, dist(c.pos, mul(add(sc.lo, sc.hi), 0.5)));
        set.cam = engine_core_trace::Camera { pos: c.pos, fwd: c.fwd, right: c.right, up: c.up, tan_half: c.tan_half, ortho: None, shift: [0.0; 2], aperture, focus };
    } else if let Some(v) = a["view"].as_str() {
        let c = cam::named(v, sc.lo, sc.hi, w as f32 / h as f32)?;
        let (aperture, _) = (set.cam.aperture, set.cam.focus);
        set.cam = engine_core_trace::Camera { pos: c.pos, fwd: c.fwd, right: c.right, up: c.up, tan_half: c.tan_half, ortho: c.ortho, shift: [0.0; 2], aperture, focus: dist(c.pos, mul(add(sc.lo, sc.hi), 0.5)) };
    }
    Ok(set)
}

fn shoot(ctx: &engine_api::Ctx, st: &Stage, a: &Value, time: Option<f32>) -> Result<(Tex, Value, Vec<(&'static str, Tex)>), ApiError> {
    let t0 = Instant::now();
    let mut ids = st.pick(&args::strs(a, "ids"))?;
    ids.sort();
    let t = time.unwrap_or(args::f(a, "time", 0.0));
    let shutter = args::f(a, "shutter", 0.0).max(0.0);
    let sub = if shutter > 0.0 && a["clip"].is_string() { args::u(a, "blur_steps", 5).clamp(2, 64) } else { 1 };
    let mut scenes = Vec::with_capacity(sub as usize);
    for i in 0..sub {
        let tt = if sub > 1 { t + shutter * (i as f32 / (sub - 1) as f32 - 0.5) } else { t };
        let posed = posed_at(st, a, &ids, tt)?;
        let mut sc = RScene::staged(st, &ids, &posed, None);
        if !sc.pelts.is_empty() {
            let size = args::floats(a, "size");
            let (w, h) = (size.first().map_or(960, |x| *x as u32), size.get(1).map_or(540, |x| *x as u32));
            let cam = setup_for(ctx, a, &sc, w, h)?.cam;
            sc.comb(st, &posed, &[cam], h, 0.7);
            let coats = sc.coats.clone();
            sc.sc.dress(&coats);
        }
        scenes.push(sc);
    }
    let thin = args::f(a, "thin", engine_core_trace::scene::THIN).clamp(0.0, 1.0);
    scenes.iter_mut().for_each(|s| s.sc.set_thin(thin));
    let size = args::floats(a, "size");
    let (w, h) = (size.first().map(|x| *x as u32).unwrap_or(960).clamp(8, 8192), size.get(1).map(|x| *x as u32).unwrap_or(540).clamp(8, 8192));
    let set = setup_for(ctx, a, &scenes[sub as usize / 2], w, h)?;
    let spp = args::u(a, "spp", 64).clamp(1, 65536);
    let toon = args::s(a, "style", "path") == "toon";
    let Ran { mut fr, rays, device, fallback } = render_all(&set, &scenes, a, w, h, spp, toon)?;
    let dn = match &a["denoise"] { Value::Bool(true) => 1.0, Value::Number(n) => n.as_f64().unwrap_or(0.0) as f32, _ => 0.0 };
    if dn > 0.0 {
        let own = fr.albedo.clone();
        if !toon {
            set.veil(&set.cam, &mut fr);
        }
        post::denoise(&mut fr, dn, 0);
        fr.albedo = own;
    }
    let auto = display::meter(&fr, set.display.auto);
    if let Some(p) = a["path"].as_str().filter(|p| p.ends_with(".exr")) {
        crate::cmd_io::write_file(std::path::Path::new(p), &crate::exr::bytes(&fr.rgb, w, h))?;
    }
    let shown: Vec<V3> = if toon { fr.rgb.iter().map(|c| c.map(|x| x.clamp(0.0, 1.0))).collect() } else { display::present(&fr, &set.display, &set.cam, auto) };
    let (transparent, plate) = (args::b(a, "transparent", false), a["plate"].as_str());
    let back: Option<Tex> = match plate {
        Some(p) => {
            let bytes = std::fs::read(p).map_err(|e| crate::cmd_io::io_err("read background", std::path::Path::new(p), e))?;
            let im = engine_assets::img::decode(&bytes).map_err(|e| ApiError::new("bad_file", e))?;
            if (im.width, im.height) != (w, h) {
                return Err(ApiError::bad_args(format!("The backdrop is {} × {} but the image is {w} × {h}. They must match", im.width, im.height)).hint("Set size to the backdrop size"));
            }
            Some(Tex { w, h, px: im.data, srgb: true })
        }
        None => None,
    };
    let mut img = Tex::new(w, h, true);
    let (lut, to_byte) = (crate::color::lut(), crate::color::to_byte);
    for i in 0..(w * h) as usize {
        let (c, al) = (shown[i], fr.alpha[i].clamp(0.0, 1.0));
        let px = match (&back, transparent) {
            (Some(b), _) => {
                let bg = [lut[b.px[i * 4] as usize], lut[b.px[i * 4 + 1] as usize], lut[b.px[i * 4 + 2] as usize]];
                let o = madd(c, bg, 1.0 - al);
                [to_byte(o[0]), to_byte(o[1]), to_byte(o[2]), 255]
            }
            (None, true) => {
                let k = if al > 1e-4 { 1.0 / al } else { 0.0 };
                [to_byte(c[0] * k), to_byte(c[1] * k), to_byte(c[2] * k), (al * 255.0 + 0.5) as u8]
            }
            _ => [to_byte(c[0]), to_byte(c[1]), to_byte(c[2]), 255],
        };
        img.px[i * 4..i * 4 + 4].copy_from_slice(&px);
    }
    let extra = crate::cmd_film_pass::passes(a, &fr)?;
    let sc = &scenes[sub as usize / 2];
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    let cover = fr.alpha.iter().filter(|x| **x > 0.5).count() as f32 / (w * h) as f32;
    let near_far = fr.depth.iter().zip(&fr.id).filter(|(_, id)| **id > 0).fold((f32::INFINITY, 0f32), |(lo, hi), (d, _)| (lo.min(*d), hi.max(*d)));
    let mut out = json!({"device": device, "size": [w, h], "spp": spp, "rays_per_px": rays as f64 / (w as f64 * h as f64), "tris": sc.tris(), "ms": ms.round(), "covered": cover, "exposure": auto, "depth_range": if near_far.0.is_finite() { json!([near_far.0, near_far.1]) } else { Value::Null }, "objects": sc.names.iter().enumerate().map(|(i, n)| json!([i + 1, n])).collect::<Vec<_>>()});
    if let Some(f) = fallback {
        out["fallback"] = json!(f);
    }
    Ok((img, out, extra))
}

pub fn register(reg: &mut Registry) {
    reg.command("film.render", "离线出一张图(路径追踪;CPU,或 device: gpu)。相机、灯、环境、雾、背景、曝光都用世界里现在的(camera.look、light.*、fog.set、render.set),材质用 mat.set 的参数,和游戏里同一套。clip + time = 先摆姿势;view = 换成框住物体的现成机位。同样的参数出的图逐字节相同", |ctx, a| {
        let mut path = args::path(a, "path")?;
        let ctx: &engine_api::Ctx = ctx;
        let (img, mut out, extra) = shoot(ctx, ctx.get::<Stage>(), a, None)?;
        if path.extension().is_some_and(|e| e == "exr") {
            path.set_extension("png");
        }
        crate::cmd_io::save_png(&path, &img)?;
        out["path"] = json!(path.display().to_string());
        let mut names = Vec::new();
        for (name, t) in extra {
            let p = path.with_extension(format!("{name}.png"));
            crate::cmd_io::save_png(&p, &t)?;
            names.push(p.display().to_string());
        }
        out["passes"] = json!(names);
        out["hash"] = json!(format!("{:016x}", crate::fnv(&img.px)));
        Ok(out)
    })
    .arg("path", "string", "存到哪(.png;给 .exr 就另存一份半精度线性的高动态范围图,给后期用)")
    .opt("ids", "string | string[]", "全部", "画哪些物体")
    .opt("size", "[number, number]", "[960, 540]", "画面的 [宽, 高](像素)")
    .opt("spp", "number", "64", "每个像素几条光路(越多越不花,越慢)")
    .opt("bounces", "number", "4", "光至多弹几次")
    .opt("thin", "number", "0.3", "薄片(双面又镂空的材质:叶、纸)透到背面去的那一份(0 … 1;同 render.trace)")
    .opt("view", "string", "无(用世界的相机:camera.look)", "换成现成的机位、把要画的东西整个框进画面:iso / iso2 / front / back / left / right / top / bottom / az<方位角>el<仰角>")
    .opt("ref", "string", "无", "用 ref.solve 解出的那张参考图的相机(size 照原图的宽高比给)")
    .opt("clip", "string", "无", "先按这段动作摆姿势")
    .opt("time", "number", "0", "动作里的哪一刻(秒)")
    .opt("transparent", "boolean", "false", "透明底(PNG 带不透明度)")
    .opt("catcher", "boolean | number", "false", "只接影子的地面:true = 放在最低点,给数 = 放在这个高度")
    .opt("plate", "string", "无", "背景板图片(和 size 一样大):前景和影子叠上去")
    .opt("passes", "string[]", "无", "另出的辅助图:albedo、normal、depth、id")
    .opt("seed", "number", "1", "随机数的种子")
    .opt("direct", "string", "\"mis\"", "直接光怎么估:mis = 灯那一头和材质那一头按幂次规则分权重;lamp / bsdf = 只靠一头(核对用,三种收敛到同一张图;只在 CPU 上)")
    .opt("sampler", "string", "\"sobol\"", "随机数:sobol = 低差异序列(同样的采样数噪点少);pcg = 伪随机数。CPU、显卡同一串")
    .opt("device", "\"auto\" | \"cpu\" | \"gpu\"", if crate::studio::on() { "\"auto\"" } else { "\"cpu\"" }, "auto = 显卡能用就用、不能用自动退 CPU(返回的 device 是实际用的那个,退了的话 fallback 写为什么);cpu;gpu(不能用就报错。显卡光线查询;同一套材质、灯、相机,降噪等后期照旧在 CPU 上;同一台机器同一个驱动逐位相同,换机器不保证;不支持 adaptive)")
    .opt("denoise", "boolean | number", "false", "降噪(借底色 / 法线 / 深度 / 物体号辅助图的边缘保持滤波;给数 = 强度,true = 1):少几倍采样也干净")
    .opt("adaptive", "boolean | {min?: number, tol?: number}", "false", "按噪点自动增减采样:至少 min 条(16),亮度的标准误差小于 tol(0.02)× 均值就停,难的地方打满 spp")
    .opt("shutter", "number", "0", "运动模糊:快门开几秒(要给 clip;在 time 前后各一半)")
    .opt("blur_steps", "number", "5", "运动模糊:快门里取几个时刻")
    .opt("style", "string", "\"path\"", "path = 路径追踪;toon = 卡通(分级明暗 + 描线 + 轮廓亮边,不跑路径追踪)")
    .opt("bands", "number", "3", "toon:明暗分几级")
    .opt("outline", "number", "1.5", "toon:描线多宽(像素;0 = 不描)")
    .opt("line", "[number, number, number] | string", "近黑", "toon:线的颜色")
    .opt("rim", "number", "0.25", "toon:轮廓亮边的强度")
    .opt("ambient", "number", "0.6", "toon:天光当环境光的倍数")
    .opt("aa", "number", "2", "toon:抗锯齿(每边几倍)")
    .ret("{path: string, device: string, fallback?: string, size: [number, number], spp: number, rays_per_px: number, tris: number, ms: number, covered: number, exposure: number, objects: [number, string][], passes: string[], hash: string}")
    .readonly()
    .example(r#"{"path": "shot.png", "size": [1280, 720], "spp": 128, "catcher": true}"#);

    reg.command("film.frames", "按一段动作逐帧出图:存成 <dir>/f_0001.png …(参数同 film.render,另加 clip 必填、fps、from、to)", |ctx, a| {
        let ctx: &engine_api::Ctx = ctx;
        let st = ctx.get::<Stage>();
        let dir = args::path(a, "dir")?;
        let clip = st.clip(args::s(a, "clip", ""))?;
        let fps = args::f(a, "fps", 24.0).clamp(1.0, 240.0);
        let (from, to) = (args::f(a, "from", 0.0), args::f(a, "to", clip.duration));
        let n = (((to - from) * fps).round().max(0.0) as u32 + 1).min(100_000);
        let t0 = Instant::now();
        for k in 0..n {
            let (img, _, _) = shoot(ctx, st, a, Some(from + k as f32 / fps))?;
            crate::cmd_io::save_png(&dir.join(format!("f_{:04}.png", k + 1)), &img)?;
        }
        Ok(json!({"dir": dir.display().to_string(), "frames": n, "fps": fps, "ms": (t0.elapsed().as_secs_f64() * 1000.0).round()}))
    })
    .arg("dir", "string", "帧存到哪个目录")
    .arg("clip", "string", "动作片段")
    .opt("fps", "number", "24", "每秒几帧")
    .opt("from", "number", "0", "从片段的哪一刻开始(秒)")
    .opt("to", "number", "片段的末尾", "到哪一刻")
    .open()
    .ret("{dir: string, frames: number, fps: number, ms: number}")
    .readonly()
    .example(r#"{"dir": "frames", "clip": "trot", "fps": 12, "size": [640, 360], "spp": 32, "catcher": true}"#);

    crate::cmd_film_pass::register_video(reg);
}
