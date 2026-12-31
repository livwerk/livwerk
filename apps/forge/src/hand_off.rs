use crate::ask::r;
use crate::script::Core;
use crate::space::World;
use crate::stage::Stage;
use engine_api::{ApiError, Value, json};
use engine_core_mesh::v::*;
use std::collections::BTreeMap;
use std::path::Path;

const MOST: usize = 2500;

pub struct Target {
    pub name: &'static str,
    pub budget: Option<&'static str>,
    pub apart: bool,
}

pub const TARGETS: [Target; 5] = [
    Target { name: "web", budget: Some("web"), apart: false },
    Target { name: "mobile", budget: Some("mobile-web"), apart: false },
    Target { name: "print", budget: None, apart: false },
    Target { name: "blender", budget: None, apart: true },
    Target { name: "unity", budget: None, apart: true },
];

pub fn named(s: &str) -> Result<&'static Target, ApiError> {
    TARGETS.iter().find(|t| t.name == s).ok_or_else(|| ApiError::bad_args(format!("export 没有 {s} 这个目标:有 {}", TARGETS.map(|t| t.name).join("、"))))
}

pub fn viewer(core: &Core) -> Value {
    let st = core.ctx.get::<Stage>();
    let w = World::of(st);
    let mut boxes: Vec<(f32, Value)> = w.nodes.iter().enumerate().filter(|(i, _)| !w.name(*i).is_empty()).map(|(i, n)| {
        let (a, b) = (n.put.lo, n.put.hi);
        let f = |x: f32| r(x);
        (n.put.size(), json!([w.name(i), w.ids[n.id as usize], f(-b[0]), f(a[1]), f(a[2]), f(-a[0]), f(b[1]), f(b[2])]))
    }).collect();
    boxes.sort_by(|a, b| b.0.total_cmp(&a.0));
    boxes.truncate(MOST);
    let mut info = serde_json::Map::new();
    for p in core.manifest["parts"].as_array().into_iter().flatten().take(MOST) {
        let Some(path) = p["path"].as_str() else { continue };
        let mut j = json!({});
        for k in ["site", "part", "key", "tags"] {
            if !p[k].is_null() {
                j[k] = p[k].clone();
            }
        }
        if let Some(m) = p["mat"][0].as_str() {
            j["mat"] = json!(m);
        }
        info.insert(path.into(), j);
    }
    let mut out = json!({"pick": boxes.into_iter().map(|x| x.1).collect::<Vec<_>>(), "info": info});
    if !core.params.is_empty() {
        out["params"] = json!(core.params);
    }
    if !core.manifest["interact"].is_null() {
        out["interact"] = core.manifest["interact"].clone();
    }
    out
}

fn frames(core: &Core) -> BTreeMap<String, Xf> {
    core.manifest["frames"].as_object().into_iter().flatten().map(|(k, f)| (k.clone(), crate::feel::xf(f))).collect()
}

pub fn tree(core: &mut Core, colliders: bool) -> Value {
    let at = frames(core);
    let st = core.ctx.get_mut::<Stage>();
    let ids: Vec<String> = st.objs.keys().cloned().collect();
    for id in &ids {
        if colliders && !st.phys.contains_key(id) && st.objs.get(id).is_some_and(|o| o.inst.is_empty()) {
            let (lo, hi) = st.objs[id].bounds();
            let e = sub(hi, lo);
            let full = st.objs[id].mesh.nt();
            st.phys.insert(id.clone(), json!({"shape": if full < 24 { "box" } else { "hull" }, "kind": "static", "friction": 0.6, "bounce": 0.0, "size": e}));
        }
        let Some(f) = at.get(id) else { continue };
        let Some(back) = f.inverse() else { continue };
        if let Some(o) = st.objs.get_mut(id).filter(|o| o.inst.is_empty() && o.xf == Xf::ID && o.rig.is_none()) {
            o.mesh.transform(back);
            o.xf = *f;
        }
    }
    json!(ids.len())
}

