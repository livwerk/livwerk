use crate::args;
use crate::stage::stage;
use engine_api::{Registry, Value, json};
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;

fn soup(m: &Mesh) -> Vec<[V3; 3]> {
    (0..m.nt()).map(|t| m.tri_pos(t)).collect()
}

pub fn report(m: &Mesh, refm: Option<&Mesh>, samples: usize) -> Value {
    let q = crate::qstats::quality(&crate::qstats::faces(m));
    let mut out = json!({
        "quads": q.quads, "tris": q.tris, "inner_verts": q.inner, "regular": q.regular,
        "valence": {"3": q.val3, "5": q.val5, "6+": q.val6},
        "angle_dev": {"mean": q.ang_mean, "p95": q.ang_p95, "max": q.ang_max},
        "aspect_p95": q.aspect_p95, "edge_mean": q.edge_mean, "edge_cv": q.edge_cv,
        "open_edges": q.open_edges, "nonmanifold_edges": q.nonmanifold_edges, "flipped_edges": q.flipped_edges, "folded_quads": q.folded,
    });
    if !q.nonmanifold_at.is_empty() || !q.open_at.is_empty() {
        out["where"] = json!({"nonmanifold": q.nonmanifold_at, "open": q.open_at});
    }
    if let Some(r) = refm {
        let (sa, sb) = (soup(m), soup(r));
        let mm = |d: crate::measure::Dist| json!({"mean": d.mean * 1000.0, "p95": d.p95 * 1000.0, "max": d.max * 1000.0});
        out["to_ref_mm"] = mm(crate::measure::deviation(&sa, &crate::ray::Bvh::build(&sb), samples));
        out["from_ref_mm"] = mm(crate::measure::deviation(&sb, &crate::ray::Bvh::build(&sa), samples));
    }
    out
}

