use crate::args;
use crate::clip::{Clip, lerp_keys};
use crate::ik;
use crate::rig::{Local, Rig};
use crate::stage::stage;
use engine_api::{ApiError, Registry, Value, json};
use engine_core_base::fm;
use engine_core_mesh::v::*;

pub struct Limb {
    pub chain: Vec<usize>,
    pub pole: Option<V3>,
}

pub fn limbs_pub(rig: &Rig, v: &Value, key: &str) -> Result<Vec<Limb>, ApiError> {
    limbs(rig, v, key)
}

fn limbs(rig: &Rig, v: &Value, key: &str) -> Result<Vec<Limb>, ApiError> {
    let list = v[key].as_array().filter(|l| !l.is_empty()).ok_or_else(|| args::bad(key, "must be a list with at least one entry", &v[key]))?;
    let mut out = Vec::new();
    for g in list {
        let end = args::s(g, "end", "");
        let e = rig.find(end).ok_or_else(|| ApiError::not_found(format!("The skeleton has no bone {end}")).with("bones", rig.bones.iter().map(|b| b.name.as_str()).collect::<Vec<_>>()))?;
        let chain = ik::chain_of(rig, e, args::u(g, "bones", 2).clamp(1, 16) as usize);
        let pole = if g["pole"].is_array() { Some(args::v3(g, "pole", [0.0; 3])?) } else { None };
        out.push(Limb { chain, pole });
    }
    Ok(out)
}

fn vkeys(v: &Value) -> Option<Vec<(f32, V3)>> {
    let mut out: Vec<(f32, V3)> = v.as_array()?.iter().filter_map(|k| Some((k[0].as_f64()? as f32, [k[1][0].as_f64()? as f32, k[1][1].as_f64()? as f32, k[1][2].as_f64()? as f32]))).collect();
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    (!out.is_empty()).then_some(out)
}

fn vat(k: &[(f32, V3)], t: f32) -> V3 {
    let i = k.partition_point(|x| x.0 <= t);
    if i == 0 {
        return k[0].1;
    }
    if i >= k.len() {
        return k[k.len() - 1].1;
    }
    let s = k[i].0 - k[i - 1].0;
    lerp(k[i - 1].1, k[i].1, if s > 1e-9 { (t - k[i - 1].0) / s } else { 0.0 })
}

fn base_pose(rig: &Rig, base: Option<&Clip>, t: f32) -> Vec<Local> {
    base.map(|c| c.pose(rig, t)).unwrap_or_else(|| rig.rest_local())
}

fn finish(rig_name: &str, rig: &Rig, base: Option<&Clip>, times: &[f32], frames: &[Vec<Local>], bones: &[usize], root: Option<usize>) -> Clip {
    let mut clip = base.cloned().unwrap_or(Clip { rig: rig_name.to_string(), ..Clip::default() });
    clip.rig = rig_name.to_string();
    clip.duration = clip.duration.max(*times.last().unwrap_or(&0.0));
    ik::merge(&mut clip.tracks, ik::bake(rig, times, frames, bones, root));
    clip
}

fn chain_bones(ls: &[Limb]) -> Vec<usize> {
    let mut b: Vec<usize> = ls.iter().flat_map(|l| l.chain.iter().copied()).collect();
    b.sort_unstable();
    b.dedup();
    b
}