pub fn nested(b: Vec<u8>) -> Vec<u8> {
    let n = u32::from_le_bytes([b[12], b[13], b[14], b[15]]) as usize;
    let Ok(mut j) = serde_json::from_slice::<Value>(&b[20..20 + n]) else { return b };
    let roots: Vec<usize> = j["scenes"][0]["nodes"].as_array().into_iter().flatten().filter_map(|x| x.as_u64().map(|x| x as usize)).collect();
    let mut nodes = j["nodes"].as_array().cloned().unwrap_or_default();
    let mut dirs: BTreeMap<String, usize> = BTreeMap::new();
    let mut top = Vec::new();
    let mut kids: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for root in roots {
        let name = nodes[root]["name"].as_str().unwrap_or_default().to_string();
        let seg: Vec<&str> = name.split('.').collect();
        let mut on: Option<usize> = None;
        for k in 1..seg.len() {
            let path = seg[..k].join(".");
            let i = *dirs.entry(path).or_insert_with(|| {
                nodes.push(json!({"name": seg[k - 1]}));
                let i = nodes.len() - 1;
                match on { Some(p) => kids.entry(p).or_default().push(i), None => top.push(i) }
                i
            });
            on = Some(i);
        }
        nodes[root]["name"] = json!(seg[seg.len() - 1]);
        match on { Some(p) => kids.entry(p).or_default().push(root), None => top.push(root) }
    }
    for (p, l) in kids {
        nodes[p]["children"] = json!(l);
    }
    (j["nodes"], j["scenes"][0]["nodes"]) = (json!(nodes), json!(top));
    let mut text = j.to_string().into_bytes();
    text.resize(text.len().next_multiple_of(4), b' ');
    let rest = &b[20 + n..];
    let mut out = b[..8].to_vec();
    out.extend(((20 + text.len() + rest.len()) as u32).to_le_bytes());
    out.extend((text.len() as u32).to_le_bytes());
    out.extend(&b[16..20]);
    out.extend(text);
    out.extend(rest);
    out
}

