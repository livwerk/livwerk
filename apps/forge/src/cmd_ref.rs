use crate::args;
use crate::cam::Cam;
use crate::cmd_io::{io_err, save_png};
use crate::refcam::{Pose, solve};
use crate::scene::RScene;
use crate::stage::{Stage, Tex, stage};
use engine_api::{ApiError, Registry, Value, json};
use engine_core_mesh::v::*;
use std::collections::BTreeMap;
use std::sync::Arc;

#[derive(Clone)]
pub struct Ref {
    pub img: Arc<Tex>,
    pub cam: Cam,
    pub points: Vec<(V3, [f32; 2])>,
}

const DIGITS: [u16; 10] = [0x7b6f, 0x2c97, 0x73e7, 0x73cf, 0x5bc9, 0x79cf, 0x79ef, 0x7292, 0x7bef, 0x7bcf];

fn blot(t: &mut Tex, x: i32, y: i32, c: [u8; 3]) {
    if x >= 0 && y >= 0 && (x as u32) < t.w && (y as u32) < t.h {
        t.put(x as u32, y as u32, [c[0], c[1], c[2], 255]);
    }
}

pub(crate) fn number(t: &mut Tex, x: i32, y: i32, n: u32, s: i32, c: [u8; 3]) {
    let text = n.to_string();
    for (y0, x0) in (0..5 * s + 2).flat_map(|b| (0..(text.len() as i32 * 4 - 1) * s + 2).map(move |a| (b, a))) {
        blot(t, x + x0 - 1, y + y0 - 1, [0, 0, 0]);
    }
    for (i, ch) in text.bytes().enumerate() {
        let g = DIGITS[(ch - b'0') as usize];
        for b in 0..15 {
            if g >> (14 - b) & 1 == 1 {
                for (dy, dx) in (0..s).flat_map(|p| (0..s).map(move |q| (p, q))) {
                    blot(t, x + (i as i32 * 4 + b % 3) * s + dx, y + (b / 3) * s + dy, c);
                }
            }
        }
    }
}

fn line(t: &mut Tex, a: [f32; 2], b: [f32; 2], c: [u8; 3], thick: i32) {
    let n = ((b[0] - a[0]).abs().max((b[1] - a[1]).abs()) as i32).max(1);
    for i in 0..=n {
        let k = i as f32 / n as f32;
        let (x, y) = ((a[0] + (b[0] - a[0]) * k) as i32, (a[1] + (b[1] - a[1]) * k) as i32);
        for d in 0..thick {
            blot(t, x + d, y, c);
            blot(t, x, y + d, c);
        }
    }
}

fn open(a: &Value) -> Result<Tex, ApiError> {
    let path = args::path(a, "image")?;
    let bytes = std::fs::read(&path).map_err(|e| io_err("read image", &path, e))?;
    let im = crate::imgfile::decode(&bytes, &path).map_err(|e| ApiError::new("bad_file", e).with("path", path.display().to_string()))?;
    Ok(Tex { w: im.w, h: im.h, px: im.px, srgb: true })
}

fn resize(t: &Tex, w: u32, h: u32) -> Tex {
    let mut out = Tex::new(w, h, true);
    let (sx, sy) = (t.w as f32 / w as f32, t.h as f32 / h as f32);
    let n = (sx.max(sy).ceil() as u32).clamp(1, 8);
    for y in 0..h {
        for x in 0..w {
            let mut s = [0u32; 3];
            for (j, i) in (0..n).flat_map(|j| (0..n).map(move |i| (j, i))) {
                let p = t.at((((x as f32 + (i as f32 + 0.5) / n as f32) * sx) as u32).min(t.w - 1), (((y as f32 + (j as f32 + 0.5) / n as f32) * sy) as u32).min(t.h - 1));
                (0..3).for_each(|k| s[k] += p[k] as u32);
            }
            let c = s.map(|v| (v / (n * n)) as u8);
            out.put(x, y, [c[0], c[1], c[2], 255]);
        }
    }
    out
}