pub fn register(reg: &mut Registry) {
    reg.command("mesh.wrap", "重新包一层皮:双层壳、碎片、三面共边都变成一张外皮。UV 丢掉、法线重算,蒙皮和形态键搬过来。比 2 × offset 格大的破洞会灌进去、里面也包一层:破洞多就把 offset 给 4 左右,再看 clean.outer 的 hidden_share 是不是接近 0", |ctx, a| {
        let id = args::s(a, "id", "");
        let ob = stage(ctx).obj_mut(id)?;
        let w = crate::remesh::wrap(&soup(&ob.mesh), &crate::remesh::Opts { grid: args::u(a, "grid", 256).clamp(32, 512), offset: args::f(a, "offset", 0.8), skin: args::f(a, "skin", 0.03) });
        let mat = ob.mesh.mats.first().cloned().unwrap_or_else(|| "default".into());
        let old = core::mem::replace(&mut ob.mesh, crate::unwrap::from_positions(&w.pos, &w.tris, &mat, args::f(a, "crease", 50.0)));
        if crate::carry::worth(&old) {
            crate::carry::carry(&old, &mut ob.mesh, &crate::carry::What { uv2: false, ..Default::default() });
        }
        let mut out = crate::cmd_mesh::brief(id, &ob.mesh);
        out["cell_mm"] = json!(w.cell * 1000.0);
        Ok(out)
    })
    .arg("id", "string", "物体")
    .opt("grid", "number", "256", "最长的一边切成多少格(32 … 512)")
    .opt("offset", "number", "0.8", "外皮先包在离原表面多远(格)")
    .opt("skin", "number", "0.03", "贴回去之后离原表面留多远(格)")
    .opt("crease", "number", "50", "重算法线的硬边门槛")
    .ret("{id: string, verts: number, tris: number, size: [number, number, number], cell_mm: number}")
    .example(r#"{"id": "lion", "grid": 256}"#);

    reg.command("mesh.retopo", "四边形重拓扑:顺着形体、棱(折角超过 sharp)、开口、材质分界走线,带骨架的在关节处出环线。面数由 faces 或 edge 定。材质、顶点色、蒙皮、形态键、UV 都搬过来,贴图不用重烘。每个四边形是相邻的两个三角形,存 OBJ 时写成四边形。乱的网格先 mesh.wrap", |ctx, a| {
        let st = stage(ctx);
        let id = args::s(a, "id", "").to_string();
        let into = args::s(a, "into", &id).to_string();
        let ob = st.obj(&id)?;
        let rn = a["rig"].as_str().map(|s| s.to_string()).or_else(|| ob.rig.clone());
        let rig = match &rn {
            Some(r) => Some(st.rig(r)?.clone()),
            None => None,
        };
        let o = crate::retopo::Opts {
            faces: args::u(a, "faces", 4000).clamp(16, 2_000_000),
            edge: args::f(a, "edge", 0.0).max(0.0),
            sharp: args::f(a, "sharp", 40.0).clamp(0.0, 180.0),
            mats: args::b(a, "mats", true),
            bones: args::f(a, "bones", 2.0).max(0.0),
            iters: args::u(a, "iters", 8),
            subdivide: args::b(a, "subdivide", false),
            consistent: args::b(a, "consistent", true),
            cones: args::b(a, "cones", false),
            smooth: args::f(a, "smooth", if args::f(a, "sharp", 40.0) > 0.0 { 0.0 } else { 0.25 }).clamp(0.0, 4.0),
            relax: args::u(a, "relax", 4),
            seed: args::u(a, "seed", 0) as u64,
            sym: match args::s(a, "symmetry", "") {
                "" => None,
                "x" => Some(0),
                "y" => Some(1),
                "z" => Some(2),
                _ => return Err(args::bad("symmetry", "must be x, y or z", &a["symmetry"])),
            },
            dump: args::s(a, "dump", "").to_string(),
        };
        if !o.dump.is_empty() {
            crate::fence::write(std::path::Path::new(&o.dump))?;
        }
        let (m, s) = crate::retopo::retopo(&ob.mesh, rig.as_ref(), &o).map_err(|e| engine_api::ApiError::bad_args(format!("{id}: {e}")))?;
        let mut nob = ob.clone();
        nob.mesh = m;
        nob.lod = None;
        let mut out = crate::cmd_mesh::brief(&into, &nob.mesh);
        out["quality"] = report(&nob.mesh, None, 0);
        out["edge"] = json!(s.edge);
        out["samples"] = json!(s.samples);
        out["levels"] = json!(s.sizes);
        out["crease_verts"] = json!(s.crease_verts);
        out["corners"] = json!(s.corners);
        out["corner_kinds"] = json!({"junctions": s.corner_kinds[1], "turns": s.corner_kinds[2]});
        out["crease_ends"] = json!(s.corner_kinds[0]);
        out["pinches"] = json!(s.pinches);
        out["optimized"] = json!({"turned": s.turned, "collapsed": s.collapsed, "unstacked": s.unstacked});
        out["polys"] = json!({"3": s.polys[0], "4": s.polys[1], "5": s.polys[2], "6+": s.polys[3], "paired": s.paired, "dropped": s.dropped, "holes_filled": s.filled, "tris_left": s.tris_left});
    out["orientation_singularities"] = json!(s.o_sing);
    let l = s.p_left;
    out["position_singularities"] = json!({"before": s.p_sing[0], "after": s.p_sing[1], "pairs": s.p_sing[2],
        "left": {"not_unit": l[0], "near_orient": l[1], "near_open": l[2], "partner_unreached": l[3], "no_partner": l[4]}});
    out["graph_valence"] = json!({"3": s.g_valence[0], "4": s.g_valence[1], "5": s.g_valence[2], "6+": s.g_valence[3]});
        out["ms"] = Value::Object(s.ms.iter().map(|(k, v)| (k.to_string(), json!(v.round()))).collect());
        st.objs.insert(into, nob);
        Ok(out)
    })
    .arg("id", "string", "物体")
    .opt("into", "string", "id", "结果放进哪个物体(缺省换掉原来的)")
    .opt("faces", "number", "4000", "要多少个四边形")
    .opt("edge", "number", "按 faces", "边长(米),给了就不看 faces")
    .opt("sharp", "number", "40", "折角超过几度的边当棱(0 = 不认;生物、角色用 0 或调大)")
    .opt("mats", "boolean", "true", "材质分界也当棱")
    .opt("rig", "string", "物体绑的骨架", "顺着这副骨架的骨走线(没蒙皮的按离哪根骨近)")
    .opt("bones", "number", "2", "骨拉线的力度(0 = 不用骨)")
    .opt("iters", "number", "8", "每一级上场抹几遍")
    .opt("cones", "boolean", "false", "消位置奇点的第二遍:一对一对消完还剩的(30 圈内没有正好抵消的),就近送进方向场奇异的面(那里本来就长不是四条边的点)")
    .opt("smooth", "number", "不认棱(sharp 0)时 0.25,认棱时 0", "方向场用的法线先抹平多大一片(格子边长的几倍;0 = 不抹)。图生 3D 的表面有比格子细的起伏,法线一抖十字就跟着拧,冒出成对的奇点;点的位置不动")
    .opt("consistent", "boolean", "true", "取网格之前先消位置奇点(格子原点绕一个面对不上的地方,会长出三边、五边点;一正一反的配对消掉,QuadriFlow 的整数一致性的配对版)")
    .opt("subdivide", "boolean", "false", "true = 按两倍边长取网格再细分一级成全四边形(Instant Meshes 的做法,奇点少一些,比两倍边长还细的部位会坏);false = 按边长取,三角形两两配对成四边形")
    .opt("relax", "number", "4", "拆成全四边形之后抹匀几遍")
    .opt("seed", "number", "0", "场的起头")
    .opt("dump", "string", "\"\"", "查问题用:认出来的棱和角存成 OBJ(路径前缀,存 <前缀>_crease(留下的棱)/ _raw(削细之前的)/ _end / _junction / _turn.obj)")
    .opt("symmetry", "string", "\"\"", "左右对称:x / y / z = 沿那根轴 = 0 的平面(物体自己的坐标)对称,只做一半再照镜子(中线上出一圈线)")
    .ret("{id: string, verts: number, tris: number, quality: object, edge: number, samples: number, levels: number[], crease_verts: number, corners: number, corner_kinds: {junctions: number, turns: number}, crease_ends: number, pinches: number, optimized: {turned: number, collapsed: number, unstacked: number}, polys: object, ms: object}")
    .example(r#"{"id": "lion", "faces": 6000, "sharp": 0, "into": "lion_quad"}"#);

    reg.command("mesh.quality", "量四边形网格好不好:四边形 / 三角形各几个,里面的点里四条边的占几成(regular)和三、五、六条边的各几个,四边形的角离直角差几度,长宽比,边长匀不匀,开口 / 三面共边 / 绕向不一致的边(有的话 where 给出前几条在哪);给了 ref 再量到 ref 表面的双向距离(毫米)。相邻的 (a, b, c)、(a, c, d) 算一个四边形(重拓扑的结果、OBJ 读进来的四边形都是这样)", |ctx, a| {
        let st = stage(ctx);
        let id = args::s(a, "id", "");
        let ob = st.obj(id)?;
        let mut m = ob.mesh.clone();
        m.transform(ob.xf);
        let r = match a["ref"].as_str() {
            Some(r) => {
                let o = st.obj(r)?;
                let mut rm = o.mesh.clone();
                rm.transform(o.xf);
                Some(rm)
            }
            None => None,
        };
        let mut out = report(&m, r.as_ref(), args::u(a, "samples", 20000).clamp(100, 1_000_000) as usize);
        out["id"] = json!(id);
        Ok(out)
    })
    .arg("id", "string", "物体")
    .opt("ref", "string", "", "原模型(量离它的表面多远)")
    .opt("samples", "number", "20000", "量距离时每边撒几个点")
    .ret("{id: string, quads: number, tris: number, inner_verts: number, regular: number, valence: {\"3\": number, \"5\": number, \"6+\": number}, angle_dev: {mean: number, p95: number, max: number}, aspect_p95: number, edge_mean: number, edge_cv: number, open_edges: number, nonmanifold_edges: number, flipped_edges: number, folded_quads: number, where?: {nonmanifold: number[][], open: number[][]}, to_ref_mm?: {mean: number, p95: number, max: number}, from_ref_mm?: {mean: number, p95: number, max: number}}")
    .readonly()
    .example(r#"{"id": "lion_qf", "ref": "lion"}"#);
}
