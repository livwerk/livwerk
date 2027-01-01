use crate::args;
use crate::stage::{Obj, Stage, stage};
use engine_api::{ApiError, Registry, Value, json};
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, Xf};

pub fn info(id: &str, o: &Obj) -> Value {
    let (lo, hi) = o.bounds();
    let mut out = json!({"id": id, "verts": o.mesh.nv(), "tris": o.mesh.nt() * o.copies(), "size": sub(hi, lo)});
    if !o.inst.is_empty() {
        out["instances"] = json!(o.inst.len());
    }
    out
}

pub fn put(st: &mut Stage, from: &str, id: &str, xfs: Vec<Xf>, instance: bool) -> Result<Value, ApiError> {
    let src = st.obj(from)?;
    if !instance {
        let whole = if src.inst.is_empty() { src.mesh.clone() } else { src.whole() };
        let ob = st.objs.entry(id.to_string()).or_insert_with(|| Obj::new(Mesh::new()));
        ob.realize();
        xfs.into_iter().for_each(|x| ob.mesh.append(&whole, x));
        return Ok(info(id, ob));
    }
    let (mesh, own) = (src.mesh.clone(), if src.inst.is_empty() { vec![Xf::ID] } else { src.inst.clone() });
    let all: Vec<Xf> = xfs.iter().flat_map(|x| own.iter().map(|o| x.mul(*o))).collect();
    let ob = st.objs.entry(id.to_string()).or_insert_with(|| Obj { proto: Some(from.to_string()), ..Obj::new(mesh.clone()) });
    if ob.proto.as_deref() != Some(from) || (ob.mesh.nv(), ob.mesh.nt()) != (mesh.nv(), mesh.nt()) {
        return Err(ApiError::bad_args(format!("{id} already holds something else. An instance object holds copies of one prototype")).with("id", id).with("from", from).hint("Use a new id per prototype, or instance: false to copy the mesh"));
    }
    ob.inst.extend(all);
    Ok(info(id, ob))
}

pub fn wanted(a: &Value) -> bool {
    args::b(a, "instance", false)
}

pub const INSTANCE: &str = "true = 做成实例:只存一份网格和各份的摆放,GLB 里写 EXT_mesh_gpu_instancing(几千根柱子、路灯、窗也只占一份的大小);id 要是新名字,只装这一种原型。之后对 id 雕刻、改材质 = 每一份都改;要单独改用 mesh.realize 展开";

pub fn one(p: &Value) -> Result<Xf, ApiError> {
    if p.is_object() {
        return args::place(p);
    }
    let n = args::floats(&json!({"n": p}), "n");
    if !(3..=5).contains(&n.len()) {
        return Err(args::bad("list", "entries must be [x, y, z], [x, y, z, degrees about y], [x, y, z, degrees, scale] or {at, rot, scale}", p));
    }
    Ok(Xf::trs([n[0], n[1], n[2]], [0.0, n.get(3).copied().unwrap_or(0.0), 0.0], [n.get(4).copied().unwrap_or(1.0); 3]))
}

pub fn register(reg: &mut Registry) {
    reg.command("mesh.place", "一次摆很多份:物体 from 按 list 里的位置各摆一份,成物体 id。缺省做成实例(只存一份网格,文件小、内存省)—— 柱子、窗、路灯、招牌、座位、树这类重复的东西都用它,比循环调 mesh.copy 快得多", |ctx, a| {
        let list = a["list"].as_array().filter(|l| !l.is_empty()).ok_or_else(|| args::bad("list", "must be a list of placements", &a["list"]))?;
        let xfs = list.iter().map(one).collect::<Result<Vec<_>, _>>()?;
        put(stage(ctx), args::s(a, "from", ""), args::s(a, "id", ""), xfs, args::b(a, "instance", true))
    })
    .arg("from", "string", "摆哪个物体(原型;摆完用 mesh.delete 删掉它自己)")
    .arg("id", "string", "摆成的物体叫什么")
    .arg("list", "([number, number, number] | [number, number, number, number] | [number, number, number, number, number] | {at?: [number, number, number], rot?: [number, number, number], scale?: number | [number, number, number]})[]", "每一份的摆放:[x, y, z]、[x, y, z, 绕 y 转几度]、[x, y, z, 度, 倍数],或 {at, rot, scale}")
    .opt("instance", "boolean", "true", INSTANCE)
    .ret("{id: string, verts: number, tris: number, size: [number, number, number], instances?: number}")
    .example(r#"{"from": "lamp", "id": "lamps", "list": [[0, 0, 0], [8, 0, 0, 90], [16, 0, 0, 180, 1.1]]}"#);

    reg.command("mesh.realize", "把实例物体展开成一份真的网格(每一份各抄一遍),之后就能单独改其中一份、做布尔、合成实体", |ctx, a| {
        let id = args::s(a, "id", "");
        let ob = stage(ctx).obj_mut(id)?;
        ob.realize();
        Ok(info(id, ob))
    })
    .arg("id", "string", "物体")
    .ret("{id: string, verts: number, tris: number, size: [number, number, number]}")
    .example(r#"{"id": "lamps"}"#);
}