pub fn write(core: &mut Core, t: &Target, dir: &Path, stem: &str) -> Result<Vec<String>, ApiError> {
    std::fs::create_dir_all(dir).map_err(|e| ApiError::new("io", format!("建目录 {} 失败:{e}", dir.display())))?;
    let at = |ext: &str| dir.join(format!("{stem}.{ext}"));
    let show = |p: &Path| p.display().to_string().replace('\\', "/");
    let mut told = Vec::new();
    let mut call = |core: &mut Core, name: &str, a: Value| core.reg.call(&mut core.ctx, name, &a);
    match t.name {
        "print" => {
            let ids: Vec<String> = core.ctx.get::<Stage>().objs.keys().cloned().collect();
            let w = World::of(core.ctx.get::<Stage>());
            let named: BTreeMap<&str, &str> = w.nodes.iter().enumerate().map(|(i, n)| (w.ids[n.id as usize].as_str(), w.name(i))).filter(|x| !x.1.is_empty()).collect();
            let walls: Vec<(String, f64)> = ids.iter().filter_map(|id| {
                let c = call(core, "print.check", json!({"ids": id, "samples": 2000})).ok()?;
                Some((named.get(id.as_str()).unwrap_or(&id.as_str()).to_string(), c["objects"][0]["wall_mm"]["median"].as_f64()?))
            }).collect();
            let done = call(core, "mesh.fuse", json!({"ids": ids, "id": "print"}))?;
            let extra: Vec<String> = core.ctx.get::<Stage>().objs.keys().filter(|k| *k != "print").cloned().collect();
            if !extra.is_empty() {
                call(core, "mesh.delete", json!({"ids": extra}))?;
            }
            told.push(format!("合成一个实体:{} 面", done["tris"]));
            let wall = call(core, "print.check", json!({"ids": "print"}))?;
            let (shut, lumps) = core.ctx.get::<Stage>().objs.get("print").map_or((false, 0), |o| {
                let seen = [1e-5, 0.0].map(|e| engine_core_mesh::check::check(&o.mesh, e));
                (seen.iter().any(|r| r.closed() && r.nonmanifold_edges == 0), seen[0].components)
            });
            let cell = done["cell"].as_f64().unwrap_or(0.0) * 1000.0;
            let mut frail: Vec<&(String, f64)> = walls.iter().filter(|x| x.1 < cell.max(0.8)).collect();
            frail.sort_by(|a, b| a.1.total_cmp(&b.1));
            if !frail.is_empty() {
                told.push(format!("太薄的零件 {} 件,薄于 {:.2} 毫米的合并时会丢:{}", frail.len(), cell, frail.iter().take(6).map(|x| format!("{} {:.2} 毫米", x.0, x.1)).collect::<Vec<_>>().join("、")));
            }
            told.push(if shut { "封闭:是".into() } else { "封闭:不是,切片软件可能填错".into() });
            told.push(if lumps > 1 { format!("连接:断成 {lumps} 块(没碰到一起的零件,或者里面有空腔),让它们互相咬进去再导") } else { "连接:整个是一块".into() });
            let w = &wall["objects"][0];
            let mm = |v: &Value| v.as_f64().unwrap_or(0.0);
            let spot = &w["thinnest"][0]["at"];
            told.push(if mm(&w["thin_share"]) > 0.0 {
                format!("壁厚:最薄 {:.2} 毫米,有 {:.1}% 的表面薄于 0.8 毫米;最薄处在 [{:.3}, {:.3}, {:.3}],加厚那里或整体放大", mm(&w["wall_mm"]["min"]), mm(&w["thin_share"]) * 100.0, -mm(&spot[0]), mm(&spot[1]), mm(&spot[2]))
            } else {
                format!("壁厚:最薄 {:.2} 毫米,够打", mm(&w["wall_mm"]["min"]))
            });
            for ext in ["stl", "3mf"] {
                let s = call(core, "file.save", json!({"path": at(ext).display().to_string(), "ids": "print", "check": !shut}))?;
                let size: Vec<String> = s["size"].as_array().into_iter().flatten().filter_map(Value::as_f64).map(|x| format!("{x:.1}")).collect();
                told.push(format!("{}  {:.1} MB,{} 毫米", show(&at(ext)), s["bytes"].as_f64().unwrap_or(0.0) / 1e6, size.join("×")));
            }
        }
        "web" | "mobile" => {
            let p = at(&format!("{}.glb", t.name));
            let s = call(core, "file.save", json!({"path": p.display().to_string(), "budget": t.budget, "textures": "ktx2", "pack": true, "bake": true}))?;
            let b = &s["budget"];
            told.push(format!("{}  {:.1} MB,{} 面", show(&p), s["bytes"].as_f64().unwrap_or(0.0) / 1e6, s["tris"]));
            if b.is_object() {
                told.push(format!("预算 {}:{}", if b["ok"] == true { "压进去了" } else { "没压进去" }, crate::script::inline(&b["now"], 200)));
                b["did"].as_array().into_iter().flatten().filter_map(Value::as_str).take(6).for_each(|d| told.push(format!("- {d}")));
                b["stuck"].as_array().into_iter().flatten().filter_map(Value::as_str).take(3).for_each(|d| told.push(format!("卡在 {d}")));
            }
        }
        _ => {
            let n = tree(core, t.name == "unity");
            let p = at(&format!("{}.glb", t.name));
            let s = call(core, "file.save", json!({"path": p.display().to_string(), "instancing": false, "compact": false, "pack": false, "budget": false, "textures": "png", "bake": true}))?;
            let b = std::fs::read(&p).map_err(|e| ApiError::new("io", e.to_string()))?;
            std::fs::write(&p, nested(b)).map_err(|e| ApiError::new("io", e.to_string()))?;
            told.push(format!("{}  {:.1} MB,{n} 个物体,层级和名字照脚本,原点是每件自己的原点{}", show(&p), s["bytes"].as_f64().unwrap_or(0.0) / 1e6, if t.name == "unity" { ";1 单位 = 1 米,朝向按 glTF(Unity 的 glTF 导入器自己换左手系),每件带碰撞体(KHR_physics_rigid_bodies)" } else { "" }));
        }
    }
    Ok(told)
}
