use crate::args;
use crate::clip::{Clip, MTrack};
use crate::cmd_mesh::brief;
use crate::morph;
use crate::stage::stage;
use engine_api::{ApiError, Registry, Value, json};
use engine_core_mesh::v::*;

fn names_or_all(a: &Value, have: &[String]) -> Result<Vec<String>, ApiError> {
    let n = args::strs(a, "names");
    for x in &n {
        if !have.contains(x) {
            return Err(ApiError::not_found(format!("No shape key {x}")).with("have", have.to_vec()));
        }
    }
    Ok(if n.is_empty() { have.to_vec() } else { n })
}

pub fn register(reg: &mut Registry) {
    reg.command("shapekey.list", "物体的形态键:名字、缺省权重、动了几个顶点、最大位移、带不带法线增量", |ctx, a| {
        let st = stage(ctx);
        let id = args::s(a, "id", "");
        let m = &st.obj(id)?.mesh;
        let list: Vec<Value> = m.morphs.iter().map(|k| json!({"name": k.name, "weight": k.weight, "moved": k.moved(1e-6), "max_mm": k.dpos.iter().map(|d| len(*d)).fold(0f32, f32::max) * 1000.0, "normals": !k.dnrm.is_empty()})).collect();
        Ok(json!({"id": id, "verts": m.nv(), "morphs": list}))
    })
    .arg("id", "string", "物体")
    .ret("{id: string, verts: number, morphs: {name: string, weight: number, moved: number, max_mm: number, normals: boolean}[]}")
    .readonly()
    .example(r#"{"id": "face"}"#);

    reg.command("shapekey.check", "形态键体检:满权重时翻了几个三角形、有没有坏数(NaN)、最大位移;symmetric = 量左右对不对称(和自己的镜像差多少)", |ctx, a| {
        let st = stage(ctx);
        let id = args::s(a, "id", "");
        let m = &st.obj(id)?.mesh;
        let have: Vec<String> = m.morphs.iter().map(|k| k.name.clone()).collect();
        let pick = names_or_all(a, &have)?;
        let mirror = args::b(a, "symmetric", false).then(|| morph::mirror_map(&m.pos, 0, 0.001).0);
        let mut bad = 0;
        let mut rows = Vec::new();
        for k in m.morphs.iter().filter(|k| pick.contains(&k.name)) {
            let nan = k.dpos.iter().chain(&k.dnrm).flatten().filter(|x| !x.is_finite()).count();
            let mut flipped = 0;
            for t in 0..m.nt() {
                let [a0, b0, c0] = m.tri(t);
                let p = |v: usize| add(m.pos[v], k.dpos[v]);
                let (n0, n1) = (m.face_normal(t), cross(sub(p(b0), p(a0)), sub(p(c0), p(a0))));
                if dot(n0, n0) > 1e-20 && dot(n0, n1) < 0.0 {
                    flipped += 1;
                }
            }
            let asym = mirror.as_ref().map(|map| (0..m.nv()).map(|v| {
                let mut d = k.dpos[map[v] as usize];
                d[0] = -d[0];
                dist(d, k.dpos[v])
            }).fold(0f32, f32::max) * 1000.0);
            if nan > 0 || flipped > 0 {
                bad += 1;
            }
            rows.push(json!({"name": k.name, "max_mm": k.dpos.iter().map(|d| len(*d)).fold(0f32, f32::max) * 1000.0, "moved": k.moved(1e-6), "flipped_tris": flipped, "nan": nan, "asymmetry_mm": asym}));
        }
        let out = json!({"id": id, "ok": bad == 0, "bad": bad, "morphs": rows});
        if args::b(a, "strict", false) && bad > 0 {
            return Err(ApiError::new("check_failed", format!("{id}: {bad} morph targets have inverted faces or non-finite values at full weight")).with("report", out));
        }
        Ok(out)
    })
    .arg("id", "string", "物体")
    .opt("names", "string[]", "全部", "只查这几个")
    .opt("symmetric", "boolean", "false", "量左右不对称(沿 x 镜像)")
    .opt("strict", "boolean", "false", "不过就算命令失败(退出码 3)")
    .ret("{id: string, ok: boolean, bad: number, morphs: {name: string, max_mm: number, moved: number, flipped_tris: number, nan: number, asymmetry_mm: number | null}[]}")
    .readonly()
    .example(r#"{"id": "face", "symmetric": true, "strict": true}"#);

    reg.command("shapekey.edit", "改形态键:weight = 缺省权重;rename = 改名;scale = 位移乘几倍;clean = 比这还小的位移(米)清零;remove = 删掉。names 没给 = 全部", |ctx, a| {
        let st = stage(ctx);
        let id = args::s(a, "id", "");
        let ob = st.obj_mut(id)?;
        let have: Vec<String> = ob.mesh.morphs.iter().map(|k| k.name.clone()).collect();
        let pick = names_or_all(a, &have)?;
        let rename = a["rename"].as_str();
        if rename.is_some() && pick.len() != 1 {
            return Err(args::bad("rename", "Only one key can be renamed at a time (one entry in names)", &a["rename"]));
        }
        if let Some(r) = rename.filter(|r| have.iter().any(|h| h == r)) {
            return Err(args::bad("rename", format!("{r} already exists"), &a["rename"]));
        }
        for k in ob.mesh.morphs.iter_mut().filter(|k| pick.contains(&k.name)) {
            if a["weight"].is_number() {
                k.weight = args::f(a, "weight", 0.0);
            }
            if a["scale"].is_number() {
                let s = args::f(a, "scale", 1.0);
                k.dpos.iter_mut().chain(k.dnrm.iter_mut()).for_each(|d| *d = mul(*d, s));
            }
            if a["clean"].is_number() {
                let tol = args::f(a, "clean", 0.0);
                for d in &mut k.dpos {
                    if len(*d) < tol {
                        *d = [0.0; 3];
                    }
                }
            }
            if let Some(r) = rename {
                k.name = r.to_string();
            }
        }
        if args::b(a, "remove", false) {
            ob.mesh.morphs.retain(|k| !pick.contains(&k.name));
        }
        let mut out = brief(id, &ob.mesh);
        out["morphs"] = json!(ob.mesh.morphs.iter().map(|k| json!({"name": k.name, "weight": k.weight})).collect::<Vec<_>>());
        Ok(out)
    })
    .arg("id", "string", "物体")
    .opt("names", "string[]", "全部", "改哪几个")
    .opt("weight", "number", "", "缺省权重")
    .opt("rename", "string", "", "新名字")
    .opt("scale", "number", "", "位移乘几倍")
    .opt("clean", "number", "", "比这还小的位移清零(米)")
    .opt("remove", "boolean", "false", "删掉")
    .ret("{id: string, morphs: {name: string, weight: number}[]}")
    .example(r#"{"id": "face", "names": ["smile"], "weight": 0.2}"#);

    reg.command("shapekey.normals", "按形态键满权重时的形状重算它们的法线增量(平滑法线转多少,加在每个顶点自己的法线上;硬边两侧各转各的)", |ctx, a| {
        let st = stage(ctx);
        let id = args::s(a, "id", "");
        let ob = st.obj_mut(id)?;
        let have: Vec<String> = ob.mesh.morphs.iter().map(|k| k.name.clone()).collect();
        let pick = names_or_all(a, &have)?;
        for i in 0..ob.mesh.morphs.len() {
            if pick.contains(&ob.mesh.morphs[i].name) {
                ob.mesh.morphs[i].dnrm = morph::normal_delta(&ob.mesh, i);
            }
        }
        Ok(json!({"id": id, "done": pick}))
    })
    .arg("id", "string", "物体")
    .opt("names", "string[]", "全部", "算哪几个")
    .ret("{id: string, done: string[]}")
    .example(r#"{"id": "face"}"#);

    reg.command("shapekey.bake", "把形态键按权重烘进形状(体型定下来了、修正键并进底模);烘过的键删掉(keep = true 留着)", |ctx, a| {
        let st = stage(ctx);
        let id = args::s(a, "id", "");
        let ob = st.obj_mut(id)?;
        let map = a["weights"].as_object().ok_or_else(|| args::bad("weights", "must be {key: weight}", &a["weights"]))?;
        let mut w = vec![0f32; ob.mesh.morphs.len()];
        for (k, v) in map {
            let i = ob.mesh.morph(k).ok_or_else(|| ApiError::not_found(format!("No shape key {k}")))?;
            w[i] = v.as_f64().unwrap_or(0.0) as f32;
        }
        ob.mesh.apply_morphs(&w);
        if !args::b(a, "keep", false) {
            ob.mesh.morphs.retain(|k| !map.contains_key(&k.name));
        }
        Ok(brief(id, &ob.mesh))
    })
    .arg("id", "string", "物体")
    .arg("weights", "{[name: string]: number}", "各键的权重")
    .opt("keep", "boolean", "false", "烘完留着这些键")
    .ret("{id: string, verts: number, tris: number}")
    .example(r#"{"id": "body", "weights": {"belly_big": 0.4}}"#);

    reg.command("clip.morph", "形态键的动作轨道(表情、眨眼、口型):keys 里每个键给 [[时刻, 权重], …](线性插值);写进片段 id(没有就新建;rig 给了就和骨的轨道放在同一段里)。add = 往已有的片段里加", |ctx, a| {
        let st = stage(ctx);
        let (id, obj) = (args::s(a, "id", ""), args::s(a, "obj", ""));
        let m = &st.obj(obj)?.mesh;
        let keys = a["keys"].as_object().filter(|k| !k.is_empty()).ok_or_else(|| args::bad("keys", "must be {key: [[time, weight], …]}", &a["keys"]))?;
        let mut names: Vec<String> = Vec::new();
        let mut times: Vec<f32> = Vec::new();
        for (k, v) in keys {
            if m.morph(k).is_none() {
                return Err(ApiError::not_found(format!("Object {obj} has no shape key {k}")).with("have", m.morphs.iter().map(|x| x.name.as_str()).collect::<Vec<_>>()));
            }
            names.push(k.clone());
            for p in v.as_array().into_iter().flatten() {
                times.push(p[0].as_f64().ok_or_else(|| args::bad("keys", format!("keyframes of {k} must be [time, weight]"), p))? as f32);
            }
        }
        times.sort_by(f32::total_cmp);
        times.dedup();
        let mut vals = Vec::with_capacity(times.len() * names.len());
        let per: Vec<Vec<(f32, f32)>> = names.iter().map(|k| {
            let mut l: Vec<(f32, f32)> = keys[k].as_array().into_iter().flatten().map(|p| (p[0].as_f64().unwrap_or(0.0) as f32, p[1].as_f64().unwrap_or(0.0) as f32)).collect();
            l.sort_by(|x, y| x.0.total_cmp(&y.0));
            l
        }).collect();
        for &t in &times {
            for l in &per {
                vals.push(crate::clip::lerp_keys(l, t));
            }
        }
        let rig = args::s(a, "rig", "").to_string();
        let mut clip = st.clips.get(id).filter(|_| args::b(a, "add", false)).cloned().unwrap_or(Clip { rig: rig.clone(), ..Clip::default() });
        if !rig.is_empty() {
            clip.rig = rig;
        }
        clip.morph.retain(|t| t.obj != obj);
        clip.duration = clip.duration.max(*times.last().unwrap_or(&0.0));
        clip.morph.push(MTrack { obj: obj.to_string(), names: names.clone(), times, vals, step: false });
        let dur = clip.duration;
        st.clips.insert(id.to_string(), clip);
        Ok(json!({"id": id, "obj": obj, "names": names, "duration": dur}))
    })
    .arg("id", "string", "片段名")
    .arg("obj", "string", "带形态键的物体")
    .arg("keys", "{[name: string]: [number, number][]}", "各键的 [[时刻, 权重], …]")
    .opt("rig", "string", "", "和哪副骨架的轨道放在同一段里(不给 = 只有形态键)")
    .opt("add", "boolean", "false", "往已有的片段 id 里加")
    .ret("{id: string, obj: string, names: string[], duration: number}")
    .example(r#"{"id": "blink", "obj": "face", "keys": {"blink_l": [[0, 0], [0.1, 1], [0.2, 0]], "blink_r": [[0, 0], [0.1, 1], [0.2, 0]]}}"#);
}