pub fn get<'a>(st: &'a Stage, name: &str) -> Result<&'a Ref, ApiError> {
    st.refs.get(name).ok_or_else(|| ApiError::not_found(format!("No reference named {name}")).with("have", st.refs.keys().cloned().collect::<Vec<String>>()).hint("Solve the camera with ref.solve first"))
}

fn cam_json(c: &Cam, far: f32) -> Value {
    json!({"position": c.pos, "target": madd(c.pos, c.fwd, far), "up": c.up, "fov": engine_core_base::fm::atanf(c.tan_half).to_degrees() * 2.0})
}

fn run_solve(st: &mut Stage, a: &Value) -> Result<Value, ApiError> {
    let id = args::s(a, "id", "ref").to_string();
    let img = open(a)?;
    let (w, h) = (img.w as f64, img.h as f64);
    let mut pts = Vec::new();
    for p in a["points"].as_array().into_iter().flatten() {
        let px = args::floats(p, "px");
        if px.len() != 2 {
            return Err(args::bad("points", "px must be image pixels [x, y] from the top left", p));
        }
        let at = args::v3s(&json!({"at": [p["at"].clone()]}), "at", 1)?[0];
        pts.push((at, [px[0] as f64, px[1] as f64]));
    }
    let fov = a["fov"].as_f64().map(|x| x as f32);
    let g = &a["guess"];
    let guess = if g.is_object() { Some(Pose::look(args::v3(g, "position", [0.0, 0.0, 5.0])?, args::v3(g, "target", [0.0; 3])?, args::v3(g, "up", Y)?, args::f(g, "fov", fov.unwrap_or(40.0)), h)) } else { None };
    let need = if fov.is_some() { 4 } else { 5 };
    let pose = if pts.len() >= need || (guess.is_some() && pts.len() >= need - 1) {
        solve(&pts, w, h, fov, guess)
    } else if let (Some(g), true) = (guess, pts.is_empty()) {
        g
    } else {
        return Err(args::bad("points", format!("needs at least {need} points (got {}), spread out and not all on one line or plane", pts.len()), &json!(pts.len())).hint("Giving fov (vertical, degrees) saves one point. With no points, set the camera with guess"));
    };
    let cam = pose.cam(h);
    let mut errs = Vec::new();
    let mut sum = 0.0;
    for (p, u) in &pts {
        let q = pose.project(p.map(|x| x as f64), w, h);
        let e = q.map_or(f64::INFINITY, |q| (q[0] - u[0]).hypot(q[1] - u[1]));
        sum += e * e;
        errs.push(json!({"px": u, "model_px": q.map(|q| q.map(|x| (x * 10.0).round() / 10.0)), "error_px": (e * 10.0).round() / 10.0}));
    }
    let rms = if pts.is_empty() { 0.0 } else { (sum / pts.len() as f64).sqrt() };
    let c = if pts.is_empty() { 5.0 } else { pts.iter().map(|p| dot(sub(p.0, cam.pos), cam.fwd)).sum::<f32>() / pts.len() as f32 };
    let share = rms / h;
    let mut out = json!({"id": id, "size": [w, h], "camera": cam_json(&cam, c), "rms_px": (rms * 10.0).round() / 10.0, "rms_share": share, "points": errs});
    let mut warn = Vec::new();
    if share > 0.02 {
        warn.push(format!("{id}: mean error {rms:.0} px ({:.1}% of image height) is high. Check the point with the largest error_px, or whether model and photo proportions differ", share * 100.0));
    }
    if pts.len() < 6 && !pts.is_empty() {
        warn.push(format!("{id}: with only {} points a small error proves little. Add points and check with ref.compare", pts.len()));
    }
    if !warn.is_empty() {
        out["warnings"] = json!(warn);
    }
    st.refs.insert(id, Ref { img: Arc::new(img), cam, points: pts.iter().map(|(p, u)| (*p, [u[0] as f32, u[1] as f32])).collect() });
    Ok(out)
}

struct Look {
    color: Tex,
    hit: Vec<(u32, f32, V3)>,
}

