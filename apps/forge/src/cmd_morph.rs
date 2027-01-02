use crate::args;
use crate::cmd_mesh::brief;
use crate::morph::{self, Brush};
use crate::stage::stage;
use engine_api::{ApiError, Registry, Value, json};
use engine_core_mesh::chan::Morph;
use engine_core_mesh::v::*;
use engine_core_mesh::Mesh;

fn strokes(v: &Value) -> Result<Vec<Brush>, ApiError> {
    let list = v.as_array().filter(|l| !l.is_empty()).ok_or_else(|| args::bad("brush", "must be a list with at least one stroke", v))?;
    let mut out = Vec::new();
    for s in list {
        let at = args::v3(s, "at", [0.0; 3])?;
        let radius = args::pos(s, "radius", 0.05)?;
        out.push(match args::s(s, "kind", "grab") {
            "grab" => Brush::Grab { at, radius, offset: args::v3(s, "offset", [0.0; 3])? },
            "inflate" => Brush::Inflate { at, radius, amount: args::f(s, "amount", 0.005) },
            "scale" => Brush::Scale { at, radius, by: args::v3(s, "by", [1.0; 3])? },
            k => return Err(args::bad("brush", format!("has unknown kind {k} (grab / inflate / scale)"), s)),
        });
    }
    Ok(out)
}

fn put(m: &mut Mesh, mo: Morph) {
    match m.morph(&mo.name) {
        Some(i) => m.morphs[i] = mo,
        None => m.morphs.push(mo),
    }
}

fn info(m: &Mesh) -> Vec<Value> {
    m.morphs.iter().map(|k| {
        let far = k.dpos.iter().map(|d| len(*d)).fold(0f32, f32::max);
        json!({"name": k.name, "weight": k.weight, "moved": k.moved(1e-6), "max_mm": far * 1000.0, "normals": !k.dnrm.is_empty()})
    }).collect()
}

fn axis(a: &Value) -> Result<usize, ApiError> {
    match args::s(a, "axis", "x") {
        "x" => Ok(0),
        "y" => Ok(1),
        "z" => Ok(2),
        _ => Err(args::bad("axis", "must be x, y or z", &a["axis"])),
    }
}

fn need<'a>(m: &'a Mesh, id: &str, name: &str) -> Result<usize, ApiError> {
    m.morph(name).ok_or_else(|| ApiError::not_found(format!("Object {id} has no shape key {name}")).with("have", m.morphs.iter().map(|k| k.name.as_str()).collect::<Vec<_>>()))
}

