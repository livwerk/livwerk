use crate::args;
use crate::clip::{Chan, Clip, Track};
use crate::q;
use crate::scene::RScene;
use crate::stage::{Stage, stage};
use crate::view::{self, Mode};
use crate::{cam, color};
use engine_api::{ApiError, Registry, Value, json};
use engine_core_base::fm;
use engine_core_mesh::v::*;
use std::collections::BTreeMap;

fn keys(v: &Value, what: &str) -> Result<Vec<(f32, V3)>, ApiError> {
    let bad = || args::bad("keys", format!("{what} must be [[time, [x, y, z]], …]"), v);
    let mut out = Vec::new();
    for k in v.as_array().ok_or_else(bad)? {
        let t = k[0].as_f64().ok_or_else(bad)? as f32;
        let a = k[1].as_array().filter(|a| a.len() == 3).ok_or_else(bad)?;
        out.push((t, [a[0].as_f64().unwrap_or(0.0) as f32, a[1].as_f64().unwrap_or(0.0) as f32, a[2].as_f64().unwrap_or(0.0) as f32]));
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(out)
}

fn auto_clamped(k: &[(f32, V3)]) -> Vec<V3> {
    (0..k.len())
        .map(|i| {
            if i == 0 || i + 1 == k.len() {
                return [0.0; 3];
            }
            let (a, b, c) = (k[i - 1], k[i], k[i + 1]);
            let dt = (c.0 - a.0).max(1e-6);
            core::array::from_fn(|j| if (b.1[j] - a.1[j]) * (c.1[j] - b.1[j]) <= 0.0 { 0.0 } else { (c.1[j] - a.1[j]) / dt })
        })
        .collect()
}

fn sample(k: &[(f32, V3)], ease: &str, fps: f32) -> Vec<(f32, V3)> {
    if matches!(ease, "linear" | "step") || k.len() < 2 {
        return k.to_vec();
    }
    let tan = auto_clamped(k);
    let mut out = vec![k[0]];
    for (s, w) in k.windows(2).enumerate() {
        let span = w[1].0 - w[0].0;
        let n = (span * fps).ceil().max(1.0) as usize;
        for i in 1..=n {
            let u = i as f32 / n as f32;
            let go = |q: f32| lerp(w[0].1, w[1].1, q);
            let v: V3 = match ease {
                "in" => go(u * u),
                "out" => go(1.0 - (1.0 - u) * (1.0 - u)),
                "back" => go(1.0 + 2.7 * (u - 1.0) * (u - 1.0) * (u - 1.0) + 1.7 * (u - 1.0) * (u - 1.0)),
                "spline" => {
                    let (h00, h10, h01, h11) = (2.0 * u * u * u - 3.0 * u * u + 1.0, u * u * u - 2.0 * u * u + u, -2.0 * u * u * u + 3.0 * u * u, u * u * u - u * u);
                    core::array::from_fn(|j| h00 * w[0].1[j] + h10 * span * tan[s][j] + h01 * w[1].1[j] + h11 * span * tan[s + 1][j])
                }
                _ => go(u * u * (3.0 - 2.0 * u)),
            };
            out.push((w[0].0 + span * u, v));
        }
    }
    out
}

fn bound(st: &Stage, ids: &[String], rig: &str) -> Result<Vec<String>, ApiError> {
    if !ids.is_empty() {
        return st.pick(ids);
    }
    Ok(st.objs.iter().filter(|(_, o)| o.rig.as_deref() == Some(rig) || o.follow.as_ref().is_some_and(|f| f.0 == rig)).map(|(k, _)| k.clone()).collect())
}

pub fn register(reg: &mut Registry) {
    reg.command("clip.make", "用文本写一段动作:keys 里每根骨给 rot(相对静止姿势转多少度,欧拉角:先 X 再 Y 再 Z)、pos(相对静止位置挪多少米)、scale(放大几倍)的关键帧 [[时刻, [x, y, z]], …]。没写到的骨不动", |ctx, a| {
        let st = stage(ctx);
        let (id, rn) = (args::s(a, "id", ""), args::s(a, "rig", "").to_string());
        let rig = st.rig(&rn)?;
        let (ease, fps) = (args::s(a, "ease", "inout"), args::f(a, "fps", 30.0).clamp(1.0, 240.0));
        if !["linear", "in", "out", "inout", "back", "step", "spline"].contains(&ease) {
            return Err(args::bad("ease", "must be linear, in, out, inout, back, step or spline", &a["ease"]));
        }
        let mut clip = Clip { rig: rn.clone(), ..Clip::default() };
        for (bone, v) in a["keys"].as_object().ok_or_else(|| args::bad("keys", "must be {bone: {rot / pos / scale: keyframes}}", &a["keys"]))? {
            let b = rig.find(bone).ok_or_else(|| ApiError::not_found(format!("Skeleton {rn} has no bone {bone}")).with("bones", rig.bones.iter().map(|b| b.name.as_str()).collect::<Vec<_>>()))?;
            let rest = &rig.bones[b];
            for (what, chan) in [("rot", Chan::R), ("pos", Chan::T), ("scale", Chan::S)] {
                if v[what].is_null() {
                    continue;
                }
                let ks = sample(&keys(&v[what], what)?, ease, fps);
                let mut tr = Track { bone: bone.clone(), chan, times: Vec::new(), vals: Vec::new(), step: ease == "step" };
                for (t, x) in ks {
                    tr.times.push(t);
                    match chan {
                        Chan::R => tr.vals.extend(q::mul(rest.r, q::euler(x))),
                        Chan::T => tr.vals.extend(add(rest.t, x)),
                        Chan::S => tr.vals.extend([rest.s[0] * x[0], rest.s[1] * x[1], rest.s[2] * x[2]]),
                    }
                    clip.duration = clip.duration.max(t);
                }
                clip.tracks.push(tr);
            }
        }
        if a["duration"].is_number() {
            clip.duration = args::f(a, "duration", clip.duration);
        }
        let out = json!({"id": id, "rig": rn, "duration": clip.duration, "tracks": clip.tracks.len(), "keys": clip.tracks.iter().map(|t| t.times.len()).sum::<usize>()});
        st.clips.insert(id.to_string(), clip);
        Ok(out)
    })
    .arg("id", "string", "片段名")
    .arg("rig", "string", "骨架")
    .arg("keys", "Record<string, {rot?: [number, [number, number, number]][], pos?: [number, [number, number, number]][], scale?: [number, [number, number, number]][]}>", "各根骨的关键帧(时刻的单位是秒)")
    .opt("ease", "string", "\"inout\"", "两个键之间怎么过渡(名字和 go、shot 的 ease 一样):inout(缓入缓出,每个键上停一下)、linear(匀速)、in(慢起)、out(慢停)、back(冲过头再回来)、step(到点才跳);多一个 spline(穿过各键、速度连续,同 Blender 缺省的自动钳制贝塞尔,不冲过头)")
    .opt("fps", "number", "30", "linear、step 以外按每秒几帧取样")
    .opt("duration", "number", "最后一个键的时刻", "片段多长(秒)")
    .ret("{id: string, rig: string, duration: number, tracks: number, keys: number}")
    .example(r#"{"id": "open", "rig": "door", "keys": {"leaf": {"rot": [[0, [0, 0, 0]], [1.2, [0, -95, 0]]]}}}"#);

    reg.command("clip.wave", "按正弦摆的动作(尾巴、耳朵、呼吸、步态的底子):每根骨绕 axis 来回摆 deg 度,整段摆 cycles 个来回,phase 错开相位(0 … 1)。首尾自然接得上。add 为真时加进已有的同名片段", |ctx, a| {
        let st = stage(ctx);
        let (id, rn) = (args::s(a, "id", ""), args::s(a, "rig", "").to_string());
        let rig = st.rig(&rn)?;
        let (dur, fps) = (args::pos(a, "duration", 1.0)?, args::f(a, "fps", 30.0).clamp(1.0, 240.0));
        let n = (dur * fps).ceil().max(2.0) as usize;
        let mut clip = st.clips.get(id).filter(|c| args::b(a, "add", false) && c.rig == rn).cloned().unwrap_or(Clip { rig: rn.clone(), duration: dur, ..Clip::default() });
        clip.duration = clip.duration.max(dur);
        for (bone, v) in a["bones"].as_object().ok_or_else(|| args::bad("bones", "must be {bone: {axis, deg, cycles?, phase?, offset?}}", &a["bones"]))? {
            let b = rig.find(bone).ok_or_else(|| ApiError::not_found(format!("Skeleton {rn} has no bone {bone}")).with("bones", rig.bones.iter().map(|b| b.name.as_str()).collect::<Vec<_>>()))?;
            let (axis, deg, cycles, phase, offset) = (args::v3(v, "axis", Z)?, args::f(v, "deg", 15.0), args::f(v, "cycles", 1.0), args::f(v, "phase", 0.0), args::f(v, "offset", 0.0));
            let mut tr = Track { bone: bone.clone(), chan: Chan::R, times: Vec::new(), vals: Vec::new(), step: false };
            for i in 0..=n {
                let u = i as f32 / n as f32;
                let turn = cycles * if i == n && cycles == fm::floorf(cycles) { 0.0 } else { u } + phase;
                tr.times.push(dur * u);
                tr.vals.extend(q::mul(rig.bones[b].r, q::axis_angle(axis, offset + deg * fm::sinf(2.0 * fm::PIF * turn))));
            }
            clip.tracks.retain(|t| !(t.bone == *bone && t.chan == Chan::R));
            clip.tracks.push(tr);
        }
        let out = json!({"id": id, "rig": rn, "duration": clip.duration, "tracks": clip.tracks.len()});
        st.clips.insert(id.to_string(), clip);
        Ok(out)
    })
    .arg("id", "string", "片段名")
    .arg("rig", "string", "骨架")
    .arg("bones", "Record<string, {axis?: [number, number, number], deg?: number, cycles?: number, phase?: number, offset?: number}>", "各根骨怎么摆:axis 绕哪根轴(骨自己的坐标,缺省 z)、deg 摆幅、cycles 整段几个来回、phase 相位、offset 摆动的中心偏多少度")
    .opt("duration", "number", "1", "片段多长(秒)")
    .opt("fps", "number", "30", "每秒几个键")
    .opt("add", "boolean", "false", "加进已有的同名片段(同一根骨的旋转轨道换成新的)")
    .ret("{id: string, rig: string, duration: number, tracks: number}")
    .example(r#"{"id": "wag", "rig": "deer_rig", "duration": 1, "bones": {"tail1": {"axis": [0, 1, 0], "deg": 25}, "tail2": {"axis": [0, 1, 0], "deg": 35, "phase": 0.15}}}"#);

    reg.command("clip.sheet", "把一段动作按时间排成一张联排图:frames 个时刻从左到右、从上到下,同一个机位(框住整段动作)。看动得对不对用", |ctx, a| {
        let st = stage(ctx);
        let id = args::s(a, "id", "");
        let clip = st.clip(id)?;
        let rig = if clip.rig.is_empty() { None } else { Some(st.rig(&clip.rig)?) };
        let ids = if rig.is_none() && args::strs(a, "ids").is_empty() { clip.morph.iter().map(|t| t.obj.clone()).collect() } else { bound(st, &args::strs(a, "ids"), &clip.rig)? };
        if ids.is_empty() {
            return Err(ApiError::bad_args(format!("No object is bound to skeleton {}", clip.rig)).hint("Run rig.skin or rig.attach first"));
        }
        let frames = args::u(a, "frames", 6).clamp(1, 64);
        let (cell, aa) = (args::u(a, "cell", 320).clamp(32, 1024), args::u(a, "aa", 2));
        let mode = Mode::parse(args::s(a, "mode", "shaded"))?;
        let times: Vec<f32> = (0..frames).map(|k| if frames > 1 { clip.duration * k as f32 / (frames - 1) as f32 } else { 0.0 }).collect();
        let scenes: Vec<RScene> = times.iter().map(|t| {
            let poses: BTreeMap<String, Vec<crate::rig::Local>> = rig.map(|r| (clip.rig.clone(), clip.pose(r, *t))).into_iter().collect();
            RScene::build(st, &ids, &crate::morph::posed_with(st, &ids, &poses, &crate::morph::clip_weights(clip, *t)))
        }).collect();
        let (lo, hi) = scenes.iter().fold(([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]), |(l, h), s| (vmin(l, s.lo), vmax(h, s.hi)));
        let c = cam::named(args::s(a, "view", "iso"), lo, hi, 1.0)?;
        let cols = (1..=frames).find(|c| c * c >= frames).unwrap_or(1);
        let rows = frames.div_ceil(cols);
        let mut img = crate::stage::Tex::new(cols * cell + (cols - 1) * 2, rows * cell + (rows - 1) * 2, true);
        img.px.fill(255);
        for (k, sc) in scenes.iter().enumerate() {
            let px = view::render(sc, &c, cell, cell, aa, mode);
            let (ox, oy) = ((k as u32 % cols) * (cell + 2), (k as u32 / cols) * (cell + 2));
            for y in 0..cell {
                for x in 0..cell {
                    let p = px[(y * cell + x) as usize];
                    img.put(ox + x, oy + y, [color::to_byte(p[0]), color::to_byte(p[1]), color::to_byte(p[2]), 255]);
                }
            }
        }
        let path = args::path(a, "path")?;
        crate::cmd_io::save_png(&path, &img)?;
        Ok(json!({"path": path.display().to_string(), "size": [img.w, img.h], "times": times, "objects": ids}))
    })
    .arg("id", "string", "片段名")
    .arg("path", "string", "存到哪(.png)")
    .opt("ids", "string | string[]", "绑在这副骨架上的全部", "画哪些物体")
    .opt("frames", "number", "6", "取几个时刻")
    .opt("view", "string", "\"iso\"", cam::VIEWS)
    .opt("cell", "number", "320", "每一格的边长(像素)")
    .opt("aa", "number", "2", "每个像素 aa × aa 个采样")
    .opt("mode", "string", "\"shaded\"", Mode::NAMES)
    .ret("{path: string, size: [number, number], times: number[], objects: string[]}")
    .readonly()
    .example(r#"{"id": "open", "path": "open.png", "frames": 4, "view": "top"}"#);

    reg.command("clip.check", "量一段动作:首尾差多少(循环播接不接得上)、转得最快的骨每秒转多少度", |ctx, a| {
        let st = stage(ctx);
        let id = args::s(a, "id", "");
        let clip = st.clip(id)?;
        let rig = st.rig(&clip.rig)?;
        let angle = |a: q::Q, b: q::Q| 2.0 * fm::acosf((a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3]).abs().min(1.0)) * 180.0 / fm::PIF;
        let (first, last) = (clip.pose(rig, 0.0), clip.pose(rig, clip.duration));
        let gap_deg = first.iter().zip(&last).map(|(x, y)| angle(x.1, y.1)).fold(0f32, f32::max);
        let gap_m = first.iter().zip(&last).map(|(x, y)| dist(x.0, y.0)).fold(0f32, f32::max);
        let steps = ((clip.duration * 60.0).ceil() as usize).clamp(1, 6000);
        let (mut fastest, mut who) = (0f32, String::new());
        let mut prev = first.clone();
        for i in 1..=steps {
            let now = clip.pose(rig, clip.duration * i as f32 / steps as f32);
            for (b, (x, y)) in prev.iter().zip(&now).enumerate() {
                let speed = angle(x.1, y.1) / (clip.duration / steps as f32).max(1e-9);
                if speed > fastest {
                    (fastest, who) = (speed, rig.bones[b].name.clone());
                }
            }
            prev = now;
        }
        Ok(json!({"id": id, "duration": clip.duration, "tracks": clip.tracks.len(), "loop_gap_deg": gap_deg, "loop_gap_m": gap_m, "loops": gap_deg < 0.5 && gap_m < 1e-3, "fastest_deg_per_s": fastest, "fastest_bone": who}))
    })
    .arg("id", "string", "片段名")
    .ret("{id: string, duration: number, tracks: number, loop_gap_deg: number, loop_gap_m: number, loops: boolean, fastest_deg_per_s: number, fastest_bone: string}")
    .readonly()
    .example(r#"{"id": "wag"}"#);
}
