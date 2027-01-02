use crate::args;
use crate::clip::{Chan, Clip, Track};
use crate::q;
use crate::rigfit;
use crate::stage::{Obj, Stage, stage};
use crate::wtransfer;
use engine_api::{ApiError, Registry, Value, json};
use engine_core_mesh::v::*;

pub fn clip_mats(st: &Stage, a: &Value, rn: &str) -> Result<Vec<Xf>, ApiError> {
    let cn = a["clip"].as_str().ok_or_else(|| args::bad("clip", "must be the name of a clip", &a["clip"]))?;
    let clip = st.clip(cn)?;
    if clip.rig != rn {
        return Err(ApiError::bad_args(format!("Clip {cn} belongs to skeleton {}, not {rn}", clip.rig)));
    }
    let rig = st.rig(rn)?;
    Ok(rig.skin_mats(&clip.pose(rig, args::f(a, "time", 0.0))))
}

pub fn copy_robust(st: &mut Stage, a: &Value, src: &Obj, rn: &str, bones: &[u16]) -> Result<Value, ApiError> {
    let (from, id) = (args::s(a, "from", ""), args::s(a, "id", ""));
    let mut body = src.mesh.clone();
    if a["clip"].is_null() {
        body.transform(src.xf);
    } else {
        let mats = clip_mats(st, a, rn)?;
        let p: Vec<V3> = body.pos.iter().map(|p| src.xf.point(*p)).collect();
        let n: Vec<V3> = body.nrm.iter().map(|n| src.xf.normal(*n)).collect();
        (body.pos, body.nrm) = crate::clip::skin(&p, &n, &body.joints, &body.weights, &mats);
    }
    let from_tris = if a["from_sel"].is_null() { None } else { Some(crate::sel::eval(st, &src.mesh, src.xf, &a["from_sel"])?) };
    if from_tris.as_ref().is_some_and(|m| !m.iter().any(|x| *x)) {
        return Err(args::bad("from_sel", "No face is selected", &a["from_sel"]).with("mats", src.mesh.mats.clone()));
    }
    if body.nt() == 0 {
        return Err(ApiError::bad_args(format!("Object {from} has no triangles")));
    }
    let o = wtransfer::Opts { max_dist: if a["max_dist"].is_null() { f32::INFINITY } else { args::pos(a, "max_dist", 0.03)? }, min_dot: args::f(a, "min_dot", 0.0), from_tris: from_tris.as_deref(), bones };
    let ob = st.obj_mut(id)?;
    ob.mesh.transform(ob.xf);
    ob.xf = Xf::ID;
    let r = wtransfer::transfer(&body, &mut ob.mesh, &o);
    ob.rig = Some(rn.to_string());
    ob.follow = None;
    Ok(json!({"id": id, "rig": rn, "verts": ob.mesh.nv(), "farthest_mm": r.farthest * 1000.0,
        "robust": {"points": r.points, "trusted": r.trusted, "filled": r.filled, "islands": r.islands, "bones": r.bones, "residual": r.residual}}))
}

