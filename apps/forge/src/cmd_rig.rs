use crate::args;
use crate::pose;
use crate::q;
use crate::rig::{Bone, Rig};
use crate::stage::stage;
use crate::weights;
use engine_api::{ApiError, Registry, Value, json};
use engine_core_mesh::v::*;

pub fn bone_set(rig: &Rig, a: &Value, only: &str, exclude: &str) -> Result<Vec<bool>, ApiError> {
    let hit = |pat: &str, name: &str| pat.strip_suffix('*').map_or(pat == name, |p| name.starts_with(p));
    let (inc, exc) = (args::strs(a, only), if exclude.is_empty() { Vec::new() } else { args::strs(a, exclude) });
    if inc.is_empty() && exc.is_empty() {
        return Ok(Vec::new());
    }
    for p in inc.iter().chain(&exc) {
        if !rig.bones.iter().any(|b| hit(p, &b.name)) {
            return Err(ApiError::not_found(format!("The skeleton has no bone {p}")).with("bones", rig.bones.iter().map(|b| b.name.as_str()).collect::<Vec<_>>()));
        }
    }
    Ok(rig.bones.iter().map(|b| (inc.is_empty() || inc.iter().any(|p| hit(p, &b.name))) && !exc.iter().any(|p| hit(p, &b.name))).collect())
}

