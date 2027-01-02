use crate::args;
use crate::clip::{Clip, MTrack};
use crate::cmd_anim::{foot_path, mouth};
use crate::ik;
use crate::rig::Local;
use crate::stage::stage;
use engine_api::{ApiError, Registry, json};
use engine_core_base::fm;
use engine_core_mesh::v::*;

pub fn register(reg: &mut Registry) {
    reg.command("clip.gait", "造步态循环(走、小跑;两条腿、四条腿都行):每条腿在周期里先支撑(脚贴着地往后走,不打滑)再摆动(抬起来往前迈),phase 错开各腿;根上下起伏。root_motion = 根往前走(支撑的脚在世界里钉住不动);不带 = 原地循环(首尾接得上)", |ctx, a| {
        let st = stage(ctx);
        let (id, rn) = (args::s(a, "id", ""), args::s(a, "rig", "").to_string());
        let rig = st.rig(&rn)?.clone();
        let legs = a["legs"].as_array().cloned().unwrap_or_default();
        let ls = crate::cmd_anim::limbs_pub(&rig, a, "legs")?;
        let root = rig.find(args::s(a, "root", "")).ok_or_else(|| ApiError::not_found(format!("The skeleton has no root bone {}", args::s(a, "root", ""))).hint("root is the hip or pelvis bone"))?;
        let (cycle, stride, lift, duty) = (args::pos(a, "cycle", 1.0)?, args::f(a, "stride", 0.3), args::f(a, "lift", 0.06), args::f(a, "duty", 0.6).clamp(0.2, 0.9));
        let (bob, bob_n) = (args::f(a, "bob", 0.015), args::u(a, "bob_freq", 2).max(1) as f32);
        let dir = norm_or(args::v3(a, "dir", [0.0, 0.0, 1.0])?, Z);
        let rm = args::b(a, "root_motion", false);
        let speed = stride / (duty * cycle);
        let fps = args::f(a, "fps", 30.0).clamp(1.0, 240.0);
        let times = ik::frame_times(cycle, fps);
        let rest = rig.rest_world();
        let knees: Vec<Option<V3>> = ls.iter().map(|l| l.pole.or_else(|| {
            let n = l.chain.len();
            let (a, c) = (rest[l.chain[0]].t, rest[l.chain[n - 1]].t);
            let (b, span) = (rest[l.chain[n / 2]].t, sub(c, a));
            let off = sub(sub(b, a), mul(span, dot(sub(b, a), span) / dot(span, span).max(1e-9)));
            Some(add(b, mul(if len(off) > len(span) * 0.08 { norm(off) } else { dir }, len(span))))
        })).collect();
        let feet0: Vec<V3> = ls.iter().map(|l| rest[*l.chain.last().unwrap()].t).collect();
        let mut miss = 0f32;
        let frames: Vec<Vec<Local>> = times.iter().map(|&t| {
            let mut l = rig.rest_local();
            let fwd = if rm { speed * t } else { 0.0 };
            let dip = -bob * (0.5 - 0.5 * fm::cosf(2.0 * core::f32::consts::PI * bob_n * t / cycle));
            let moved = add(mul(dir, fwd), [0.0, dip, 0.0]);
            let p = rig.bones[root].parent;
            let inv = if p >= 0 { rig.world(&l)[p as usize].inverse().unwrap_or(Xf::ID) } else { Xf::ID };
            l[root].0 = add(rig.bones[root].t, inv.dir(moved));
            for (k, lb) in ls.iter().enumerate() {
                let ph = legs[k]["phase"].as_f64().unwrap_or(0.0) as f32;
                let u = (t / cycle + ph).rem_euclid(1.0);
                let (off, up) = foot_path(u, duty, stride, lift);
                let target = add(add(feet0[k], mul(dir, off + fwd)), [0.0, up, 0.0]);
                miss = miss.max(ik::reach(&rig, &mut l, &lb.chain, target, knees[k], true));
            }
            l
        }).collect();
        let mut bones: Vec<usize> = ls.iter().flat_map(|l| l.chain.iter().copied()).collect();
        bones.sort_unstable();
        bones.dedup();
        let clip = Clip { rig: rn.clone(), duration: cycle, tracks: ik::bake(&rig, &times, &frames, &bones, Some(root)), ..Clip::default() };
        stage(ctx).clips.insert(id.to_string(), clip);
        Ok(json!({"id": id, "rig": rn, "frames": times.len(), "speed_m_s": speed, "worst_miss_mm": miss * 1000.0}))
    })
    .arg("id", "string", "片段名")
    .arg("rig", "string", "骨架")
    .arg("root", "string", "根骨(髋 / 骨盆)")
    .arg("legs", "{end: string, bones?: number, phase?: number, pole?: [number, number, number]}[]", "各条腿:脚那根骨、往上几根(缺省 2)、在周期里错开多少(0 … 1;两条腿 0 和 0.5,四条腿的小跑 0 / 0.5 / 0.5 / 0)、膝盖往哪边弯")
    .opt("cycle", "number", "1", "一个周期几秒")
    .opt("stride", "number", "0.3", "支撑相里脚相对身体往后走多远(米)")
    .opt("lift", "number", "0.06", "摆动时脚抬多高(米)")
    .opt("duty", "number", "0.6", "一个周期里支撑占几成(走 0.6、小跑 0.4)")
    .opt("bob", "number", "0.015", "根往下沉多少(米)")
    .opt("bob_freq", "number", "2", "一个周期里沉几次")
    .opt("dir", "[number, number, number]", "[0, 0, 1]", "往哪走(骨架坐标)")
    .opt("root_motion", "boolean", "false", "根真往前走(脚在世界里不动)")
    .opt("fps", "number", "30", "每秒烘几帧")
    .ret("{id: string, rig: string, frames: number, speed_m_s: number, worst_miss_mm: number}")
    .example(r#"{"id": "trot", "rig": "deer_rig", "root": "hips", "duty": 0.45, "legs": [{"end": "foot_fl", "phase": 0}, {"end": "foot_fr", "phase": 0.5}, {"end": "foot_bl", "phase": 0.5}, {"end": "foot_br", "phase": 0}]}"#);

    reg.command("clip.plant", "去滑步:片段 id 里每只脚(end 往上 bones 根)贴近地面(height 以内)又走得慢(speed 以下)的那几段当着地,脚钉在着地时的位置,前后 blend 秒里平滑接回原来的,腿用 IK 收;结果写回 id(into 给了就另存)", |ctx, a| {
        let st = stage(ctx);
        let id = args::s(a, "id", "");
        let base = st.clip(id)?.clone();
        let rig = st.rig(&base.rig)?.clone();
        let ls = crate::cmd_anim::limbs_pub(&rig, a, "feet")?;
        let fps = args::f(a, "fps", 30.0).clamp(1.0, 240.0);
        let (hmax, vmax, blend) = (args::f(a, "height", 0.03), args::f(a, "speed", 0.25), args::f(a, "blend", 0.08).max(1e-3));
        let times = ik::frame_times(base.duration.max(1.0 / fps), fps);
        let poses: Vec<Vec<Local>> = times.iter().map(|t| base.pose(&rig, *t)).collect();
        let feet: Vec<Vec<V3>> = ls.iter().map(|l| poses.iter().map(|p| rig.world(p)[*l.chain.last().unwrap()].t).collect()).collect();
        let floor = if a["floor"].is_number() { args::f(a, "floor", 0.0) } else { feet.iter().flatten().map(|p| p[1]).fold(f32::INFINITY, f32::min) };
        let n = times.len();
        let dt = 1.0 / fps;
        let mut targets: Vec<Vec<(V3, f32)>> = Vec::new();
        let (mut contacts, mut slide_before) = (0usize, 0f32);
        for f in &feet {
            let speed = |k: usize| { let (a0, b0) = (f[k.saturating_sub(1)], f[(k + 1).min(n - 1)]); let d = sub(b0, a0); fm::sqrtf(d[0] * d[0] + d[2] * d[2]) / (dt * ((k + 1).min(n - 1) - k.saturating_sub(1)).max(1) as f32) };
            let on: Vec<bool> = (0..n).map(|k| f[k][1] - floor < hmax && speed(k) < vmax).collect();
            let mut w = vec![(f[0], 0f32); n];
            let mut k = 0;
            while k < n {
                if !on[k] {
                    k += 1;
                    continue;
                }
                let s = k;
                while k < n && on[k] {
                    k += 1;
                }
                if k - s < 2 {
                    continue;
                }
                contacts += 1;
                let lock = (s..k).min_by(|x, y| speed(*x).total_cmp(&speed(*y))).map(|i| f[i]).unwrap();
                slide_before = slide_before.max((s..k).map(|i| { let d = sub(f[i], f[s]); fm::sqrtf(d[0] * d[0] + d[2] * d[2]) }).fold(0f32, f32::max));
                for (i, wi) in w.iter_mut().enumerate() {
                    let tt = times[i];
                    let wt = if (s..k).contains(&i) { 1.0 } else if i < s { (1.0 - (times[s] - tt) / blend).max(0.0) } else { (1.0 - (tt - times[k - 1]) / blend).max(0.0) };
                    if wt > wi.1 {
                        *wi = (lock, wt);
                    }
                }
            }
            targets.push(w);
        }
        let mut frames = poses.clone();
        let mut slide_after = 0f32;
        for (fi, lb) in ls.iter().enumerate() {
            for k in 0..n {
                let (lock, w) = targets[fi][k];
                if w > 0.0 {
                    let goal = lerp(feet[fi][k], lock, w * w * (3.0 - 2.0 * w));
                    ik::reach(&rig, &mut frames[k], &lb.chain, goal, lb.pole, true);
                }
            }
            let after: Vec<V3> = frames.iter().map(|p| rig.world(p)[*lb.chain.last().unwrap()].t).collect();
            for k in 1..n {
                if targets[fi][k].1 >= 1.0 && targets[fi][k - 1].1 >= 1.0 {
                    let d = sub(after[k], after[k - 1]);
                    slide_after = slide_after.max(fm::sqrtf(d[0] * d[0] + d[2] * d[2]));
                }
            }
        }
        let mut bones: Vec<usize> = ls.iter().flat_map(|l| l.chain.iter().copied()).collect();
        bones.sort_unstable();
        bones.dedup();
        let mut clip = base.clone();
        ik::merge(&mut clip.tracks, ik::bake(&rig, &times, &frames, &bones, None));
        let into = args::s(a, "into", id).to_string();
        stage(ctx).clips.insert(into.clone(), clip);
        Ok(json!({"id": into, "contacts": contacts, "floor": floor, "slide_before_mm": slide_before * 1000.0, "slide_after_mm": slide_after * 1000.0}))
    })
    .arg("id", "string", "片段")
    .arg("feet", "{end: string, bones?: number, pole?: [number, number, number]}[]", "各只脚:末端骨、往上几根")
    .opt("into", "string", "id", "存成哪个片段")
    .opt("height", "number", "0.03", "离地面多高以内算着地(米)")
    .opt("speed", "number", "0.25", "水平速度低于多少算着地(米 / 秒)")
    .opt("blend", "number", "0.08", "钉住前后过渡几秒")
    .opt("floor", "number", "整段里脚的最低点", "地面的高度")
    .opt("fps", "number", "30", "每秒烘几帧")
    .ret("{id: string, contacts: number, floor: number, slide_before_mm: number, slide_after_mm: number}")
    .example(r#"{"id": "walk", "feet": [{"end": "foot_l"}, {"end": "foot_r"}]}"#);

    reg.command("clip.retarget", "重定向:片段 from(在它自己的骨架上)烘到骨架 to 上,存成片段 id。骨按 map 配对,没给 map 按骨名认(去掉 mixamorig: 这类前缀,左右写法、常见别名统一);静止姿势不同(T 字对 A 字)的先对齐朝向;根的位移按根高之比缩放", |ctx, a| {
        let st = stage(ctx);
        let (id, from, to) = (args::s(a, "id", ""), args::s(a, "from", ""), args::s(a, "to", "").to_string());
        let clip = st.clip(from)?.clone();
        let (src, dst) = (st.rig(&clip.rig)?.clone(), st.rig(&to)?.clone());
        let map: Vec<(String, String)> = a["map"].as_object().map(|m| m.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string())).collect()).unwrap_or_default();
        for (s, d) in &map {
            if src.find(s).is_none() || dst.find(d).is_none() {
                return Err(args::bad("map", format!("{s} → {d}: {} has no such bone", if src.find(s).is_none() { "the source skeleton" } else { "the target skeleton" }), &a["map"]));
            }
        }
        let pairs = crate::retarget::pairs(&src, &dst, &map);
        if pairs.is_empty() {
            return Err(ApiError::bad_args("No bone of the two skeletons matches").hint("Give map: {source bone: target bone}"));
        }
        let root = match a["root"].as_array() {
            Some(r) if r.len() == 2 => Some((src.find(r[0].as_str().unwrap_or("")).ok_or_else(|| args::bad("root", "names a root bone the source skeleton lacks", &a["root"]))?, dst.find(r[1].as_str().unwrap_or("")).ok_or_else(|| args::bad("root", "names a root bone the target skeleton lacks", &a["root"]))?)),
            _ => None,
        };
        let scale = a["scale"].as_f64().map(|x| x as f32);
        let r = crate::retarget::run(&src, &dst, &clip, &pairs, root, scale, args::f(a, "fps", 30.0).clamp(1.0, 240.0));
        let all: Vec<usize> = (0..dst.bones.len()).collect();
        let root_b = root.map(|x| x.1).or_else(|| r.pairs.iter().find(|p| crate::retarget::canon(&src.bones[p.0].name) == "hips").map(|p| p.1)).or_else(|| r.pairs.first().map(|p| p.1));
        let mut out = Clip { rig: to.clone(), duration: clip.duration, tracks: ik::bake(&dst, &r.times, &r.frames, &all, root_b), morph: clip.morph.clone() };
        out.tracks.retain(|t| r.pairs.iter().any(|p| dst.bones[p.1].name == t.bone));
        let paired: Vec<(String, String)> = r.pairs.iter().map(|p| (src.bones[p.0].name.clone(), dst.bones[p.1].name.clone())).collect();
        let unpaired: Vec<&str> = dst.bones.iter().enumerate().filter(|(i, _)| !r.pairs.iter().any(|p| p.1 == *i)).map(|(_, b)| b.name.as_str()).collect();
        let res = json!({"id": id, "rig": to, "pairs": paired, "unpaired": unpaired, "root_scale": r.scale, "frames": r.times.len()});
        stage(ctx).clips.insert(id.to_string(), out);
        Ok(res)
    })
    .arg("id", "string", "烘出来的片段名")
    .arg("from", "string", "源片段(在它自己的骨架上)")
    .arg("to", "string", "目标骨架")
    .opt("map", "{[src: string]: string}", "按骨名自动认", "骨的配对:源骨名 → 目标骨名")
    .opt("root", "[string, string]", "髋", "(源根骨, 目标根骨)")
    .opt("scale", "number", "根高之比", "根的位移乘几倍")
    .opt("fps", "number", "30", "每秒烘几帧")
    .ret("{id: string, rig: string, pairs: [string, string][], unpaired: string[], root_scale: number, frames: number}")
    .example(r#"{"id": "walk", "from": "src.walk", "to": "body_rig"}"#);

    reg.command("clip.lipsync", "排口型:把一句台词(中文按字念成 a i u e o 几个口型元音,英文字母里的元音照认,标点停顿)或者现成的时间线 [[时刻, 元音], …](对好了配音的)烘成物体 obj 的形态键轨道;map 说元音用哪个形态键", |ctx, a| {
        let st = stage(ctx);
        let (id, obj) = (args::s(a, "id", ""), args::s(a, "obj", "").to_string());
        let m = &st.obj(&obj)?.mesh;
        let mut map: Vec<(char, String)> = Vec::new();
        for v in ['a', 'i', 'u', 'e', 'o'] {
            let name = a["map"][v.to_string()].as_str().map(str::to_string).or_else(|| [v.to_string(), format!("mouth_{v}"), format!("vowel_{v}"), v.to_uppercase().to_string()].into_iter().find(|n| m.morph(n).is_some()));
            if let Some(n) = name {
                if m.morph(&n).is_none() {
                    return Err(ApiError::not_found(format!("Object {obj} has no shape key {n}")).with("have", m.morphs.iter().map(|x| x.name.as_str()).collect::<Vec<_>>()));
                }
                map.push((v, n));
            }
        }
        if map.is_empty() {
            return Err(ApiError::bad_args(format!("Object {obj} has no mouth shape keys")).hint("Give map: {a: key name, i: …, u: …, e: …, o: …}"));
        }
        let (rate, start, attack) = (args::pos(a, "rate", 6.0)?, args::f(a, "start", 0.0), args::f(a, "attack", 0.05).max(0.0));
        let mut segs: Vec<(f32, f32, char)> = Vec::new();
        if let Some(tl) = a["timeline"].as_array() {
            let pts: Vec<(f32, char)> = tl.iter().filter_map(|k| Some((k[0].as_f64()? as f32, k[1].as_str()?.chars().next().unwrap_or('-')))).collect();
            for (k, p) in pts.iter().enumerate() {
                let end = pts.get(k + 1).map(|x| x.0).unwrap_or(p.0 + 1.0 / rate);
                segs.push((p.0, end, p.1));
            }
        } else {
            let text = args::s(a, "text", "");
            let mut t = start;
            let step = 1.0 / rate;
            for c in text.chars() {
                let vs: Vec<char> = if let Some(s) = engine_assets::hanvowel::vowels(c) {
                    s.chars().collect()
                } else if "aiueoAIUEO".contains(c) {
                    vec![c.to_ascii_lowercase()]
                } else if c.is_ascii_alphabetic() {
                    Vec::new()
                } else {
                    t += if "。！？.!?".contains(c) { step * 2.0 } else { step };
                    continue;
                };
                if vs.is_empty() {
                    t += step * 0.4;
                    continue;
                }
                let part = step / vs.len() as f32;
                for (k, v) in vs.iter().enumerate() {
                    segs.push((t + part * k as f32, t + part * (k + 1) as f32, *v));
                }
                t += step;
            }
        }
        if segs.is_empty() {
            return Err(ApiError::bad_args("The line has no words that can be spoken").hint("Give text (the line) or timeline ([[time, vowel], …])"));
        }
        let end = segs.iter().map(|s| s.1).fold(0f32, f32::max) + attack + 0.05;
        let fps = args::f(a, "fps", 60.0).clamp(10.0, 240.0);
        let times = ik::frame_times(end, fps);
        let vowels: Vec<char> = map.iter().map(|x| x.0).collect();
        let vals = mouth(&segs, &vowels, &times, attack, args::f(a, "strength", 1.0));
        let names: Vec<String> = map.iter().map(|x| x.1.clone()).collect();
        let rig = args::s(a, "rig", "").to_string();
        let mut clip = st.clips.get(id).filter(|_| args::b(a, "add", false)).cloned().unwrap_or(Clip { rig: rig.clone(), ..Clip::default() });
        clip.morph.retain(|t| t.obj != obj);
        clip.duration = clip.duration.max(end);
        clip.morph.push(MTrack { obj: obj.clone(), names: names.clone(), times, vals, step: false });
        let n = segs.len();
        st.clips.insert(id.to_string(), clip);
        Ok(json!({"id": id, "obj": obj, "keys": names, "segments": n, "duration": end}))
    })
    .arg("id", "string", "片段名")
    .arg("obj", "string", "带口型形态键的物体")
    .opt("text", "string", "", "台词(中文、英文)")
    .opt("timeline", "[number, string][]", "", "现成的时间线 [[时刻, \"a\" | \"i\" | \"u\" | \"e\" | \"o\" | \"-\"], …](\"-\" = 闭嘴)")
    .opt("map", "{a?: string, i?: string, u?: string, e?: string, o?: string}", "找叫 a / mouth_a / vowel_a 的键", "元音 → 形态键名")
    .opt("rate", "number", "6", "每秒念几个字")
    .opt("start", "number", "0", "从第几秒开始")
    .opt("attack", "number", "0.05", "每个口型张开 / 合上各用几秒")
    .opt("strength", "number", "1", "口型张多大(权重乘几)")
    .opt("rig", "string", "", "和哪副骨架的轨道放在同一段里")
    .opt("add", "boolean", "false", "往已有的片段 id 里加")
    .opt("fps", "number", "60", "每秒几个键")
    .ret("{id: string, obj: string, keys: string[], segments: number, duration: number}")
    .example(r#"{"id": "hello", "obj": "face", "text": "你好,世界。", "map": {"a": "mouth_a", "i": "mouth_i", "u": "mouth_u", "e": "mouth_e", "o": "mouth_o"}}"#);
}