fn look(sc: &RScene, cam: &Cam, w: u32, h: u32) -> Look {
    let asp = w as f32 / h as f32;
    let px = crate::view::render(sc, cam, w, h, 2, crate::view::Mode::Shaded);
    let far = len(sub(sc.hi, sc.lo)) * 20.0 + dist(cam.pos, sc.lo) * 2.0 + 1.0;
    let hit = crate::par::rows(h, &|y| (0..w).map(|x| {
        let (o, d) = cam.ray((x as f32 + 0.5) / w as f32 * 2.0 - 1.0, 1.0 - (y as f32 + 0.5) / h as f32 * 2.0, asp);
        sc.bvh.closest(o, d, 1e-4, far, &mut |t, u, v, _| sc.solid_at(t, u, v)).map_or((0, f32::INFINITY, [0.0; 3]), |k| { let s = sc.surf(&k); (s.obj as u32 + 1, k.t, s.n) })
    }).collect::<Vec<_>>()).into_iter().flatten().collect();
    let mut color = Tex::new(w, h, true);
    px.iter().enumerate().for_each(|(i, c)| color.px[i * 4..i * 4 + 4].copy_from_slice(&[crate::color::to_byte(c[0]), crate::color::to_byte(c[1]), crate::color::to_byte(c[2]), 255]));
    Look { color, hit }
}

fn outline(l: &Look, w: u32, h: u32, inner: bool) -> Vec<u8> {
    let at = |x: u32, y: u32| l.hit[(y * w + x) as usize];
    (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| {
        let a = at(x, y);
        let mut e = 0;
        for (i, j) in [(1, 0), (0, 1)] {
            if x + i >= w || y + j >= h {
                continue;
            }
            let b = at(x + i, y + j);
            if (a.0 == 0) != (b.0 == 0) {
                e = 2;
            } else if inner && a.0 != 0 && e == 0 && (a.0 != b.0 || (a.1 - b.1).abs() > a.1 * 0.02 || dot(a.2, b.2) < 0.75) {
                e = 1;
            }
        }
        e
    }).collect()
}