pub fn register(reg: &mut Registry) {
    reg.command("shapekey.make", "做一个形态键:target = 另一个顶点数和次序都相同的物体(位移 = 它的位置 − 这个的位置;mesh.copy 之后用 displace / lattice / shrinkwrap / twist 这类不改拓扑的命令改出来);或者 brush = 几笔笔刷(grab 挪、inflate 沿法线鼓、scale 绕中心放大,半径内平滑衰减)。同名的键盖掉", |ctx, a| {
        let st = stage(ctx);
        let (id, name) = (args::s(a, "id", ""), args::s(a, "name", ""));
        if name.is_empty() {
            return Err(args::bad("name", "Give the shape key a name", &a["name"]));
        }
        let dpos = if let Some(t) = a["target"].as_str() {
            let (tm, txf) = { let o = st.obj(t)?; (o.mesh.clone(), o.xf) };
            let ob = st.obj(id)?;
            if tm.nv() != ob.mesh.nv() || tm.idx != ob.mesh.idx {
                return Err(ApiError::bad_args(format!("{t} and {id} have different topology (vertices {} and {}, triangles {} and {})", tm.nv(), ob.mesh.nv(), tm.nt(), ob.mesh.nt())).hint("Copy target from id with mesh.copy and change it only with commands that keep the topology"));
            }
            let inv = ob.xf.inverse().unwrap_or(Xf::ID);
            tm.pos.iter().zip(&ob.mesh.pos).map(|(q, p)| sub(inv.point(txf.point(*q)), *p)).collect()
        } else if a["brush"].is_array() {
            morph::brush(&st.obj(id)?.mesh, &strokes(&a["brush"])?)
        } else {
            return Err(ApiError::bad_args("shapekey.make needs target (an object of the same topology) or brush"));
        };
        let ob = st.obj_mut(id)?;
        let mut mo = Morph { name: name.to_string(), dpos, dnrm: Vec::new(), weight: args::f(a, "weight", 0.0) };
        if args::b(a, "normals", true) {
            ob.mesh.morphs.push(mo.clone());
            let k = ob.mesh.morphs.len() - 1;
            mo.dnrm = morph::normal_delta(&ob.mesh, k);
            ob.mesh.morphs.pop();
        }
        put(&mut ob.mesh, mo);
        let mut out = brief(id, &ob.mesh);
        out["morphs"] = json!(info(&ob.mesh));
        Ok(out)
    })
    .arg("id", "string", "物体")
    .arg("name", "string", "形态键名")
    .opt("target", "string", "", "同拓扑的目标物体")
    .opt("brush", "{kind: \"grab\" | \"inflate\" | \"scale\", at: [number, number, number], radius: number, offset?: [number, number, number], amount?: number, by?: number | [number, number, number]}[]", "", "笔刷(物体自己的坐标,米)")
    .opt("weight", "number", "0", "缺省权重")
    .opt("normals", "boolean", "true", "顺手算法线增量")
    .ret("{id: string, verts: number, tris: number, morphs: {name: string, weight: number, moved: number, max_mm: number, normals: boolean}[]}")
    .example(r#"{"id": "face", "name": "smile", "brush": [{"kind": "grab", "at": [0.03, 1.55, 0.09], "radius": 0.025, "offset": [0.006, 0.006, -0.002]}]}"#);

    reg.command("shapekey.copy", "把物体 from 的形态键抄给物体 id(衣服、头发跟着身体变形;重拓扑之后把键搬回来):每个顶点取 from 表面上最近的一点,按那一点在三角形里的位置混位移。两个物体要摆在同一个位置上", |ctx, a| {
        let st = stage(ctx);
        let (from, id) = (args::s(a, "from", ""), args::s(a, "id", ""));
        let names = args::strs(a, "names");
        let mut src = st.obj(from)?.mesh.clone();
        if src.morphs.is_empty() {
            return Err(ApiError::bad_args(format!("Object {from} has no shape keys")));
        }
        let sxf = st.obj(from)?.xf;
        src.transform(sxf);
        let ob = st.obj_mut(id)?;
        let mut to = ob.mesh.clone();
        to.transform(ob.xf);
        let what = crate::carry::What { skin: false, uv2: false, attrs: false, morphs: if names.is_empty() { None } else { Some(&names) }, bones: &[] };
        let r = crate::carry::carry(&src, &mut to, &what);
        let inv = ob.xf.inverse().unwrap_or(Xf::ID);
        let falloff = args::f(a, "falloff", 0.0);
        let near = if falloff > 0.0 { crate::carry::nearest_all(&src, &to.pos) } else { Vec::new() };
        for mut m in to.morphs.into_iter().filter(|m| names.is_empty() || names.contains(&m.name)) {
            for (v, d) in m.dpos.iter_mut().enumerate() {
                let k = near.get(v).and_then(|n| n.as_ref()).map(|n| (1.0 - n.2 / falloff).clamp(0.0, 1.0)).unwrap_or(1.0);
                *d = mul(inv.dir(*d), k);
            }
            m.dnrm = if m.dnrm.is_empty() { Vec::new() } else { m.dnrm.iter().map(|d| inv.dir(*d)).collect() };
            put(&mut ob.mesh, m);
        }
        let mut out = brief(id, &ob.mesh);
        out["copied"] = json!(r.morphs);
        out["farthest_mm"] = json!(r.farthest * 1000.0);
        out["morphs"] = json!(info(&ob.mesh));
        Ok(out)
    })
    .arg("from", "string", "带形态键的物体(身体)")
    .arg("id", "string", "要抄的物体(衣服)")
    .opt("names", "string[]", "全部", "只抄这几个键")
    .opt("falloff", "number", "0", "离身体超过这么远(米)的顶点不跟(线性减到 0;0 = 都跟)")
    .ret("{id: string, copied: number, farthest_mm: number, morphs: object[]}")
    .example(r#"{"from": "body", "id": "dress", "names": ["belly_big"]}"#);

    reg.command("shapekey.mirror", "左右镜像:形态键 name 沿 axis 翻到另一边,存成 as(找镜像位置上 tol 以内最近的顶点)", |ctx, a| {
        let st = stage(ctx);
        let (id, name, to) = (args::s(a, "id", ""), args::s(a, "name", ""), args::s(a, "as", ""));
        let ax = axis(a)?;
        let ob = st.obj_mut(id)?;
        let k = need(&ob.mesh, id, name)?;
        let (map, miss) = morph::mirror_map(&ob.mesh.pos, ax, args::pos(a, "tol", 0.001)?);
        let src = ob.mesh.morphs[k].clone();
        let flip = |d: V3| { let mut d = d; d[ax] = -d[ax]; d };
        let dpos = (0..ob.mesh.nv()).map(|v| flip(src.dpos[map[v] as usize])).collect();
        let dnrm = if src.dnrm.is_empty() { Vec::new() } else { (0..ob.mesh.nv()).map(|v| flip(src.dnrm[map[v] as usize])).collect() };
        put(&mut ob.mesh, Morph { name: if to.is_empty() { format!("{name}.mirror") } else { to.to_string() }, dpos, dnrm, weight: src.weight });
        let mut out = brief(id, &ob.mesh);
        out["unmatched"] = json!(miss);
        out["morphs"] = json!(info(&ob.mesh));
        Ok(out)
    })
    .arg("id", "string", "物体")
    .arg("name", "string", "形态键")
    .opt("as", "string", "name.mirror", "新键的名字")
    .opt("axis", "string", "\"x\"", "沿哪根轴镜像")
    .opt("tol", "number", "0.001", "镜像位置上找对称顶点的容差(米)")
    .ret("{id: string, unmatched: number, morphs: object[]}")
    .example(r#"{"id": "face", "name": "blink_l", "as": "blink_r"}"#);

    reg.command("shapekey.split", "把形态键 name 拆成左右两半(axis 正的一边 → left,负的一边 → right),中线两侧 blend 米里平滑过渡;两半加起来等于原来的", |ctx, a| {
        let st = stage(ctx);
        let (id, name) = (args::s(a, "id", ""), args::s(a, "name", ""));
        let ax = axis(a)?;
        let blend = args::f(a, "blend", 0.01).max(1e-5);
        let ob = st.obj_mut(id)?;
        let k = need(&ob.mesh, id, name)?;
        let src = ob.mesh.morphs[k].clone();
        let w: Vec<f32> = ob.mesh.pos.iter().map(|p| {
            let x = (p[ax] / blend * 0.5 + 0.5).clamp(0.0, 1.0);
            x * x * (3.0 - 2.0 * x)
        }).collect();
        let part = |s: f32, nm: String| Morph {
            name: nm,
            dpos: src.dpos.iter().zip(&w).map(|(d, k)| mul(*d, if s > 0.0 { *k } else { 1.0 - *k })).collect(),
            dnrm: src.dnrm.iter().zip(&w).map(|(d, k)| mul(*d, if s > 0.0 { *k } else { 1.0 - *k })).collect(),
            weight: src.weight,
        };
        let (l, r) = (args::s(a, "left", "").to_string(), args::s(a, "right", "").to_string());
        put(&mut ob.mesh, part(1.0, if l.is_empty() { format!("{name}.l") } else { l }));
        put(&mut ob.mesh, part(-1.0, if r.is_empty() { format!("{name}.r") } else { r }));
        if args::b(a, "remove", false) {
            ob.mesh.morphs.retain(|m| m.name != name);
        }
        let mut out = brief(id, &ob.mesh);
        out["morphs"] = json!(info(&ob.mesh));
        Ok(out)
    })
    .arg("id", "string", "物体")
    .arg("name", "string", "形态键")
    .opt("left", "string", "name.l", "正的一边的名字")
    .opt("right", "string", "name.r", "负的一边的名字")
    .opt("axis", "string", "\"x\"", "按哪根轴分左右")
    .opt("blend", "number", "0.01", "中线两侧过渡的宽度(米)")
    .opt("remove", "boolean", "false", "拆完删掉原来的")
    .ret("{id: string, morphs: object[]}")
    .example(r#"{"id": "face", "name": "blink", "left": "blink_l", "right": "blink_r"}"#);

    crate::cmd_morph2::register(reg);
}
