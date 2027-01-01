use crate::args;
use crate::fuse;
use crate::stage::{Obj, stage};
use engine_api::{ApiError, Registry, json};
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, Xf, normals};

fn hits(pos: &[V3], tris: &[[u32; 3]]) -> Option<(usize, Vec<V3>)> {
    let mut probe = Mesh::new();
    probe.mat("");
    pos.iter().for_each(|p| drop(probe.push(*p, Y, [0.0; 2], [255; 4])));
    tris.iter().for_each(|t| probe.push_tri(t[0], t[1], t[2], 0));
    crate::selfhit::selfhits(&probe, 3_000_000, 20_000)
}

fn untie(pos: &mut [V3], tris: &[[u32; 3]], mut at: Vec<V3>, h: f32) -> Option<usize> {
    let mut left = None;
    for k in 0..12 {
        let cell = |p: V3| p.map(|x| (x / h * 0.5).floor() as i64);
        let mut near: std::collections::HashSet<[i64; 3]> = Default::default();
        for p in &at {
            let c = cell(*p);
            (-1..=1).for_each(|x| (-1..=1).for_each(|y| (-1..=1).for_each(|z| drop(near.insert([c[0] + x, c[1] + y, c[2] + z])))));
        }
        fuse::ease(pos, tris, 2 + k, h * (0.6 + 0.2 * k as f32), &|p| near.contains(&cell(p)));
        let (n, next) = hits(pos, tris)?;
        left = Some(n);
        if n == 0 {
            break;
        }
        at = next;
    }
    left
}

