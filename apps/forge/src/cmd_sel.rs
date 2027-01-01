use crate::args;
use crate::cmd_mesh::brief;
use crate::scene::RScene;
use crate::sel;
use crate::stage::{Mat, Obj, Stage, stage};
use crate::view::{self, Mode};
use engine_api::{ApiError, Registry, Value, json};
use engine_core_mesh::v::*;
use engine_core_mesh::{select, select_ops};
use std::collections::BTreeMap;

macro_rules! syntax {
    () => {
        "选区 sel 的写法(一个对象,给了的几项都要满足):mat 材质名(或几个);group 顶点组(mesh.select 给 name 存的);tris 三角形号;all true;\
box {min, max} / sphere {at, r} / x、y、z [下限, 上限](null = 不限):三角形的重心在里面(世界坐标,米);facing {dir, deg?(45)} 面朝那边;\
part 连通块(0 = 面积最大的一块);near {obj, dist} 离物体 obj 的表面不超过 dist 米;inside {obj, reach?} 钻进物体 obj 表面里面(衣服穿模的地方);color {h?, s?, v?} 底色的色相(度)/ 饱和度 / 明度各在 [下限, 上限] 里(h 的下限比上限大 = 跨过 0 度;先 mesh.colors 看有哪些颜色);组合 not / any [..] / and [..];\
挑完再改:grow / shrink 往外长 / 往里缩几圈,soft 按顶点改的命令(挪、置换、抹平、弯拧收、刷色)在选区外这么远(米)以内渐弱。\
认 sel 的命令:mesh.move / displace / relax / twist / taper / bend / tint / solidify / subdivide / delete、mesh.bevel、mesh.split、mesh.pull、mat.assign"
    };
}
const SYNTAX: &str = syntax!();

fn preview(st: &Stage, id: &str, tris: &[bool], a: &Value) -> Result<Value, ApiError> {
    let ob = st.obj(id)?;
    let mut tmp = Stage::default();
    let mut m = ob.mesh.clone();
    for name in &m.mats {
        let two = st.mats.get(name).is_some_and(|x| x.two_sided);
        tmp.mats.insert(name.clone(), Mat { two_sided: two, ..Mat::default() });
    }
    select::assign(&mut m, tris, "__sel");
    tmp.mats.insert("__sel".into(), Mat { base: [1.0, 0.33, 0.04, 1.0], two_sided: true, ..Mat::default() });
    tmp.objs.insert(id.to_string(), Obj { mesh: m, ..ob.clone() });
    let path = args::path(a, "path")?;
    let mut views = args::strs(a, "views");
    if views.is_empty() {
        views = ["iso", "front", "right", "top"].map(String::from).to_vec();
    }
    let sc = RScene::build(&tmp, &[id.to_string()], &BTreeMap::new());
    let (img, _) = view::sheet(&sc, &views, args::u(a, "cell", 384).clamp(32, 2048), 2, Mode::Shaded)?;
    crate::cmd_io::save_png(&path, &img)?;
    Ok(json!(path.display().to_string()))
}

