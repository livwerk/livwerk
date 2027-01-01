use crate::args;
use crate::blend::{Blend, View};
use crate::cmd_io::{io_err, write_file};
use engine_api::{ApiError, Registry, Value, json};
use std::collections::BTreeMap;

pub fn open(a: &Value) -> Result<Blend, ApiError> {
    let path = args::path(a, "path")?;
    let bytes = std::fs::read(&path).map_err(|e| io_err("read file", &path, e))?;
    Blend::parse(&bytes)
}

pub fn id_name(v: &View) -> Result<String, ApiError> {
    let id = v.sub("id")?;
    let n = id.text("name")?;
    Ok(n.chars().skip(2).collect())
}

pub fn layers<'a>(cd: &View<'a>) -> Result<Vec<(String, i64, View<'a>, usize)>, ApiError> {
    let mut out = Vec::new();
    for l in cd.array("layers", "CustomDataLayer")? {
        let len = l.b.block_at(l.ptr("data")?).map_or(0, |k| k.len);
        out.push((l.text("name")?, l.int("type")?, l, len));
    }
    Ok(out)
}

fn info(a: &Value) -> Result<Value, ApiError> {
    let b = open(a)?;
    let mut codes: BTreeMap<String, usize> = BTreeMap::new();
    for k in &b.blocks {
        *codes.entry(k.code()).or_default() += 1;
    }
    let mut objects = Vec::new();
    for k in b.blocks.iter().filter(|k| &k.code == b"OB\0\0") {
        let ob = b.view(k, 0)?;
        let data = ob.ptr("data")?;
        let kind = b.block_at(data).map(|d| d.code()).unwrap_or_default();
        let mut o = json!({"name": id_name(&ob)?, "data": kind});
        if kind == "ME" {
            if let Some(me) = b.view_as(data, "Mesh")? {
                let mut m = serde_json::Map::new();
                m.insert("name".into(), json!(id_name(&me)?));
                for f in &b.dna.structs[me.st].fields {
                    if !f.ptr && f.count == 1 && b.dna.tlen[f.ty] == 4 && (f.name.starts_with("tot") || f.name.ends_with("_num")) {
                        m.insert(f.name.clone(), json!(me.int(&f.name)?));
                    }
                }
                for cd in ["vdata", "edata", "pdata", "ldata", "fdata", "vert_data", "edge_data", "face_data", "corner_data", "fdata_legacy"] {
                    if me.has(cd) {
                        let ls: Vec<Value> = layers(&me.sub(cd)?)?.into_iter().map(|(n, t, l, len)| json!({"name": n, "type": t, "bytes": len, "active": l.int("active").ok()})).collect();
                        m.insert(cd.into(), json!(ls));
                    }
                }
                m.insert("attributes".into(), match crate::blend_attr::all(&me) {
                    Ok(v) => json!(v.iter().map(|x| json!({"name": x.name, "type": x.kind, "domain": x.domain})).collect::<Vec<_>>()),
                    Err(e) => json!({"error": e.msg}),
                });
                o["mesh"] = Value::Object(m);
            }
        }
        let mods: Vec<Value> = ob
            .list_at("modifiers", "ModifierData", 1000)?
            .iter()
            .map(|(st, m)| {
                let mut x = json!({"struct": st, "name": m.text("name").unwrap_or_default(), "type": m.int("type").unwrap_or(-1), "mode": m.int("mode").unwrap_or(-1)});
                if *st == "NodesModifierData" {
                    if let Ok(Some((group, ps))) = crate::blend_idprop::nodes_modifier(m) {
                        x["group"] = json!(group);
                        x["props"] = Value::Object(ps.into_iter().collect());
                    }
                }
                if *st == "MirrorModifierData" {
                    if let Ok(Some(mm)) = b.view_as(b.addr_at(m.at), "MirrorModifierData") {
                        x["flag"] = json!(mm.int("flag").ok());
                        x["axis"] = json!(mm.int("axis").ok());
                        x["tolerance"] = json!(mm.f32("tolerance").ok());
                        x["mirror_ob"] = json!(mm.ptr("mirror_ob").ok().filter(|p| *p != 0).is_some());
                    }
                }
                x
            })
            .collect();
        o["parent"] = json!(ob.deref("parent", "Object")?.map(|p| id_name(&p).unwrap_or_default()));
        o["partype"] = json!(ob.int("partype").ok());
        o["rotmode"] = json!(ob.int("rotmode").ok());
        let cons: Vec<Value> = ob.list("constraints", "bConstraint", 1000).unwrap_or_default().iter().map(|c| {
            let data = c.ptr("data").unwrap_or(0);
            let st = b.block_at(data).map_or("", |k| b.dna.type_name(k.sdna));
            let tar = b.view_as(data, st).ok().flatten().filter(|d| d.has("tar")).and_then(|d| d.deref("tar", "Object").ok().flatten()).and_then(|t| id_name(&t).ok());
            json!({"name": c.text("name").unwrap_or_default(), "type": c.int("type").unwrap_or(-1), "struct": st, "flag": c.int("flag").unwrap_or(0), "influence": c.f32("enforce").ok(), "target": tar})
        }).collect();
        o["constraints"] = json!(cons);
        o["has_obmat"] = json!(ob.has("obmat"));
        o["adt"] = json!(ob.has("adt") && ob.ptr("adt").unwrap_or(0) != 0);
        o["modifiers"] = json!(mods);
        objects.push(o);
    }
    let structs: Vec<Value> = args::strs(a, "structs").iter().map(|n| match b.dna.find(n) {
        Some(st) => json!({"name": n, "size": b.dna.structs[st].size, "fields": b.dna.structs[st].fields.iter().map(|f| format!("{}{} {}{}", if f.ptr { "*" } else { "" }, b.dna.types[f.ty], f.name, if f.count > 1 { format!("[{}]", f.count) } else { String::new() })).collect::<Vec<_>>()}),
        None => json!({"name": n, "missing": true}),
    }).collect();
    Ok(json!({"version": b.version, "format": b.format, "dup_addr": b.dup_addr, "dup_differ": b.dup_differ, "compressed": b.compressed, "ptr8": b.ptr8, "little_endian": b.le, "bytes": b.data.len(), "blocks": codes, "objects": objects, "structs": structs}))
}