pub fn register(reg: &mut Registry) {
    reg.command("rig.unpose", "把摆着姿势的蒙皮物体退回静止姿势:物体现在是片段 clip 在 time 那一刻的样子(比如 rig.fit 拟出姿势、rig.copy 抄来权重的低模)。物体的摆放先烘进顶点。两根骨对着拧、退不回去的点按权重最大的骨算,flat 报几个", |ctx, a| {
        let st = stage(ctx);
        let id = args::s(a, "id", "");
        let ob = st.obj(id)?;
        let Some(rn) = ob.rig.clone().filter(|_| ob.mesh.skinned()) else {
            return Err(ApiError::bad_args(format!("Object {id} is not skinned yet")).hint("Run rig.copy (with clip) or rig.skin first"));
        };
        let mats = clip_mats(st, a, &rn)?;
        let ob = st.obj_mut(id)?;
        ob.mesh.transform(ob.xf);
        ob.xf = Xf::ID;
        let (flat, far) = wtransfer::unpose(&mut ob.mesh, &mats);
        let mut out = crate::cmd_mesh::brief(id, &ob.mesh);
        out["rig"] = json!(rn);
        out["flat"] = json!(flat);
        out["farthest_move_mm"] = json!(far * 1000.0);
        Ok(out)
    })
    .arg("id", "string", "蒙了皮、顶点摆在片段那个姿势里的物体")
    .arg("clip", "string", "片段名(物体现在的姿势)")
    .opt("time", "number", "0", "片段里的哪一刻(秒)")
    .ret("{id: string, verts: number, tris: number, size: [number, number, number], rig: string, flat: number, farthest_move_mm: number}")
    .example(r#"{"id": "low", "clip": "fit"}"#);

    reg.command("rig.fit", "骨架拟合:给带蒙皮的角色 id 摆姿势,让它的表面对到目标 target(没有骨架的高模)上;只转关节、挪根骨,不改骨长。姿势存成片段 into,目标的缩放烘进它的顶点(apply)。之后 rig.copy {from: id, id: 低模, clip: into} → rig.unpose。attract = 吸到目标表面的区(脸、手);hinge = 只罚跑到外面的区(衣服盖着的)。姿势离静止太远要给 init;看不见的关节用 fixed 定死", |ctx, a| {
        let st = stage(ctx);
        let (id, tid) = (args::s(a, "id", ""), args::s(a, "target", ""));
        let ob = st.obj(id)?;
        let Some(rn) = ob.rig.clone().filter(|_| ob.mesh.skinned()) else {
            return Err(ApiError::bad_args(format!("Object {id} is not skinned yet")).hint("Needs a character with a skeleton and weights (from file.load, or after rig.skin)"));
        };
        let rig = st.rig(&rn)?.clone();
        let find = |name: &str| rig.find(name).ok_or_else(|| ApiError::not_found(format!("Skeleton {rn} has no bone {name}")).with("bones", rig.bones.iter().map(|b| b.name.as_str()).collect::<Vec<_>>()));
        let root = if a["root"].is_null() { 0 } else { find(args::s(a, "root", ""))? };
        let mut local = rig.rest_local();
        let mut fixed = vec![false; rig.bones.len()];
        for (key, lock) in [("init", false), ("fixed", true)] {
            for (name, v) in a[key].as_object().into_iter().flatten() {
                let b = find(name)?;
                local[b].1 = q::mul(rig.bones[b].r, q::euler(args::v3(&json!({"e": v}), "e", [0.0; 3])?));
                fixed[b] = fixed[b] || lock;
            }
        }
        let m = &ob.mesh;
        let mark = |tris: Option<Vec<bool>>| -> Vec<bool> {
            let mut v = vec![false; m.nv()];
            for t in 0..m.nt() {
                if tris.as_ref().is_none_or(|s| s[t]) {
                    for x in m.tri(t) {
                        v[x] = true;
                    }
                }
            }
            v
        };
        let hinge = if a["hinge"].is_null() { vec![false; m.nv()] } else { mark(Some(crate::sel::eval(st, m, ob.xf, &a["hinge"])?)) };
        let attract = if a["attract"].is_null() { mark(None).iter().zip(&hinge).map(|(x, h)| *x && !*h).collect() } else { mark(Some(crate::sel::eval(st, m, ob.xf, &a["attract"])?)) };
        let cand: Vec<usize> = (0..m.nv()).filter(|v| attract[*v] || hinge[*v]).collect();
        let stride = cand.len().div_ceil(args::u(a, "samples", 20000).max(100) as usize).max(1);
        let samples: Vec<rigfit::Sample> = cand.iter().step_by(stride).map(|&v| rigfit::Sample { pos: ob.xf.point(m.pos[v]), nrm: ob.xf.normal(m.nrm[v]), joints: m.joints[v], weights: m.weights[v], attract: attract[v] }).collect();
        if samples.is_empty() {
            return Err(ApiError::bad_args("attract / hinge selects no face"));
        }
        let fit: Vec<usize> = if a["bones"].is_null() {
            let mut share = vec![0f32; rig.bones.len()];
            for s in &samples {
                for k in 0..4 {
                    if let Some(x) = share.get_mut(s.joints[k] as usize) {
                        *x += s.weights[k];
                    }
                }
            }
            for b in (0..rig.bones.len()).rev() {
                let p = rig.bones[b].parent;
                if p >= 0 {
                    share[p as usize] += share[b];
                }
            }
            let skip = crate::cmd_rig::bone_set(&rig, a, "", "exclude")?;
            (0..rig.bones.len()).filter(|b| *b != root && !fixed[*b] && share[*b] >= 0.02 * samples.len() as f32 && skip.get(*b).copied().unwrap_or(true)).collect()
        } else {
            let mut l = Vec::new();
            for n in args::strs(a, "bones") {
                let b = find(&n)?;
                if b != root && !fixed[b] {
                    l.push(b);
                }
            }
            l
        };
        let tgt = st.obj(tid)?;
        let soup: Vec<[V3; 3]> = (0..tgt.mesh.nt()).map(|t| tgt.mesh.tri_pos(t).map(|p| tgt.xf.point(p))).collect();
        if soup.is_empty() {
            return Err(ApiError::bad_args(format!("Target {tid} has no triangles")));
        }
        let scale = args::b(a, "scale", true);
        let bbox = |it: &mut dyn Iterator<Item = V3>| it.fold(([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]), |(lo, hi), p| (vmin(lo, p), vmax(hi, p)));
        let (bd, bt) = (bbox(&mut m.pos.iter().map(|p| ob.xf.point(*p))), bbox(&mut soup.iter().flatten().copied()));
        let s0 = if !a["scale_init"].is_null() { args::pos(a, "scale_init", 1.0)? } else if scale { ((bd.1[1] - bd.0[1]) / (bt.1[1] - bt.0[1]).max(1e-6)).max(1e-6) } else { 1.0 };
        if args::b(a, "align", true) && rig.bones[root].parent < 0 {
            let mid = |b: &(V3, V3), k: usize| (b.0[k] + b.1[k]) * 0.5;
            local[root].0 = add(local[root].0, [mid(&bt, 0) * s0 - mid(&bd, 0), bt.0[1] * s0 - bd.0[1], mid(&bt, 2) * s0 - mid(&bd, 2)]);
        }
        let o = rigfit::Opts { root, root_rot: args::b(a, "root_rot", true), fit: fit.clone(), scale, iters: args::u(a, "iters", 60).clamp(1, 2000) as usize, margin: args::f(a, "margin", 0.004), max_dist: args::pos(a, "max_dist", 0.25)?, warmup: args::f(a, "warmup", 0.15).clamp(0.0, 0.9), stiff: args::f(a, "stiff", 1e-4).max(0.0), twist: args::f(a, "twist", 3e-4).max(0.0) };
        let r = rigfit::fit(&rig, local, &samples, &soup, s0, &o);
        let key = |bone: &str, chan: Chan, vals: Vec<f32>| Track { bone: bone.to_string(), chan, times: vec![0.0], vals, step: false };
        let mut tracks = vec![key(&rig.bones[root].name, Chan::T, r.local[root].0.to_vec())];
        let mut moved = serde_json::Map::new();
        for (b, bone) in rig.bones.iter().enumerate() {
            let d = q::mul([-bone.r[0], -bone.r[1], -bone.r[2], bone.r[3]], r.local[b].1);
            let deg = 2.0 * engine_core_base::fm::acosf(d[3].abs().min(1.0)) * 57.295_78;
            if deg > 1e-3 {
                tracks.push(key(&bone.name, Chan::R, r.local[b].1.to_vec()));
                moved.insert(bone.name.clone(), json!(deg));
            }
        }
        let into = if a["into"].is_null() { format!("{id}.fit") } else { args::s(a, "into", "").to_string() };
        st.clips.insert(into.clone(), Clip { rig: rn.clone(), duration: 0.0, tracks, morph: Vec::new() });
        if args::b(a, "apply", true) {
            let t = st.obj_mut(tid)?;
            t.mesh.transform(Xf::scale([r.scale; 3]).mul(t.xf));
            t.xf = Xf::ID;
        }
        Ok(json!({"id": id, "target": tid, "rig": rn, "clip": into, "scale": r.scale, "scale_init": s0, "root": rig.bones[root].name, "root_pos": r.local[root].0, "bones": fit.iter().map(|b| rig.bones[*b].name.as_str()).collect::<Vec<_>>(), "turned_deg": moved,
            "samples": samples.len(), "attract": {"n": r.attract_n, "median_mm": r.attract_mm[0], "p95_mm": r.attract_mm[1]}, "hinge": {"n": r.hinge_n, "outside_share": r.outside},
            "history": r.hist.iter().map(|h| json!([h.0, h.1, h.2])).collect::<Vec<_>>()}))
    })
    .arg("id", "string", "带骨架和蒙皮的角色(骨长不变)")
    .arg("target", "string", "要对上去的物体(图生 3D 的高模)")
    .opt("into", "string", "<id>.fit", "拟出来的姿势存成这个片段")
    .opt("bones", "string[]", "管着 2% 以上取样点的骨", "只拟这几根骨的转动(根骨另算)")
    .opt("exclude", "string[]", "", "不拟这几根骨(没给 bones 时;名字以 * 结尾 = 前缀)")
    .opt("root", "string", "第一根骨", "根骨:它的平移总是拟")
    .opt("root_rot", "boolean", "true", "根骨的转动拟不拟")
    .opt("scale", "boolean", "true", "目标的整体缩放拟不拟(图生 3D 的模型多半不是按米做的)")
    .opt("scale_init", "number", "两边的高之比", "缩放的初值(目标 × 它 = 米)")
    .opt("apply", "boolean", "true", "把拟出来的缩放(连同目标的摆放)烘进目标的顶点")
    .opt("align", "boolean", "true", "开始前根骨先挪到两边的包围盒脚底对齐、前后左右居中(朝向不管:目标要先转到和角色同一个朝向)")
    .opt("attract", crate::sel::TY, "全部(除了 hinge)", "角色上吸到目标表面的面(选区的写法见 livwerk help mesh.select)")
    .opt("hinge", crate::sel::TY, "无", "角色上只罚跑到目标外面的面(衣服、头发盖着的地方)")
    .opt("init", "{[bone: string]: [number, number, number]}", "静止姿势", "各骨的初值:相对静止姿势转多少度(欧拉角,同 clip.make 的 rot)")
    .opt("fixed", "{[bone: string]: [number, number, number]}", "", "定死不拟的骨和它们的角度(鞋里的脚这类看不见的)")
    .opt("samples", "number", "20000", "角色上取多少个点")
    .opt("iters", "number", "60", "迭代几步(每步重找对应)")
    .opt("warmup", "number", "0.15", "开头这么多成的步只动根骨(骨的转动和缩放先不动)")
    .opt("stiff", "number", "0.0001", "往初始姿势拉的分量里管弯的那一份(1 弧度的弯 ≈ 每个取样点差 1 厘米那么要紧)。太小:衣服盖着的脊柱一节一节来回弯、缩放跟着初值走(真素材上 0.000001 时从两个初值收到 1.82 和 1.99,0.0001 时都收到 1.93);太大:离初值远的姿势拟不到位(给 init,或者调小)")
    .opt("twist", "number", "0.0003", "往初始姿势拉的分量里管拧的那一份(骨绕自己的轴转:表面数据看不出来,拉得紧)")
    .opt("margin", "number", "0.004", "hinge:离目标表面里面不到这么远(米)就开始罚")
    .opt("max_dist", "number", "0.25", "对应点离得超过这么远(米)的不算")
    .ret("{id: string, target: string, rig: string, clip: string, scale: number, scale_init: number, root: string, root_pos: [number, number, number], bones: string[], turned_deg: {[bone: string]: number}, samples: number, attract: {n: number, median_mm: number, p95_mm: number}, hinge: {n: number, outside_share: number}, history: [number, number, number][]}")
    .example(r#"{"id": "body", "target": "hp", "hinge": {"mat": "torso"}, "fixed": {"lFoot": [35, 0, 0], "rFoot": [35, 0, 0]}}"#);
}