pub fn register(reg: &mut Registry) {
    reg.command("mesh.select", concat!("挑出物体的一部分看看(几个面、多大、在哪;path 给了出一张预览图:选中的橙色),name 给了存成顶点组(之后 sel: {group: 名字} 直接用)。", syntax!()), |ctx, a| {
        let id = args::s(a, "id", "");
        let name = args::s(a, "name", "");
        let st = stage(ctx);
        if args::b(a, "drop", false) {
            let ob = st.obj_mut(id)?;
            let before = ob.mesh.attrs.len();
            ob.mesh.attrs.retain(|x| x.name != select::group_attr(name));
            return Ok(json!({"id": id, "dropped": before != ob.mesh.attrs.len(), "groups": select::groups(&ob.mesh)}));
        }
        if a["sel"].is_null() {
            return Err(args::bad("sel", "is required (which faces to select)", &a["sel"]).hint(SYNTAX));
        }
        let s = if args::b(a, "empty_ok", false) { sel::opt(st, id, a)? } else { sel::need(st, id, a)? }.unwrap_or(sel::Sel { tris: Vec::new(), soft: 0.0 });
        let ob = st.obj(id)?;
        let m = &ob.mesh;
        let (lo, hi) = select::bounds(m, &s.tris);
        let area: f64 = (0..m.nt()).filter(|t| s.tris[*t]).map(|t| len(m.face_normal(t)) as f64 * 0.5).sum();
        let mut by_mat: BTreeMap<String, usize> = BTreeMap::new();
        for t in (0..m.nt()).filter(|t| s.tris[*t]) {
            *by_mat.entry(m.mats[m.tri_mat[t] as usize].clone()).or_default() += 1;
        }
        let (parts, _) = select::parts(&select::take(m, &s.tris));
        let mut out = json!({"id": id, "tris": [s.count(), m.nt()], "verts": s.weights(m).iter().filter(|w| **w > 0.0).count(), "area": area,
            "min": ob.xf.point(lo), "max": ob.xf.point(hi), "mats": by_mat, "parts": parts.iter().max().map_or(0, |x| x + 1)});
        if a["path"].is_string() {
            out["path"] = preview(st, id, &s.tris, a)?;
        }
        if !name.is_empty() {
            let ob = st.obj_mut(id)?;
            select::store(&mut ob.mesh, &s.tris, name);
            out["groups"] = json!(select::groups(&ob.mesh));
        }
        Ok(out)
    })
    .arg("id", "string", "物体")
    .opt("sel", sel::TY, "无", "选区(写法见上)")
    .opt("name", "string", "无", "存成这个名字的顶点组(存进 GLB 的自定义顶点量 _SEL_<名字>)")
    .opt("drop", "boolean", "false", "删掉顶点组 name(不挑)")
    .opt("empty_ok", "boolean", "false", "一个面都没选中也不算错(拿它量东西的时候:穿模的面有几个,0 是好事)")
    .opt("path", "string", "不出图", "预览图存到哪(.png;选中的橙色,别的中灰)")
    .opt("views", "string[]", "[\"iso\", \"front\", \"right\", \"top\"]", crate::cam::VIEWS)
    .opt("cell", "number", "384", "预览图每一格的边长(像素)")
    .ret("{id, tris: [number, number], verts: number, area: number, min, max, mats: object, parts: number, path?: string, groups?: string[]}")
    .example(r#"{"id": "lamp", "sel": {"y": [null, 0.05]}, "path": "out/base.png", "name": "base"}"#);

    reg.command("mesh.split", "选中的面拆出来成另一个物体 into(摆放、骨架照原物体;keep = 原物体里也留着,等于抄一份)", |ctx, a| {
        let (id, into) = (args::s(a, "id", ""), args::s(a, "into", ""));
        if into.is_empty() || into == id {
            return Err(args::bad("into", "needs a new object name different from id", &a["into"]));
        }
        let st = stage(ctx);
        let s = sel::need(st, id, a)?.ok_or_else(|| args::bad("sel", "is required (which faces to split off)", &a["sel"]).hint(SYNTAX))?;
        if st.objs.contains_key(into) {
            return Err(args::bad("into", "already exists", &a["into"]).hint("Use another name, or mesh.delete it first"));
        }
        let ob = st.obj_mut(id)?;
        let part = Obj { mesh: select::take(&ob.mesh, &s.tris), ..ob.clone() };
        if !args::b(a, "keep", false) {
            ob.mesh.keep_tris(&s.tris.iter().map(|x| !x).collect::<Vec<_>>());
        }
        let left = brief(id, &ob.mesh);
        let got = brief(into, &part.mesh);
        st.objs.insert(into.to_string(), part);
        Ok(json!({"from": left, "into": got}))
    })
    .arg("id", "string", "物体")
    .arg("sel", sel::TY, "选区(写法见 livwerk help mesh.select)")
    .arg("into", "string", "拆出来的物体叫什么")
    .opt("keep", "boolean", "false", "原物体里也留着这些面")
    .ret("{from: {id, verts, tris, size}, into: {id, verts, tris, size}}")
    .example(r#"{"id": "statue", "sel": {"part": 1}, "into": "debris"}"#);

    reg.command("mesh.pull", "拉出 / 压进:选中的面沿各处的平滑法线(给 dir 就都沿 dir,世界坐标)挪 dist 米(负数 = 压进去成凹槽),选区的边上补一圈侧壁(硬边,UV 按米铺)", |ctx, a| {
        let id = args::s(a, "id", "");
        let d = args::f(a, "dist", 0.0);
        if d == 0.0 || !d.is_finite() {
            return Err(args::bad("dist", "must be a nonzero number (meters; negative pushes in)", &a["dist"]));
        }
        let st = stage(ctx);
        let s = sel::need(st, id, a)?.ok_or_else(|| args::bad("sel", "is required (which faces to extrude)", &a["sel"]).hint(SYNTAX))?;
        let ob = st.obj_mut(id)?;
        let dir = if a["dir"].is_null() {
            None
        } else {
            let d = args::v3(a, "dir", Y)?;
            Some(ob.xf.inverse().map_or(d, |x| x.dir(d)))
        };
        let walls = select_ops::pull(&mut ob.mesh, &s.tris, d, dir);
        let mut out = brief(id, &ob.mesh);
        out["selected"] = json!(s.count());
        out["walls"] = json!(walls);
        Ok(out)
    })
    .arg("id", "string", "物体")
    .arg("sel", sel::TY, "选区(写法见 livwerk help mesh.select)")
    .arg("dist", "number", "挪多远(米;负数 = 压进去)")
    .opt("dir", "[number, number, number]", "各处的平滑法线", "都沿这个方向挪(世界坐标)")
    .ret("{id, verts, tris, size, selected: number, walls: number}")
    .example(r#"{"id": "box", "sel": {"facing": {"dir": [0, 1, 0], "deg": 10}}, "dist": 0.05}"#);

    reg.command("mat.assign", "选中的面换成材质 mat(没定过的材质是中灰,用 mat.set 定)", |ctx, a| {
        let (id, mat) = (args::s(a, "id", ""), args::s(a, "mat", ""));
        if mat.is_empty() {
            return Err(args::bad("mat", "needs a material name", &a["mat"]));
        }
        let st = stage(ctx);
        let s = sel::need(st, id, a)?.ok_or_else(|| args::bad("sel", "is required (which faces to change)", &a["sel"]).hint(SYNTAX))?;
        let ob = st.obj_mut(id)?;
        let n = select::assign(&mut ob.mesh, &s.tris, mat);
        let mats = ob.mesh.mats.clone();
        st.mats.entry(mat.to_string()).or_default();
        Ok(json!({"id": id, "changed": n, "selected": s.count(), "mats": mats}))
    })
    .arg("id", "string", "物体")
    .arg("sel", sel::TY, "选区(写法见 livwerk help mesh.select)")
    .arg("mat", "string", "换成哪种材质")
    .ret("{id: string, changed: number, selected: number, mats: string[]}")
    .example(r#"{"id": "lamp", "sel": {"y": [null, 0.05]}, "mat": "stone"}"#);
}