fn export(a: &Value) -> Result<Value, ApiError> {
    let path = args::path(a, "path")?;
    let b = open(a)?;
    let out = args::path(a, "out")?;
    let objs = crate::blend_out::mesh_objects(&b, &args::strs(a, "only"))?;
    let mut recs = Vec::new();
    for o in &objs {
        let mut text = String::from("# exported by livwerk file.blend_export\n");
        crate::blend_out::obj_text(&o.mesh, &mut text, 0, 0);
        let file = format!("{}.obj", crate::blend_out::safe(&o.name));
        write_file(&out.join(&file), text.as_bytes())?;
        let mut r = o.rec.clone();
        r["obj"] = json!(file);
        recs.push(r);
    }
    let man = json!({"file": path.display().to_string(), "blend_version": format!("{}.{}", b.version / 100, b.version % 100), "objects": recs,
        "texts": crate::blend_out::texts(&b)?.into_iter().map(|t| t.0).collect::<Vec<_>>(), "collections": crate::blend_out::id_names(&b, b"GR")?});
    write_file(&out.join("manifest.json"), serde_json::to_string_pretty(&man).unwrap_or_default().as_bytes())?;
    Ok(json!({"objects": objs.len(), "out": out.display().to_string(), "verts": objs.iter().map(|o| o.mesh.pos.len()).sum::<usize>(), "faces": objs.iter().map(|o| o.mesh.faces.len()).sum::<usize>()}))
}

fn export_texts(a: &Value) -> Result<Value, ApiError> {
    let b = open(a)?;
    let out = args::path(a, "out")?;
    let mut idx = serde_json::Map::new();
    for (name, text) in crate::blend_out::texts(&b)? {
        let file = format!("{}.txt", crate::blend_out::safe(&name));
        write_file(&out.join(&file), text.as_bytes())?;
        idx.insert(name, json!(file));
    }
    let n = idx.len();
    write_file(&out.join("texts.json"), serde_json::to_string(&Value::Object(idx)).unwrap_or_default().as_bytes())?;
    Ok(json!({"texts": n, "out": out.display().to_string()}))
}

