use crate::args;
use crate::cmd_mesh::brief;
use crate::stage::{Obj, stage};
use engine_api::{Registry, json};
use engine_core_mesh::Mesh;

pub fn register(reg: &mut Registry) {
    reg.command("lod.make", "给物体减出远近级别,存 GLB 时写进 extras.lods(引擎的静态场景块直接用)。method:rust(各平台结果相同,漏出背面的级自动去掉)/ native(引擎原生,先去内层)/ terrain(地形,锁住开口边和接缝)/ off。三角形少于 4096 的不减", |ctx, a| {
        let st = stage(ctx);
        let id = args::s(a, "id", "");
        let method = args::s(a, "method", "rust").to_string();
        if !["rust", "native", "terrain", "off"].contains(&method.as_str()) {
            return Err(args::bad("method", "must be rust, native, terrain or off", &a["method"]));
        }
        let ob = st.obj_mut(id)?;
        ob.lod = (method != "off").then(|| method.clone());
        let mut parts = Vec::new();
        if method != "off" {
            for mi in 0..ob.mesh.mats.len() {
                let (verts, idx) = crate::glb_out::prim_arrays(&ob.mesh, mi);
                if idx.is_empty() {
                    continue;
                }
                let l = crate::lodgen::levels(&ob.mesh, &verts, &idx, &method);
                parts.push(json!({"mat": ob.mesh.mats[mi], "tris": idx.len() / 3, "levels": l.iter().map(|(ix, e)| json!({"tris": ix.len() / 3, "error_mm": e * 1000.0})).collect::<Vec<_>>()}));
            }
        }
        Ok(json!({"id": id, "method": method, "parts": parts}))
    })
    .arg("id", "string", "物体")
    .opt("method", "string", "\"rust\"", "rust / native / terrain / off")
    .ret("{id: string, method: string, parts: {mat: string, tris: number, levels: {tris: number, error_mm: number}[]}[]}")
    .example(r#"{"id": "vase"}"#);

    reg.command("mesh.quadify", "四边形重拓扑:相邻的三角形拼成四边形(按离直角多远、折多少打分,好的先拼;不跨 UV 接缝和材质),再细分一级成全四边形、抹匀贴回原表面(开口、接缝上的点不动)。结果的每个四边形是相邻的两个三角形,存 OBJ 时按四边形写;蒙皮、形态键这些跟着混", |ctx, a| {
        let ob = stage(ctx).obj_mut(args::s(a, "id", ""))?;
        let (m, s) = crate::quad::quadify(&ob.mesh, args::f(a, "max_angle", 30.0).clamp(0.0, 90.0), args::u(a, "relax", 4).min(100));
        ob.mesh = m;
        let mut out = brief(args::s(a, "id", ""), &ob.mesh);
        out["paired_quads"] = json!(s.quads);
        out["tris_left"] = json!(s.tris_left);
        out["quads"] = json!(ob.mesh.nt() / 2);
        out["valence4"] = json!(s.valence4);
        out["angle_dev_p95"] = json!(s.angle_p95);
        Ok(out)
    })
    .arg("id", "string", "物体")
    .opt("max_angle", "number", "30", "两个三角形折得超过几度就不拼")
    .opt("relax", "number", "4", "细分后抹匀几遍")
    .ret("{id: string, verts: number, tris: number, paired_quads: number, tris_left: number, quads: number, valence4: number, angle_dev_p95: number}")
    .example(r#"{"id": "body"}"#);

    crate::cmd_crowd::register(reg);
    crate::cmd_garden::register(reg);

    reg.command("mesh.hair", "长头发 / 毛 / 草叶:在物体 on 的表面上撒 count 个发根,每根从法线长出 length 米、分 segs 节,往下垂(gravity)、打卷(curl 度 / 节),做成朝着表面的扁带(两面画的卡片,宽 width 往梢收窄);每个顶点带走向 _DIR(存 GLB 时写成属性,引擎读成发丝方向),UV 的 v 从根到梢 0 → 1。并成物体 id", |ctx, a| {
        let st = stage(ctx);
        let (id, on) = (args::s(a, "id", "").to_string(), args::s(a, "on", ""));
        let mut scalp = st.obj(on)?.mesh.clone();
        scalp.transform(st.obj(on)?.xf);
        let o = crate::grow::Hair { count: args::u(a, "count", 2000).min(500_000) as usize, length: args::pos(a, "length", 0.25)?, segs: args::u(a, "segs", 8).clamp(1, 64), width: args::pos(a, "width", 0.006)?, curl: args::f(a, "curl", 0.0), gravity: args::f(a, "gravity", 1.0).max(0.0), seed: args::u(a, "seed", 1), jitter: args::f(a, "jitter", 0.3).clamp(0.0, 1.0) };
        let mat = args::s(a, "mat", "hair").to_string();
        let m = crate::grow::hair(&scalp, &o, &mat);
        let mut hm = st.mat(&mat);
        hm.two_sided = true;
        st.mats.entry(mat).or_insert(hm);
        st.objs.insert(id.clone(), Obj::new(m));
        Ok(brief(&id, &st.objs[&id].mesh))
    })
    .arg("id", "string", "长出来的物体")
    .arg("on", "string", "长在哪个物体的表面上(头皮、身体、地面)")
    .opt("count", "number", "2000", "几根")
    .opt("length", "number", "0.25", "多长(米)")
    .opt("segs", "number", "8", "分几节")
    .opt("width", "number", "0.006", "发带多宽(米;往梢收窄)")
    .opt("curl", "number", "0", "每节绕发根的法线打卷几度")
    .opt("gravity", "number", "1", "往下垂的程度")
    .opt("jitter", "number", "0.3", "长短随机差几成")
    .opt("mat", "string", "\"hair\"", "材质名(两面画)")
    .opt("seed", "number", "1", "随机种子")
    .ret("{id: string, verts: number, tris: number}")
    .example(r#"{"id": "fur", "on": "deer", "count": 20000, "length": 0.03, "width": 0.002, "gravity": 0.3}"#);

    crate::cmd_geo2::register(reg);
}

pub fn smooth(m: &mut Mesh) {
    m.nrm = crate::morph::smooth_normals(&m.pos, &m.idx);
}