pub fn register(reg: &mut Registry) {
    reg.command("clip.ik", "用 IK 目标烘片段:每个目标让一条链(end 往上 bones 根)的末端够到 target 的轨迹([[时刻, [x, y, z]], …],骨架坐标),或者 pin = 钉在某一时刻它所在的位置(脚站住、手扶着桌子);底子是片段 from(没给 = 静止姿势)。按 fps 逐帧解、烘成普通的旋转轨道", |ctx, a| {
        let st = stage(ctx);
        let id = args::s(a, "id", "");
        let base = match a["from"].as_str() { Some(c) => Some(st.clip(c)?.clone()), None => None };
        let rn = base.as_ref().map(|c| c.rig.clone()).unwrap_or_else(|| args::s(a, "rig", "").to_string());
        let rig = st.rig(&rn)?.clone();
        let ls = limbs(&rig, a, "goals")?;
        let goals = a["goals"].as_array().cloned().unwrap_or_default();
        let fps = args::f(a, "fps", 30.0).clamp(1.0, 240.0);
        let span = goals.iter().filter_map(|g| vkeys(&g["target"])).filter_map(|k| k.last().map(|x| x.0)).fold(0f32, f32::max);
        let dur = args::f(a, "duration", base.as_ref().map(|c| c.duration).unwrap_or(span).max(span)).max(1.0 / fps);
        let times = ik::frame_times(dur, fps);
        let pins: Vec<Option<V3>> = goals.iter().zip(&ls).map(|(g, l)| g["pin"].as_f64().map(|t| rig.world(&base_pose(&rig, base.as_ref(), t as f32))[*l.chain.last().unwrap()].t)).collect();
        let tracks: Vec<Option<Vec<(f32, V3)>>> = goals.iter().map(|g| vkeys(&g["target"])).collect();
        if goals.iter().zip(&tracks).zip(&pins).any(|((_, t), p)| t.is_none() && p.is_none()) {
            return Err(args::bad("goals", "needs target (a path) or pin (hold the position of a moment) for every goal", &a["goals"]));
        }
        let mut miss = 0f32;
        let frames: Vec<Vec<Local>> = times.iter().map(|&t| {
            let mut l = base_pose(&rig, base.as_ref(), t);
            for (k, lb) in ls.iter().enumerate() {
                let target = tracks[k].as_ref().map(|tr| vat(tr, t)).or(pins[k]).unwrap();
                miss = miss.max(ik::reach(&rig, &mut l, &lb.chain, target, lb.pole, args::b(&goals[k], "keep_rot", true)));
            }
            l
        }).collect();
        let clip = finish(&rn, &rig, base.as_ref(), &times, &frames, &chain_bones(&ls), None);
        stage(ctx).clips.insert(id.to_string(), clip);
        Ok(json!({"id": id, "rig": rn, "frames": times.len(), "duration": dur, "worst_miss_mm": miss * 1000.0}))
    })
    .arg("id", "string", "烘出来的片段名")
    .arg("goals", "{end: string, bones?: number, target?: [number, [number, number, number]][], pin?: number, pole?: [number, number, number], keep_rot?: boolean}[]", "IK 目标:末端骨、往上几根(缺省 2:大腿—小腿—脚)、轨迹或钉住的时刻、膝 / 肘往哪边弯、末端骨保不保持原来的朝向")
    .opt("from", "string", "", "底子片段(没给 = 静止姿势,要给 rig)")
    .opt("rig", "string", "", "没有底子片段时用哪副骨架")
    .opt("fps", "number", "30", "每秒烘几帧")
    .opt("duration", "number", "底子片段的长度 / 轨迹的最后一个时刻", "片段多长(秒)")
    .ret("{id: string, rig: string, frames: number, duration: number, worst_miss_mm: number}")
    .example(r#"{"id": "reach", "rig": "body_rig", "goals": [{"end": "hand_r", "target": [[0, [0.3, 1.0, 0.2]], [1, [0.4, 1.3, 0.3]]]}]}"#);

    crate::cmd_anim2::register(reg);
}

pub fn foot_path(u: f32, duty: f32, stride: f32, lift: f32) -> (f32, f32) {
    if u < duty {
        (stride * (0.5 - u / duty), 0.0)
    } else {
        let s = (u - duty) / (1.0 - duty).max(1e-4);
        let e = s * s * (3.0 - 2.0 * s);
        (stride * (e - 0.5), lift * fm::sinf(s * core::f32::consts::PI))
    }
}

pub fn mouth(segs: &[(f32, f32, char)], vowels: &[char], times: &[f32], attack: f32, strength: f32) -> Vec<f32> {
    let mut vals = Vec::with_capacity(times.len() * vowels.len());
    for &t in times {
        for v in vowels {
            let mut w = 0f32;
            for (a, b, _) in segs.iter().filter(|s| s.2 == *v) {
                let k = [(a - attack, 0.0), (a + attack.min((b - a) * 0.5), 1.0), (b - attack.min((b - a) * 0.5), 1.0), (b + attack, 0.0)];
                w = w.max(lerp_keys(&k, t));
            }
            vals.push((w * strength).clamp(0.0, 1.0));
        }
    }
    vals
}