pub fn register(reg: &mut Registry) {
    reg.command("file.blend_export", "把 .blend 里的网格物体逐个导出成 OBJ(控制网格:多边形原样、每个角一条 UV;修改器里只应用镜像,细分不应用)+ manifest.json(顶点 / 面数、面的边数分布、修改器、UV 层、顶点组、形态键、尺寸、资产元数据,另有文本块和集合的名字)。坐标按世界矩阵,Z 上 → Y 上、Z 前。不执行文件里的任何东西(代替在 Blender 里跑 hb_blend_export.py)", |_, a| export(a))
        .arg("path", "string", ".blend 文件")
        .arg("out", "string", "输出目录")
        .opt("only", "string[]", "无", "只要名字里含这些词的物体(不分大小写)")
        .ret("{objects: number, out: string, verts: number, faces: number}")
        .example(r#"{"path": "in/base.blend", "out": "out/base"}"#);
    reg.command("file.blend_texts", "把 .blend 里的文本块(License、README 这些)原样导出成 .txt + texts.json(名字 → 文件),核对下载物的许可原文用。不执行文件里的任何东西", |_, a| export_texts(a))
        .arg("path", "string", ".blend 文件")
        .arg("out", "string", "输出目录")
        .ret("{texts: number, out: string}")
        .example(r#"{"path": "in/base.blend", "out": "out/texts"}"#);

    reg.command("file.blend_assets", "列出 .blend 里的图(路径、是不是内嵌、内嵌多少字节、文件头认出来的格式)、材质(被几个网格物体用着、透明方式、节点的类型名和连着的图、连线)、节点组、灯和相机(位置和朝向已换成引擎的坐标;灯带 hidden = 渲染里为什么看不见)、体积雾(哪个物体、包围盒、密度和颜色)。只读结构,不执行文件里的任何东西", |_, a| crate::blend_assets::assets(&open(a)?))
        .arg("path", "string", ".blend 文件")
        .ret("{version, images, materials, node_groups, lights, cameras, volumes, worlds}")
        .example(r#"{"path": "in/city.blend"}"#);

    reg.command("file.blend_rigs", "看一个 .blend 里的骨架、蒙皮、动作:骨数、受约束 / IK / 驱动器管的骨(光靠关键帧放不对)、每个网格绑哪副骨架、每个动作的曲线和帧范围。只读,不执行文件里的东西", |_, a| crate::blend_rigrep::report(&open(a)?))
        .arg("path", "string", ".blend 文件")
        .ret("{version, fps, frames, armatures, skins, actions}")
        .example(r#"{"path": "in/hero.blend"}"#);

    reg.command("file.blend_curves", "一个动作的各条曲线在给定的帧上的值(台阶 / 直线 / 贝塞尔照 Blender 的算法,两头外推照曲线自己的设置;曲线上的修改器不算、缓动型的键按直线)。核对用:和 Blender 的 fcurve.evaluate 比。只读结构,不执行文件里的任何东西", |_, a| crate::blend_rigrep::curves(&open(a)?, a))
        .arg("path", "string", ".blend 文件")
        .arg("action", "string", "动作的名字(file.blend_rigs 列得出)")
        .arg("frames", "number[]", "要哪几帧的值(可以是小数)")
        .ret("{action: string, layered: boolean, curves: {path: string, index: number, slot: number, keys: number, samples: number, extend: number, modifiers: number, values: number[]}[]}")
        .example(r#"{"path": "in/hero.blend", "action": "walk", "frames": [1, 1.5, 2]}"#);

    reg.command("file.blend_poses", "一副骨架在给定的帧上各骨的姿势矩阵(骨架坐标,Blender 的口径,按列 16 个数):照动作的关键帧只做正向运动学(约束、IK、驱动器不求值)。核对用:和 Blender 的 pose_bone.matrix 比。只读结构,不执行文件里的任何东西", |_, a| crate::blend_rigrep::poses(&open(a)?, a))
        .arg("path", "string", ".blend 文件")
        .arg("armature", "string", "骨架物体的名字")
        .opt("action", "string", "物体上挂着的那个", "动作的名字")
        .arg("frames", "number[]", "要哪几帧")
        .ret("{armature: string, action: string | null, bones: string[], frames: {frame: number, pose: number[][]}[]}")
        .example(r#"{"path": "in/hero.blend", "armature": "rig", "frames": [1, 12]}"#);

    reg.command("file.blend_solve", "对一副骨架求值(正向运动学 + 约束 + IK,照 Blender 的次序),交回各骨的姿势矩阵(Blender 的口径,按列 16 个数)和没求值的约束、没解的 IK。truth = Blender 倒出来的答案(.npz),逐根骨比差多少。只读,不执行文件里的东西", |_, a| crate::blend_check::solve(&open(a)?, a))
        .arg("path", "string", ".blend 文件")
        .arg("armature", "string", "骨架物体的名字")
        .arg("frames", "number[]", "要哪几帧")
        .opt("action", "string", "物体上挂着的那个", "动作的名字")
        .opt("truth", "string", "无", "Blender 的答案(.npz)")
        .opt("truth_frames", "number[]", "同 frames", "答案里第一维各是第几帧")
        .opt("poses", "boolean", "false", "交回各帧的姿势矩阵")
        .opt("objects", "string[]", "无", "顺带交回这些物体各帧的世界矩阵")
        .opt("trace", "string[]", "无", "这几根骨逐帧和答案的差(trace 里)")
        .opt("free", "boolean", "false", "不把答案塞进去:从头自己算到底再和答案比(整体结果,误差沿依赖累积)")
        .opt("pin_others", "boolean", "false", "和 free 一起用:别的骨架仍钉成答案,只有要看的这一副自己算到底")
        .ret("{armature: string, bones: string[], frames: number, compared_frames: number, deform_bones: number, off_1e3: number, off_1e4: number, off_1e3_deform: number, err: number[], tainted: number, groups: object[], worst: object[], unsupported: object, missing_targets: number, cycles: number, ik_unsolved: number, ik_trees: object[], odd_objects: string[], out: object[]}")
        .example(r#"{"path": "in/hero.blend", "armature": "rig", "frames": [1, 12]}"#);

    reg.command("file.blend_info", "看一个 .blend 里有什么:版本、压缩没有、各种数据块各几个、物体(网格的各个数据层:名字、类型号、字节数)、修改器;structs 给了再列这些结构的字段(各版本的布局不同,排查用)。只读结构,不执行文件里的任何东西", |_, a| info(a))
        .arg("path", "string", ".blend 文件")
        .opt("structs", "string[]", "无", "要列字段的结构名,如 Mesh、Object、MirrorModifierData")
        .ret("{version, format, dup_addr, dup_differ, compressed, blocks, objects, structs}")
        .example(r#"{"path": "in/a.blend", "structs": ["Mesh"]}"#);
}
