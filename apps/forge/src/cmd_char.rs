use crate::args;
use crate::cmd_mesh::brief;
use crate::fill;
use crate::sel;
use crate::stage::{Stage, stage};
use engine_api::{ApiError, Registry, Value, json};
use engine_core_mesh::select;

pub fn simplify_keep_uv(st: &mut Stage, a: &Value) -> Result<Value, ApiError> {
    let id = args::s(a, "id", "");
    let only = sel::need(st, id, a)?.map(|s| s.tris);
    let ob = st.obj_mut(id)?;
    let movable = only.as_ref().map_or(ob.mesh.nt(), |s| s.iter().filter(|x| **x).count());
    let target = if a["tris"].is_number() { args::u(a, "tris", 0) as usize } else { (movable as f32 * args::f(a, "ratio", 0.1).clamp(0.0, 1.0)) as usize };
    let o = crate::simplify_uv::Opts { target: target.max(4), max_error: args::f(a, "max_error", 0.0), uv_weight: args::f(a, "uv_weight", 1.0), seam_weight: args::f(a, "seam_weight", 1.0), only };
    let (new, s) = crate::simplify_uv::simplify(&ob.mesh, &o, args::f(a, "crease", 180.0));
    let old = core::mem::replace(&mut ob.mesh, new);
    let carried = crate::carry::worth(&old).then(|| crate::carry::carry(&old, &mut ob.mesh, &crate::carry::What { uv2: false, ..Default::default() }));
    let mut out = brief(id, &ob.mesh);
    if let Some(c) = carried {
        out["carried"] = json!({"skin": c.skin, "morphs": c.morphs, "farthest_mm": c.farthest * 1000.0});
    }
    out["before"] = json!(s.before);
    out["tris"] = json!(ob.mesh.nt());
    out["error_mm"] = json!(s.error * 1000.0);
    out["stopped_early"] = json!(s.stopped_early);
    out["keep_uv"] = json!({"collapses": s.collapses, "seam_edges": s.seam_edges, "corners": [s.wedges.0, s.wedges.1], "part_tris": s.tris});
    Ok(out)
}

pub fn register(reg: &mut Registry) {
    reg.command("mesh.colors", "物体上都有哪些颜色、各占多少面积(按底色贴图 × 材质底色,每个三角形取 4 个点平均;HSV 切成格子,从大到小给前 top 格):每格给占几成面积、平均的 h(色相,度)/ s(饱和度)/ v(明度)和这一格的范围 color —— 直接能抄进选区 sel 的 color 里(图生 3D 的角色一张网格连着头发、衣服、皮肤,按颜色拆)。sel 给了只看这一部分", |ctx, a| {
        let st = stage(ctx);
        let id = args::s(a, "id", "");
        let pick = sel::opt(st, id, a)?;
        let ob = st.obj(id)?;
        let mut out = crate::selcolor::palette(st, &ob.mesh, pick.as_ref().map(|s| s.tris.as_slice()), args::u(a, "top", 12).clamp(1, 240) as usize);
        out["id"] = json!(id);
        Ok(out)
    })
    .arg("id", "string", "物体")
    .opt("sel", sel::TY, "无", sel::DOC)
    .opt("top", "number", "12", "给面积最大的几格")
    .ret("{id: string, area: number, colors: {share: number, tris: number, h: number, s: number, v: number, color: {h?: [number, number], s: [number, number], v: [number, number]}}[]}")
    .readonly()
    .example(r#"{"id": "girl"}"#);

    reg.command("mesh.fill", "补洞:找出开口的边界环,每个环补一片和四周相切的面(flat = 平着补),UV、蒙皮、形态键一起接上。该开着的口(领口、裙摆)用 max_edges、sel、loops 挡住;dry = 只列出环不补。补的面用材质 mat、存成顶点组 name", |ctx, a| {
        let st = stage(ctx);
        let id = args::s(a, "id", "");
        let only = sel::opt(st, id, a)?.map(|s| s.tris);
        let pick = a["loops"].as_array().map(|l| l.iter().filter_map(|x| x.as_u64().map(|x| x as usize)).collect::<Vec<_>>());
        let o = fill::Opts { max_edges: args::u(a, "max_edges", 4000).max(3) as usize, rings: args::u(a, "rings", 8).min(64) as usize, flat: args::b(a, "flat", false), mat: a["mat"].as_str().map(str::to_string), only, pick, dry: args::b(a, "dry", false) };
        let ob = st.obj_mut(id)?;
        let r = fill::fill(&mut ob.mesh, &o);
        let name = args::s(a, "name", "");
        if !name.is_empty() && ob.mesh.nt() > r.nt0 {
            let new: Vec<bool> = (0..ob.mesh.nt()).map(|t| t >= r.nt0).collect();
            select::store(&mut ob.mesh, &new, name);
        }
        let loops: Vec<Value> = r.loops.iter().map(|l| json!({"edges": l.edges, "length": l.length, "center": ob.xf.point(l.center), "filled": l.filled, "verts": l.verts, "tris": l.tris})).collect();
        let mut out = brief(id, &ob.mesh);
        out["filled"] = json!(r.loops.iter().filter(|l| l.filled).count());
        out["skipped"] = json!(r.loops.iter().filter(|l| !l.filled).count());
        out["added"] = json!({"verts": ob.mesh.nv() - r.nv0, "tris": ob.mesh.nt() - r.nt0});
        out["solver"] = json!(r.solver);
        out["loops"] = json!(loops);
        Ok(out)
    })
    .arg("id", "string", "物体")
    .opt("max_edges", "number", "4000", "边数超过它的环不补")
    .opt("sel", sel::TY, "无", "只补碰到这些面的环(选区的写法见 livwerk help mesh.select)")
    .opt("loops", "number[]", "全部", "只补这几号环(号 = 结果 loops 里的次序,先 dry 看)")
    .opt("dry", "boolean", "false", "只列出环,不补")
    .opt("rings", "number", "8", "至多往里缩几圈(圈数按环的大小定,这是上限)")
    .opt("flat", "boolean", "false", "不解光滑的位置:新点留在环往中心缩的地方")
    .opt("mat", "string", "环边上那个面的材质", "补的面用的材质")
    .opt("name", "string", "无", "补的面存成这个名字的顶点组")
    .ret("{id: string, verts: number, tris: number, size: [number, number, number], filled: number, skipped: number, added: {verts: number, tris: number}, solver: string, loops: {edges: number, length: number, center: [number, number, number], filled: boolean, verts: number, tris: number}[]}")
    .example(r#"{"id": "body", "max_edges": 600, "mat": "patch", "name": "patch"}"#);
}