pub fn register(reg: &mut Registry) {
    reg.command("mesh.fuse", "合成一个实体:互相穿插、叠着、挨着的零件(几十个物体也行)并成一张封闭的外皮 —— 没有开口、没有三面共用的边、里面的空腔和隔板都没了,能存 STL / 3MF 去打印。按格子求里外(格子边长 = 最长边 / res),平面照原位置,棱角在一个格子以内会切平,比格子薄的墙会丢;单面的片先加厚成一个半格子。之后按 error 减面", |ctx, a| {
        let st = stage(ctx);
        let ids = st.pick(&args::strs(a, "ids"))?;
        let id = args::s(a, "id", "").to_string();
        if id.is_empty() {
            return Err(args::bad("id", "must not be empty", &a["id"]));
        }
        let mut meshes = Vec::new();
        for k in &ids {
            let o = st.obj(k)?;
            for xf in o.places() {
                let mut m = o.mesh.clone();
                m.transform(xf);
                meshes.push(m);
            }
        }
        let (lo, hi) = meshes.iter().filter(|m| m.nv() > 0).map(Mesh::bounds).fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), (a, b)| (vmin(l, a), vmax(h, b)));
        if lo[0] > hi[0] {
            return Err(ApiError::bad_args("These objects have no triangles"));
        }
        let e = sub(hi, lo);
        let h = if a["size"].is_number() { args::pos(a, "size", 0.01)? } else { e[0].max(e[1]).max(e[2]) / args::pos(a, "res", 512.0)?.clamp(16.0, 3000.0) };
        let cells = e.iter().map(|x| (x / h) as f64 + 5.0).product::<f64>();
        if cells > 3e9 {
            return Err(ApiError::new("too_big", format!("{:.1} × 10⁸ grid cells do not fit in memory (limit 30 × 10⁸)", cells / 1e8)).with("cell", h).hint("Lower res or raise size"));
        }
        let mut soup = Vec::new();
        let sheets: usize = meshes.iter().map(|m| fuse::solid_soup(m, args::f(a, "thin", h * 1.5).max(1e-9), &mut soup)).sum();
        drop(meshes);
        let r = fuse::fuse(&soup, &fuse::Opts { h, floor: a["floor"].as_f64().map(|x| x as f32), fill: args::b(a, "fill", true), drop: args::f(a, "drop", 1e-6).clamp(0.0, 1.0), thicken: args::u(a, "thicken", 0).min(16) });
        drop(soup);
        let (mut pos, mut tris) = (r.pos, r.tris);
        let raw = tris.len();
        if raw == 0 {
            return Err(ApiError::bad_args("The merge is empty: every wall is thinner than a grid cell").with("cell", h).hint("Raise res"));
        }
        let target = args::u(a, "tris", 0) as usize;
        let error = args::f(a, "error", h * 0.15).max(0.0);
        let mut crossed = Some(0);
        if error > 0.0 || target > 0 {
            let (p0, t0) = (pos.clone(), tris.clone());
            let cell = |p: V3| p.map(|x| (x / (h * 4.0)).floor() as i64);
            let mut hold: std::collections::HashSet<[i64; 3]> = Default::default();
            for k in 0..2 {
                crate::decim::decimate(&mut pos, &mut tris, target.max(4), error, &|p| !hold.is_empty() && hold.contains(&cell(p)));
                let hits = hits(&pos, &tris);
                crossed = hits.as_ref().map(|x| x.0);
                let Some((n, at)) = hits.filter(|x| x.0 > 0) else { break };
                if k == 1 || n > 20_000 {
                    crossed = untie(&mut pos, &tris, at, h);
                    break;
                }
                for p in at {
                    let c = cell(p);
                    (-1..=1).for_each(|x| (-1..=1).for_each(|y| (-1..=1).for_each(|z| drop(hold.insert([c[0] + x, c[1] + y, c[2] + z])))));
                }
                (pos, tris) = (p0.clone(), t0.clone());
            }
        }
        let mat = if a["mat"].is_string() { args::s(a, "mat", "default").to_string() } else { st.objs[&ids[0]].mesh.mats.first().cloned().unwrap_or_else(|| "default".into()) };
        let mut m = Mesh::new();
        let k = m.mat(&mat);
        pos.iter().for_each(|p| drop(m.push(*p, Y, [0.0; 2], [255; 4])));
        tris.iter().for_each(|t| m.push_tri(t[0], t[1], t[2], k));
        normals::auto(&mut m, args::f(a, "crease", 40.0));
        m.compact();
        if !args::b(a, "keep", false) {
            ids.iter().for_each(|k| drop(st.objs.remove(k)));
        }
        let mut ob = Obj::new(m);
        ob.xf = Xf::ID;
        st.objs.insert(id.clone(), ob);
        let m = &st.objs[&id].mesh;
        let mut out = crate::cmd_mesh::brief(&id, m);
        out["cell"] = json!(h);
        out["raw_tris"] = json!(raw);
        out["parts"] = json!(r.parts);
        out["dropped"] = json!(r.dropped);
        out["cavity_cells"] = json!(r.cavities);
        out["sheets"] = json!(sheets);
        out["self_intersections"] = json!(crossed);
        out["solid"] = crate::cmd_mesh::solid(m);
        let mut warn = Vec::new();
        if r.votes_split > 0.02 {
            warn.push(format!("{id}: {:.0}% of the cells disagree on inside and outside, so some part is open and pieces may be missing. Find it with mesh.check", r.votes_split * 100.0));
        }
        if r.parts > 1 {
            warn.push(format!("{id}: still {} unconnected solids after merging. They will fall apart when printed; overlap them or add a base", r.parts));
        }
        if !warn.is_empty() {
            out["warnings"] = json!(warn);
        }
        Ok(out)
    })
    .opt("ids", "string | string[]", "全部", "合哪些物体")
    .arg("id", "string", "合成的物体叫什么")
    .opt("res", "number", "512", "最长边分几格:越大越细、越慢(512 约几秒,1200 约半分钟)")
    .opt("size", "number", "按 res", "格子边长(米)")
    .opt("floor", "number", "无", "从这个高度(y)往下全切掉,底面是平的,好贴打印台")
    .opt("fill", "boolean", "true", "填实里面封死的空腔(打印时支撑料取不出来的)")
    .opt("thin", "number", "1.5 个格子", "单面的片加厚成多少米")
    .opt("thicken", "number", "0", "整个胖出几个格子:缩小打印时太薄的墙、柱子靠它打得出来(细缝会被填掉)")
    .opt("drop", "number", "0.000001", "体积不到最大一块几成的碎块丢掉")
    .opt("error", "number", "0.15 个格子", "减面的误差(米);0 = 不减")
    .opt("tris", "number", "按 error", "至多减到多少三角形")
    .opt("mat", "string", "第一个物体的材质", "材质")
    .opt("crease", "number", "40", "折角超过几度算硬边")
    .opt("keep", "boolean", "false", "原来的物体留着")
    .ret("{id: string, verts: number, tris: number, size: [number, number, number], cell: number, raw_tris: number, parts: number, dropped: number, cavity_cells: number, sheets: number, self_intersections: number | null, solid: {closed: boolean, volume: number | null}, warnings?: string[]}")
    .example(r#"{"ids": ["walls", "columns", "steps"], "id": "print", "res": 900, "floor": 0}"#);
}