fn compare(st: &Stage, a: &Value) -> Result<Value, ApiError> {
    let r = get(st, args::s(a, "ref", "ref"))?;
    let ids = st.pick(&args::strs(a, "ids"))?;
    let path = args::path(a, "path")?;
    let w = args::u(a, "size", 900).clamp(64, 4096).min(r.img.w.max(64));
    let h = (w as f32 * r.img.h as f32 / r.img.w as f32).round().max(8.0) as u32;
    let pic = resize(&r.img, w, h);
    let sc = RScene::build(st, &ids, &BTreeMap::new());
    let l = look(&sc, &r.cam, w, h);
    let lines = outline(&l, w, h, true);
    let mut modes = args::strs(a, "modes");
    if modes.is_empty() {
        modes = ["ref", "model", "blend", "lines"].map(String::from).to_vec();
    }
    let mix = args::f(a, "mix", 0.5).clamp(0.0, 1.0);
    let k = w as f32 / r.img.w as f32;
    let mut panels = Vec::new();
    for m in &modes {
        let mut t = match m.as_str() {
            "ref" => pic.clone(),
            "model" => l.color.clone(),
            "blend" => {
                let mut t = pic.clone();
                for i in 0..(w * h) as usize {
                    if l.hit[i].0 != 0 {
                        (0..3).for_each(|c| t.px[i * 4 + c] = (pic.px[i * 4 + c] as f32 * (1.0 - mix) + l.color.px[i * 4 + c] as f32 * mix) as u8);
                    }
                }
                t
            }
            "lines" => {
                let mut t = pic.clone();
                for i in 0..(w * h) as usize {
                    let (x, y) = ((i as u32 % w) as i32, (i as u32 / w) as i32);
                    match lines[i] {
                        2 => (0..2).for_each(|d| { blot(&mut t, x + d, y, [255, 40, 40]); blot(&mut t, x, y + d, [255, 40, 40]) }),
                        1 => blot(&mut t, x, y, [255, 210, 0]),
                        _ => {}
                    }
                }
                t
            }
            _ => return Err(args::bad("modes", "accepts ref, model, blend and lines", &a["modes"])),
        };
        if m != "ref" && args::b(a, "points", true) {
            let hh = r.img.h as f32;
            for (i, (p, u)) in r.points.iter().enumerate() {
                let q = sub(*p, r.cam.pos);
                let z = dot(q, r.cam.fwd);
                let u = [u[0] * k, u[1] * k];
                if z > 0.0 {
                    let f = hh * 0.5 / r.cam.tan_half;
                    let v = [(r.img.w as f32 * 0.5 + f * dot(q, r.cam.right) / z) * k, (hh * 0.5 - f * dot(q, r.cam.up) / z) * k];
                    line(&mut t, u, v, [255, 0, 255], 2);
                    line(&mut t, [v[0] - 4.0, v[1] - 4.0], [v[0] + 4.0, v[1] + 4.0], [255, 0, 255], 2);
                    line(&mut t, [v[0] - 4.0, v[1] + 4.0], [v[0] + 4.0, v[1] - 4.0], [255, 0, 255], 2);
                }
                line(&mut t, [u[0] - 6.0, u[1]], [u[0] + 6.0, u[1]], [0, 255, 80], 2);
                line(&mut t, [u[0], u[1] - 6.0], [u[0], u[1] + 6.0], [0, 255, 80], 2);
                number(&mut t, u[0] as i32 + 8, u[1] as i32 - 6, i as u32, 2, [0, 255, 80]);
            }
        }
        panels.push(t);
    }
    let cols = if panels.len() <= 1 { 1 } else { 2u32 };
    let rows = (panels.len() as u32).div_ceil(cols);
    let mut out = Tex::new(cols * w + (cols - 1) * 4, rows * h + (rows - 1) * 4, true);
    out.px.fill(255);
    for (i, t) in panels.iter().enumerate() {
        let (ox, oy) = ((i as u32 % cols) * (w + 4), (i as u32 / cols) * (h + 4));
        for y in 0..h {
            let s = ((oy + y) * out.w + ox) as usize * 4;
            out.px[s..s + w as usize * 4].copy_from_slice(&t.px[(y * w) as usize * 4..((y + 1) * w) as usize * 4]);
        }
    }
    save_png(&path, &out)?;
    let cover = l.hit.iter().filter(|x| x.0 != 0).count() as f32 / (w * h) as f32;
    let (mut lo, mut hi) = ([w, h], [0u32; 2]);
    l.hit.iter().enumerate().filter(|(_, x)| x.0 != 0).for_each(|(i, _)| { let (x, y) = (i as u32 % w, i as u32 / w); lo = [lo[0].min(x), lo[1].min(y)]; hi = [hi[0].max(x), hi[1].max(y)] });
    let up = |v: [u32; 2]| v.map(|x| (x as f32 / k).round());
    Ok(json!({"path": path.display().to_string(), "size": [out.w, out.h], "panel": [w, h], "modes": modes, "covered": cover, "model_box_px": if cover > 0.0 { json!([up(lo), up(hi)]) } else { Value::Null }}))
}