pub fn register(reg: &mut Registry) {
    reg.command("rig.make", "用文本摆一副骨架:每根骨给名字、父骨、头(关节所在的位置)、尾(骨头另一端;不给 = 朝第一个子骨,没有子骨就顺着父骨的方向)。父骨要写在子骨前面", |ctx, a| {
        let id = args::s(a, "id", "");
        let list = a["bones"].as_array().filter(|l| !l.is_empty()).ok_or_else(|| args::bad("bones", "must be a list with at least one bone", &a["bones"]))?;
        let mut heads: Vec<V3> = Vec::new();
        let mut rig = Rig::default();
        for (i, b) in list.iter().enumerate() {
            let name = b["name"].as_str().filter(|n| !n.is_empty()).ok_or_else(|| args::bad("bones", format!("entry {} has no name", i + 1), b))?;
            if rig.find(name).is_some() {
                return Err(args::bad("bones", format!("has two bones named {name}"), b));
            }
            let parent = match b["parent"].as_str() {
                None | Some("") => -1,
                Some(p) => rig.find(p).ok_or_else(|| args::bad("bones", format!("{name} comes before its parent {p}: list parents first"), b))? as i32,
            };
            let head = args::v3(b, "head", [0.0; 3]).map_err(|_| args::bad("bones", format!("{name} needs head as [x, y, z]"), b))?;
            let tail = if b["tail"].is_array() { args::v3(b, "tail", head)? } else { [f32::NAN; 3] };
            let t = if parent >= 0 { sub(head, heads[parent as usize]) } else { head };
            heads.push(head);
            rig.bones.push(Bone { name: name.to_string(), parent, t, r: q::QID, s: [1.0; 3], tail });
        }
        for i in 0..rig.bones.len() {
            if rig.bones[i].tail[0].is_nan() {
                let child = rig.bones.iter().position(|b| b.parent == i as i32);
                rig.bones[i].tail = match (child, rig.bones[i].parent) {
                    (Some(c), _) => heads[c],
                    (None, p) if p >= 0 => madd(heads[i], sub(heads[i], heads[p as usize]), 0.5),
                    _ => add(heads[i], [0.0, 0.05, 0.0]),
                };
            }
        }
        let n = rig.bones.len();
        stage(ctx).rigs.insert(id.to_string(), rig);
        Ok(json!({"id": id, "bones": n}))
    })
    .arg("id", "string", "骨架名")
    .arg("bones", "{name: string, parent?: string, head: [number, number, number], tail?: [number, number, number]}[]", "各根骨(骨架的坐标 = 物体的坐标,米)")
    .ret("{id: string, bones: number}")
    .example(r#"{"id": "door", "bones": [{"name": "frame", "head": [0, 0, 0]}, {"name": "leaf", "parent": "frame", "head": [-0.45, 0, 0], "tail": [-0.45, 2, 0]}]}"#);

    reg.command("rig.skin", "自动蒙皮:给物体的每个顶点算它跟哪几根骨、各跟多少(按在模型里面走过去的路程;破洞、叠着的壳、几块拼的都能算)。物体就绑在这副骨架上了", |ctx, a| {
        let st = stage(ctx);
        let (id, rn) = (args::s(a, "id", ""), args::s(a, "rig", "").to_string());
        let rig = st.rig(&rn)?.clone();
        let ob = st.obj_mut(id)?;
        ob.mesh.transform(ob.xf);
        ob.xf = Xf::ID;
        let allow = bone_set(&rig, a, "only", "exclude")?;
        let mut mat_allow = Vec::new();
        for (mname, v) in a["mats"].as_object().into_iter().flatten() {
            let Some(mi) = ob.mesh.mats.iter().position(|x| x == mname) else {
                return Err(ApiError::not_found(format!("Object {id} has no material {mname}")).with("mats", ob.mesh.mats.clone()));
            };
            mat_allow.push((mi as u16, bone_set(&rig, &json!({"only": v}), "only", "")?));
        }
        let s = weights::auto(&mut ob.mesh, &rig, &weights::Opts { grid: args::u(a, "grid", 64).clamp(8, 256), falloff: args::f(a, "falloff", 3.0).clamp(0.5, 16.0), diffuse: args::u(a, "diffuse", 2).min(200), smooth: args::u(a, "smooth", 2).min(50), allow, mat_allow, max_influences: args::u(a, "max_influences", 4).clamp(1, 4) as usize, thick: args::b(a, "thick", false) });
        ob.rig = Some(rn);
        ob.follow = None;
        let owned: Vec<Value> = rig.bones.iter().zip(&s.owned).map(|(b, n)| json!([b.name, n])).collect();
        let empty: Vec<&str> = rig.bones.iter().zip(&s.owned).filter(|(_, n)| **n == 0).map(|(b, _)| b.name.as_str()).collect();
        Ok(json!({"id": id, "verts": ob.mesh.nv(), "inside_cells": s.cells, "unreached": s.unreached, "owned": owned, "bones_without_verts": empty}))
    })
    .arg("id", "string", "物体")
    .arg("rig", "string", "骨架")
    .opt("grid", "number", "64", "模型里面切成多细的小格来量路程(最长边的格数)")
    .opt("falloff", "number", "3", "权重随路程掉得多快(越大各骨的地盘分得越清、关节处过渡越窄)")
    .opt("diffuse", "number", "2", "在模型里面抹匀几遍(越多关节处的过渡越宽)")
    .opt("smooth", "number", "2", "算完沿网格在近处抹匀几遍")
    .opt("only", "string[]", "全部", "只让这几根骨分到顶点(骨名;名字以 * 结尾 = 前缀,如 \"spine*\")")
    .opt("exclude", "string[]", "", "这几根骨不分顶点(如指尖、末端辅助骨)")
    .opt("mats", "{[mat: string]: string[]}", "", "按材质限定:这种材质的面上的顶点只跟这几根骨(头发只跟头、裙摆只跟腰和大腿)")
    .opt("max_influences", "number", "4", "每个顶点至多跟几根骨(1 … 4)")
    .opt("thick", "boolean", "false", "路程按各骨所在部位的粗细折算:躯干的表面跟脊柱,不会被旁边的细胳膊抢走")
    .ret("{id: string, verts: number, inside_cells: number, unreached: number, owned: [string, number][], bones_without_verts: string[]}")
    .example(r#"{"id": "deer", "rig": "deer_rig"}"#);

    reg.command("rig.attach", "让整个物体刚性地跟着一根骨动(门扇、轮子、盖子这类机关:不变形,不用算权重)", |ctx, a| {
        let st = stage(ctx);
        let (id, rn, bone) = (args::s(a, "id", ""), args::s(a, "rig", "").to_string(), args::s(a, "bone", "").to_string());
        let rig = st.rig(&rn)?;
        if rig.find(&bone).is_none() {
            return Err(ApiError::not_found(format!("Skeleton {rn} has no bone {bone}")).with("bones", rig.bones.iter().map(|b| b.name.as_str()).collect::<Vec<_>>()));
        }
        let ob = st.obj_mut(id)?;
        ob.follow = Some((rn.clone(), bone.clone()));
        ob.rig = None;
        Ok(json!({"id": id, "rig": rn, "bone": bone}))
    })
    .arg("id", "string", "物体")
    .arg("rig", "string", "骨架")
    .arg("bone", "string", "跟哪根骨")
    .ret("{id: string, rig: string, bone: string}")
    .example(r#"{"id": "door_leaf", "rig": "door", "bone": "leaf"}"#);

    reg.command("rig.copy", "把物体 from 的蒙皮权重抄给 id(衣服、头发跟着身体):取最近一点的,两个物体要摆在同一位置。max_dist / min_dot = 离得远、朝向不合的点不抄,从周围补(结果多一项 robust);from_sel = 源只取这些面;clip + time = 源先摆成这个姿势(rig.fit 拟出来的),抄完用 rig.unpose 退回静止姿势", |ctx, a| {
        let st = stage(ctx);
        let (from, id) = (args::s(a, "from", ""), args::s(a, "id", ""));
        let src = st.obj(from)?.clone();
        let Some(rn) = src.rig.clone().filter(|_| src.mesh.skinned()) else {
            return Err(ApiError::bad_args(format!("Object {from} is not skinned yet")).hint("Run rig.skin on it first, or load a skinned model with file.load"));
        };
        let mut body = src.mesh.clone();
        body.transform(src.xf);
        let mask = bone_set(st.rig(&rn)?, a, "only", "exclude")?;
        let bones: Vec<u16> = mask.iter().enumerate().filter(|(_, k)| **k).map(|(i, _)| i as u16).collect();
        if ["max_dist", "min_dot", "from_sel", "clip"].iter().any(|k| !a[*k].is_null()) {
            return crate::cmd_rig2::copy_robust(st, a, &src, &rn, &bones);
        }
        let ob = st.obj_mut(id)?;
        ob.mesh.transform(ob.xf);
        ob.xf = Xf::ID;
        let far = if bones.is_empty() {
            weights::transfer(&body, &mut ob.mesh)
        } else {
            crate::carry::carry(&body, &mut ob.mesh, &crate::carry::What { skin: true, uv2: false, morphs: Some(&[]), attrs: false, bones: &bones }).farthest
        };
        ob.rig = Some(rn.clone());
        ob.follow = None;
        Ok(json!({"id": id, "rig": rn, "verts": ob.mesh.nv(), "farthest_mm": far * 1000.0}))
    })
    .arg("from", "string", "已经蒙好皮的物体(身体)")
    .arg("id", "string", "要抄权重的物体(衣服)")
    .opt("only", "string[]", "全部", "只认这几根骨(名字以 * 结尾 = 前缀)")
    .opt("exclude", "string[]", "", "不认这几根骨")
    .opt("max_dist", "number", "不筛", "离 from 的表面超过多少米的点不抄、改成补(给了这四项里的任何一项就走带筛选的一路;这一路同一处位置的几个顶点权重一样)")
    .opt("min_dot", "number", "0", "两边法线的点积不超过它的点不抄、改成补(带筛选的一路里;−2 = 不看法线)")
    .opt("from_sel", "object", "全部", "from 只取这些面(选区的写法见 livwerk help mesh.select)")
    .opt("clip", "string", "无", "from 先按这个片段摆好姿势再对(不叠形态键)")
    .opt("time", "number", "0", "片段里的哪一刻(秒)")
    .ret("{id: string, rig: string, verts: number, farthest_mm: number, robust?: {points: number, trusted: number, filled: number, islands: number, bones: number, residual: number}}")
    .example(r#"{"from": "body", "id": "shirt"}"#);

    reg.command("rig.check", "蒙皮体检:有顶点跟着的每根骨绕三根轴各掰 ±angle 度,量最坏的情形 —— 边被拉长到几倍、拧扁了多少个三角形、体积变了几成;另量串到远处的骨上的权重占几成(strayed_weight)、权重不归一的顶点数", |ctx, a| {
        let st = stage(ctx);
        let id = args::s(a, "id", "");
        let ob = st.obj(id)?;
        let Some(rig) = ob.rig.as_ref().filter(|_| ob.mesh.skinned()).and_then(|r| st.rigs.get(r)) else {
            return Err(ApiError::bad_args(format!("Object {id} is not skinned yet")).hint("Run rig.skin first"));
        };
        let mut m = ob.mesh.clone();
        m.transform(ob.xf);
        let s = pose::stress(&m, rig, args::f(a, "angle", 45.0));
        let loose = m.weights.iter().filter(|w| (w[0] + w[1] + w[2] + w[3] - 1.0).abs() > 1e-3).count();
        let rest = rig.rest_world();
        let seg = |p: V3, b: usize| {
            let (a, t) = (rest[b].t, rig.bones[b].tail);
            let ab = sub(t, a);
            let k = if dot(ab, ab) > 1e-20 { (dot(sub(p, a), ab) / dot(ab, ab)).clamp(0.0, 1.0) } else { 0.0 };
            dist(p, madd(a, ab, k))
        };
        let mut strayed = 0f64;
        for v in 0..m.nv() {
            let near = (0..rig.bones.len()).map(|b| seg(m.pos[v], b)).fold(f32::INFINITY, f32::min);
            for k in 0..4 {
                if m.weights[v][k] > 0.0 && seg(m.pos[v], m.joints[v][k] as usize) > 3.0 * near + 0.05 {
                    strayed += m.weights[v][k] as f64;
                }
            }
        }
        let strayed = (strayed / m.nv().max(1) as f64) as f32;
        let ok = s.stretch <= args::f(a, "max_stretch", 2.5) && loose == 0;
        let out = json!({"id": id, "ok": ok, "poses": s.poses, "worst_stretch": s.stretch, "worst_pose": s.worst, "crushed_tris": s.crushed, "volume_change": s.volume_change, "bad_weights": loose, "strayed_weight": strayed});
        if args::b(a, "strict", false) && !ok {
            return Err(ApiError::new("check_failed", format!("{id} failed the skin deformation check: {}", s.worst)).with("report", out).hint("Decrease rig.skin falloff for wider transitions or increase smooth. Move joints inside the model"));
        }
        Ok(out)
    })
    .arg("id", "string", "蒙了皮的物体")
    .opt("angle", "number", "45", "每根骨掰多少度")
    .opt("max_stretch", "number", "2.5", "边被拉长到几倍以内算过")
    .opt("strict", "boolean", "false", "不过就算命令失败(退出码 3)")
    .ret("{id: string, ok: boolean, poses: number, worst_stretch: number, worst_pose: string, crushed_tris: number, volume_change: number, bad_weights: number, strayed_weight: number}")
    .readonly()
    .example(r#"{"id": "deer", "strict": true}"#);

    reg.command("rig.list", "一副骨架里的骨:名字、父骨、头和尾的位置", |ctx, a| {
        let st = stage(ctx);
        let rig = st.rig(args::s(a, "id", ""))?;
        let rest = rig.rest_world();
        let bones: Vec<Value> = rig.bones.iter().zip(&rest).map(|(b, w)| json!({"name": b.name, "parent": if b.parent >= 0 { json!(rig.bones[b.parent as usize].name) } else { Value::Null }, "head": w.t, "tail": b.tail})).collect();
        Ok(json!({"id": args::s(a, "id", ""), "bones": bones}))
    })
    .arg("id", "string", "骨架")
    .ret("{id: string, bones: {name: string, parent: string | null, head: [number, number, number], tail: [number, number, number]}[]}")
    .readonly()
    .example(r#"{"id": "door"}"#);
}