pub fn register(reg: &mut Registry) {
    reg.command("ref.grid", "给一张参考图画上坐标格和刻度(像素,左上角是 0, 0),好读出某个特征在图上的位置(ref.solve 的 px)。crop 只看一块、放大了读得更准", |_, a| {
        let t = open(a)?;
        let c = args::floats(a, "crop");
        let (x0, y0, cw, ch) = if c.len() == 4 { (c[0].max(0.0), c[1].max(0.0), c[2].min(t.w as f32 - c[0]).max(8.0), c[3].min(t.h as f32 - c[1]).max(8.0)) } else { (0.0, 0.0, t.w as f32, t.h as f32) };
        let mut part = Tex::new(cw as u32, ch as u32, true);
        for y in 0..part.h { for x in 0..part.w { let p = t.at((x + x0 as u32).min(t.w - 1), (y + y0 as u32).min(t.h - 1)); part.put(x, y, p) } }
        let w = args::u(a, "size", 1400).clamp(128, 4096);
        let k = w as f32 / cw;
        let mut out = if k > 1.0 {
            let mut o = Tex::new(w, (ch * k) as u32, true);
            for y in 0..o.h { for x in 0..o.w { let p = part.at(((x as f32 / k) as u32).min(part.w - 1), ((y as f32 / k) as u32).min(part.h - 1)); o.put(x, y, p) } }
            o
        } else { resize(&part, w, (ch * k) as u32) };
        let raw = cw.max(ch) / 12.0;
        let p10 = 10f32.powf(raw.log10().floor());
        let step = args::f(a, "step", [1.0, 2.0, 5.0, 10.0].iter().map(|m| m * p10).find(|s| *s >= raw).unwrap_or(raw)).max(1.0);
        for axis in 0..2 {
            let (from, to) = if axis == 0 { (x0, x0 + cw) } else { (y0, y0 + ch) };
            let mut v = (from / step).ceil() * step;
            while v < to {
                let s = (v - from) * k;
                let (a, b) = if axis == 0 { ([s, 0.0], [s, out.h as f32 - 1.0]) } else { ([0.0, s], [out.w as f32 - 1.0, s]) };
                line(&mut out, a, b, [0, 230, 255], 1);
                number(&mut out, if axis == 0 { s as i32 + 3 } else { 3 }, if axis == 0 { 3 } else { s as i32 + 3 }, v as u32, 3, [255, 235, 0]);
                v += step;
            }
        }
        let path = args::path(a, "path")?;
        save_png(&path, &out)?;
        Ok(json!({"path": path.display().to_string(), "image_size": [t.w, t.h], "step": step}))
    })
    .arg("image", "string", "参考图(PNG / JPG)")
    .arg("path", "string", "存到哪(.png)")
    .opt("crop", "[number, number, number, number]", "整张", "只看一块:[x, y, 宽, 高](像素)")
    .opt("step", "number", "自动", "每隔多少像素一条线")
    .opt("size", "number", "1400", "出图的宽(像素)")
    .ret("{path: string, image_size: [number, number], step: number}")
    .readonly()
    .example(r#"{"image": "photo.jpg", "path": "grid.png", "crop": [400, 200, 600, 600]}"#);

    reg.command("ref.solve", "对照参考图定相机:给几对\"图上的像素 ↔ 模型上的点\",解出照片是从哪、朝哪、多大视角拍的,记成 id。之后 ref.compare 叠着看差在哪、film.render {ref} 从同一个机位出图、bake.project {views: [{ref}]} 把照片投到模型上。至少 5 个点(给了 fov 4 个),散开、别共面;返回每个点差几像素", |ctx, a| run_solve(stage(ctx), a))
        .arg("image", "string", "参考图(PNG / JPG)")
        .opt("points", "{px: [number, number], at: [number, number, number]}[]", "无", "对应点:px 图上的像素(左上角 0, 0;ref.grid 帮着读),at 模型上的位置(世界坐标,米;view.pick 帮着读)")
        .opt("id", "string", "\"ref\"", "记成什么名字(几张照片各一个)")
        .opt("fov", "number", "一起解", "竖直视角(度):知道就给,更稳(手机横拍约 45,竖拍约 60)")
        .opt("guess", "{position?: [number, number, number], target?: [number, number, number], up?: [number, number, number], fov?: number}", "到处试", "从这个相机开始解;不给 points 时就用它")
        .ret("{id: string, size: [number, number], camera: {position: [number, number, number], target: [number, number, number], up: [number, number, number], fov: number}, rms_px: number, rms_share: number, points: {px: [number, number], model_px: [number, number] | null, error_px: number}[], warnings?: string[]}")
        .example(r#"{"id": "front", "image": "photo.jpg", "points": [{"px": [812, 240], "at": [0, 46, 0]}, {"px": [600, 980], "at": [-6, 0, 6]}, {"px": [1040, 990], "at": [6, 0, 6]}, {"px": [1130, 700], "at": [6, 12, -6]}, {"px": [700, 420], "at": [-2, 38, 1]}, {"px": [905, 400], "at": [2, 38, 1]}]}"#);

    reg.command("ref.compare", "把模型按 ref.solve 解出的相机画出来,和参考图拼成一张对照图:原图、模型、半透明叠加、轮廓线叠在原图上(红 = 外轮廓,黄 = 里面的棱);绿十字是图上点的点,品红叉是模型上那一点现在的位置,连线就是差多少", |ctx, a| compare(stage(ctx), a))
        .arg("path", "string", "存到哪(.png)")
        .opt("ref", "string", "\"ref\"", "哪张参考图(ref.solve 的 id)")
        .opt("ids", "string | string[]", "全部", "画哪些物体")
        .opt("modes", "string[]", "[\"ref\", \"model\", \"blend\", \"lines\"]", "要哪几格:ref 原图、model 模型、blend 半透明叠加、lines 轮廓线叠在原图上")
        .opt("mix", "number", "0.5", "blend 里模型占几成")
        .opt("points", "boolean", "true", "画不画对应点")
        .opt("size", "number", "900", "每格多宽(像素;不超过原图)")
        .ret("{path: string, size: [number, number], panel: [number, number], modes: string[], covered: number, model_box_px: [[number, number], [number, number]] | null}")
        .readonly()
        .example(r#"{"ref": "front", "path": "compare.png"}"#);

    reg.command("view.pick", "看模型上某个像素是哪一点:给机位(同 view.sheet 的 views,一格 1 × 1 的画面)或 ref,和画面里的位置 [横, 竖](0 … 1,左上角 0, 0),交回表面上的坐标、法线、物体、材质、实例序号 nth(从 1 起),有精确登记时带零件路径 piece", |ctx, a| {
        let st = stage(ctx);
        let ids = st.pick(&args::strs(a, "ids"))?;
        let sc = RScene::build(st, &ids, &BTreeMap::new());
        let (cam, asp, px) = match a["ref"].as_str() {
            Some(r) => { let r = get(st, r)?; (r.cam, r.img.w as f32 / r.img.h as f32, [r.img.w as f32, r.img.h as f32]) }
            None => (crate::cam::named(args::s(a, "view", "front"), sc.lo, sc.hi, 1.0)?, 1.0, [1.0, 1.0]),
        };
        let mut out = Vec::new();
        for p in args::v2s(a, "at", 1)? {
            let (o, d) = cam.ray(p[0] / px[0] * 2.0 - 1.0, 1.0 - p[1] / px[1] * 2.0, asp);
            out.push(sc.bvh.closest(o, d, 1e-5, f32::INFINITY, &mut |t, u, v, _| sc.solid_at(t, u, v)).map_or(Value::Null, |h| {
                let s = sc.surf(&h);
                let (id, nth, local) = sc.which(h.tri);
                let mut hit = json!({"at": s.p, "normal": s.n, "id": id, "mat": sc.mat_names[s.mat], "nth": nth});
                if let Some(piece) = crate::unit::hit_label(st, id, nth, local) {
                    hit["piece"] = json!(piece);
                }
                hit
            }));
        }
        Ok(json!({"hits": out}))
    })
    .arg("at", "[number, number][]", "画面里的位置:[横, 竖],0 … 1;给了 ref 时是那张图的像素")
    .opt("view", "string", "\"front\"", crate::cam::VIEWS)
    .opt("ref", "string", "无", "用 ref.solve 解出的相机")
    .opt("ids", "string | string[]", "全部", "看哪些物体")
    .ret("{hits: ({at: [number, number, number], normal: [number, number, number], id: string, mat: string, nth: number, piece?: string} | null)[]}")
    .readonly()
    .example(r#"{"view": "front", "at": [[0.5, 0.3], [0.42, 0.55]]}"#);
}
