use crate::args;
use crate::stage::{Obj, stage};
use engine_api::{ApiError, Command, Ctx, Registry, Value, json};
use engine_core_base::fm;
use engine_core_mesh::sweep::Sweep;
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, prims, slab, sweep};

const V3T: &str = "number | [number, number, number]";

pub(crate) fn placed(c: &mut Command) -> &mut Command {
    c.opt("mat", "string", "\"default\"", "材质名(mat.set 定它长什么样)")
        .opt("at", "[number, number, number]", "[0, 0, 0]", "摆在哪(米)")
        .opt("rot", "[number, number, number]", "[0, 0, 0]", "欧拉角(度):先绕 X、再绕 Y、再绕 Z")
        .opt("scale", V3T, "1", "放大倍数")
        .ret("{id: string, added: {verts: number, tris: number}, verts: number, tris: number, size: [number, number, number]}")
}

pub fn brief(id: &str, m: &Mesh) -> Value {
    let (lo, hi) = m.bounds();
    json!({"id": id, "verts": m.nv(), "tris": m.nt(), "size": sub(hi, lo)})
}

pub fn solid(m: &Mesh) -> Value {
    let r = engine_core_mesh::check::check(m, 0.00001);
    json!({"closed": r.closed(), "open_edges": r.boundary_edges, "nonmanifold_edges": r.nonmanifold_edges, "degenerate": r.degenerate, "volume": if r.closed() { json!(r.volume) } else { Value::Null }})
}

pub(crate) fn add(ctx: &mut Ctx, a: &Value, part: Mesh) -> Result<Value, ApiError> {
    let id = args::s(a, "id", "");
    if id.is_empty() {
        return Err(args::bad("id", "must not be empty", &a["id"]));
    }
    if part.nt() == 0 {
        return Err(ApiError::bad_args("This shape has no triangles: the size or the number of points is too small").with("args", a.clone()));
    }
    let xf = args::place(a)?;
    let st = stage(ctx);
    let ob = st.objs.entry(id.to_string()).or_insert_with(|| Obj::new(Mesh::new()));
    ob.mesh.append(&part, xf);
    let mut out = brief(id, &ob.mesh);
    out["added"] = json!({"verts": part.nv(), "tris": part.nt()});
    Ok(out)
}

fn smooth_path(p: &[V3], n: u32, looped: bool) -> Vec<V3> {
    if n == 0 || p.len() < 3 {
        return p.to_vec();
    }
    let len = p.len();
    let at = |i: i64| -> V3 { if looped { p[i.rem_euclid(len as i64) as usize] } else { p[i.clamp(0, len as i64 - 1) as usize] } };
    let segs = if looped { len } else { len - 1 };
    let mut out = Vec::new();
    for s in 0..segs as i64 {
        let (p0, p1, p2, p3) = (at(s - 1), at(s), at(s + 1), at(s + 2));
        for k in 0..=n {
            let t = k as f32 / (n + 1) as f32;
            let (t2, t3) = (t * t, t * t * t);
            let w = [-0.5 * t3 + t2 - 0.5 * t, 1.5 * t3 - 2.5 * t2 + 1.0, -1.5 * t3 + 2.0 * t2 + 0.5 * t, 0.5 * t3 - 0.5 * t2];
            out.push(add3(add3(mul(p0, w[0]), mul(p1, w[1])), add3(mul(p2, w[2]), mul(p3, w[3]))));
        }
    }
    if !looped {
        out.push(p[len - 1]);
    }
    out
}

fn add3(a: V3, b: V3) -> V3 {
    engine_core_mesh::v::add(a, b)
}

pub fn register(reg: &mut Registry) {
    placed(reg.command("mesh.box", "方块(以原点为中心)。bevel > 0 时棱和角是圆的", |ctx, a| {
        let m = prims::boxy(args::s(a, "mat", "default"), args::v3(a, "size", [1.0; 3])?, args::f(a, "bevel", 0.0), args::u(a, "segs", 3));
        add(ctx, a, m)
    })
    .arg("id", "string", "物体名(已有就接进去)")
    .opt("size", V3T, "1", "三个方向的总尺寸(米)")
    .opt("bevel", "number", "0", "圆角半径(米);0 = 直角")
    .opt("segs", "number", "3", "每个圆角分几段"))
    .example(r#"{"id": "crate", "size": [1, 0.6, 0.8], "bevel": 0.03, "at": [0, 0.3, 0]}"#);

    placed(reg.command("mesh.plane", "平板(在 y = 0,朝上)", |ctx, a| {
        let cuts = args::floats(a, "cuts");
        let m = prims::plane(args::s(a, "mat", "default"), args::pos(a, "w", 1.0)?, args::pos(a, "d", 1.0)?, cuts.first().map(|x| *x as u32).unwrap_or(1), cuts.get(1).or(cuts.first()).map(|x| *x as u32).unwrap_or(1));
        add(ctx, a, m)
    })
    .arg("id", "string", "物体名(已有就接进去)")
    .opt("w", "number", "1", "宽(x,米)")
    .opt("d", "number", "1", "深(z,米)")
    .opt("cuts", "number | [number, number]", "1", "分成几格(x、z)"))
    .example(r#"{"id": "floor", "w": 4, "d": 4}"#);

    placed(reg.command("mesh.sphere", "球 / 椭球", |ctx, a| {
        let m = prims::sphere(args::s(a, "mat", "default"), args::v3(a, "r", [0.5; 3])?, args::u(a, "segs", 32), args::u(a, "rings", 16));
        add(ctx, a, m)
    })
    .arg("id", "string", "物体名(已有就接进去)")
    .opt("r", V3T, "0.5", "半径(米);给三个数是椭球")
    .opt("segs", "number", "32", "一圈几段")
    .opt("rings", "number", "16", "从上到下几段"))
    .example(r#"{"id": "ball", "r": 0.25, "at": [0, 0.25, 0]}"#);

    placed(reg.command("mesh.cylinder", "圆柱 / 圆台 / 圆锥(轴沿 y,以原点为中心)", |ctx, a| {
        let r = args::f(a, "r", 0.5);
        let m = prims::cylinder(args::s(a, "mat", "default"), r, args::f(a, "r_top", r), args::pos(a, "h", 1.0)?, args::u(a, "segs", 32), (args::b(a, "caps", true), args::b(a, "caps", true)));
        add(ctx, a, m)
    })
    .arg("id", "string", "物体名(已有就接进去)")
    .opt("r", "number", "0.5", "底半径(米)")
    .opt("r_top", "number", "同 r", "顶半径;0 = 圆锥")
    .opt("h", "number", "1", "高(米)")
    .opt("segs", "number", "32", "一圈几段")
    .opt("caps", "boolean", "true", "封不封两头"))
    .example(r#"{"id": "post", "r": 0.1, "h": 2, "at": [0, 1, 0]}"#);

    placed(reg.command("mesh.capsule", "胶囊(轴沿 y)", |ctx, a| {
        let m = prims::capsule(args::s(a, "mat", "default"), args::pos(a, "r", 0.25)?, args::pos(a, "h", 1.0)?, args::u(a, "segs", 24), args::u(a, "rings", 8));
        add(ctx, a, m)
    })
    .arg("id", "string", "物体名(已有就接进去)")
    .opt("r", "number", "0.25", "半径(米)")
    .opt("h", "number", "1", "总高(含两头的半球,米)")
    .opt("segs", "number", "24", "一圈几段")
    .opt("rings", "number", "8", "每个半球几段"))
    .example(r#"{"id": "limb", "r": 0.08, "h": 0.5}"#);

    placed(reg.command("mesh.torus", "圆环(圈在 xz 平面里)", |ctx, a| {
        let m = prims::torus(args::s(a, "mat", "default"), args::pos(a, "r", 0.5)?, args::pos(a, "tube", 0.1)?, args::u(a, "segs", 48), args::u(a, "sides", 16));
        add(ctx, a, m)
    })
    .arg("id", "string", "物体名(已有就接进去)")
    .opt("r", "number", "0.5", "大圈半径(米)")
    .opt("tube", "number", "0.1", "管子半径(米)")
    .opt("segs", "number", "48", "大圈几段")
    .opt("sides", "number", "16", "管子一圈几段"))
    .example(r#"{"id": "ring", "r": 0.3, "tube": 0.02}"#);

    placed(reg.command("mesh.lathe", "旋转体:侧影绕 y 轴转一圈(瓶、罐、柱础、碗)。侧影从下往上画,前进方向的右手侧是外面", |ctx, a| {
        let m = sweep::lathe(args::s(a, "mat", "default"), &args::v2s(a, "profile", 2)?, args::u(a, "segs", 32), args::b(a, "caps", true), args::f(a, "crease", 40.0));
        add(ctx, a, m)
    })
    .arg("id", "string", "物体名(已有就接进去)")
    .arg("profile", "[number, number][]", "侧影:一串 [半径, 高](米)")
    .opt("segs", "number", "32", "一圈几段(给 4、6、8 就是棱柱)")
    .opt("caps", "boolean", "true", "两头不在轴上时封平盖")
    .opt("crease", "number", "40", "折角超过几度算硬边"))
    .example(r#"{"id": "vase", "profile": [[0, 0], [0.12, 0], [0.2, 0.15], [0.08, 0.4], [0.1, 0.45]], "caps": false}"#);

    placed(reg.command("mesh.sweep", "扫掠:一个截面沿路径走(管子、栏杆、把手、绳子、边框)。截面给 section(一串 [x, y],闭合的逆时针画)或 radius(圆)", |ctx, a| {
        let looped = args::b(a, "loop", false);
        let path = smooth_path(&args::v3s(a, "path", 2)?, args::u(a, "smooth", 0), looped);
        let section: Vec<V2> = if a["section"].is_array() {
            args::v2s(a, "section", 2)?
        } else {
            let (r, n) = (args::pos(a, "radius", 0.05)?, args::u(a, "sides", 12).max(3));
            (0..n).map(|i| {
                let t = 2.0 * fm::PIF * i as f32 / n as f32;
                [r * fm::cosf(t), r * fm::sinf(t)]
            }).collect()
        };
        let scales = args::floats(a, "scales");
        let o = Sweep { scales: &scales, twist_deg: args::f(a, "twist", 0.0), closed: args::b(a, "closed", true), looped, caps: args::b(a, "caps", true), up: args::v3(a, "up", Y)?, crease_deg: args::f(a, "crease", 40.0), miter: args::b(a, "miter", false) };
        let m = sweep::sweep(args::s(a, "mat", "default"), &path, &section, &o);
        add(ctx, a, m)
    })
    .arg("id", "string", "物体名(已有就接进去)")
    .arg("path", "[number, number, number][]", "路径上的点(米)")
    .opt("section", "[number, number][]", "圆", "截面:一串 [右, 上](米)")
    .opt("radius", "number", "0.05", "没给 section 时:圆截面的半径")
    .opt("sides", "number", "12", "圆截面分几段")
    .opt("smooth", "number", "0", "路径加密:每两个点之间插几个点(过各点的光滑曲线)")
    .opt("scales", "number[]", "都是 1", "路径上各点的截面放大倍数(个数和加密前的路径不一样时,按加密后的点数给)")
    .opt("twist", "number", "0", "从头到尾一共拧多少度")
    .opt("closed", "boolean", "true", "截面首尾相接")
    .opt("loop", "boolean", "false", "路径首尾相接(成圈)")
    .opt("miter", "boolean", "false", "拐角斜接:折线的拐角两边一样宽(门框、线脚、画框)")
    .opt("caps", "boolean", "true", "封两头")
    .opt("up", "[number, number, number]", "[0, 1, 0]", "截面的上大致朝哪")
    .opt("crease", "number", "40", "折角超过几度算硬边"))
    .example(r#"{"id": "handle", "path": [[0, 0, 0], [0, 0.1, 0.05], [0, 0.2, 0]], "radius": 0.01, "smooth": 6}"#);

    placed(reg.command("mesh.extrude", "平板挤出:xz 平面里的外形(可以带洞)从 y = 0 挤到 y = depth(牌匾、窗框、齿轮、墙)", |ctx, a| {
        let holes: Vec<Vec<V2>> = match a["holes"].as_array() {
            Some(list) => list.iter().enumerate().map(|(i, h)| args::v2s(&json!({"h": h}), "h", 3).map_err(|_| args::bad("holes", format!("hole {} needs at least 3 [x, z] points", i + 1), h))).collect::<Result<_, _>>()?,
            None => Vec::new(),
        };
        let (mat, outline, depth, bevel) = (args::s(a, "mat", "default"), args::v2s(a, "outline", 3)?, args::pos(a, "depth", 0.1)?, args::f(a, "bevel", 0.0));
        let m = if bevel > 0.0 { slab::slab(mat, &outline, &holes, depth, bevel, args::u(a, "segs", 2)) } else { sweep::extrude(mat, &outline, &holes, depth, args::f(a, "crease", 40.0)) };
        add(ctx, a, m)
    })
    .arg("id", "string", "物体名(已有就接进去)")
    .arg("outline", "[number, number][]", "外形:一串 [x, z](米),首尾自动相接")
    .opt("holes", "[number, number][][]", "无", "洞:每个洞一串 [x, z]")
    .opt("depth", "number", "0.1", "厚度(沿 y,米)")
    .opt("bevel", "number", "0", "棱倒圆多宽(米;放不下自动收小)")
    .opt("segs", "number", "2", "倒圆分几段")
    .opt("crease", "number", "40", "折角超过几度算硬边"))
    .example(r#"{"id": "frame", "outline": [[0, 0], [1, 0], [1, 1], [0, 1]], "holes": [[[0.1, 0.1], [0.9, 0.1], [0.9, 0.9], [0.1, 0.9]]], "depth": 0.05}"#);

    reg.command("mesh.even", "重算法线:平的大面自己说了算,窄倒角不把它带歪", |ctx, a| {
        engine_core_mesh::normals::even(&mut stage(ctx).obj_mut(args::s(a, "id", ""))?.mesh, args::f(a, "crease", 40.0));
        Ok(json!({}))
    })
    .open()
    .inner();

    placed(reg.command("mesh.kept", "把算好的面(snow、fill 的)放上工作台", |ctx, a| {
        let k = u128::from_str_radix(args::s(a, "key", ""), 16).unwrap_or(0);
        let mut m = (*crate::drift::FALLEN.get(k).ok_or_else(|| args::bad("key", "The corresponding faces have not been computed", &a["key"]))?).clone();
        let mat = args::s(a, "mat", "default").to_string();
        m.mats = vec![mat.clone()];
        match a["cut"].as_str().filter(|c| *c != mat) {
            Some(c) if m.tri_mat.contains(&1) => m.mats.push(c.to_string()),
            _ => m.tri_mat.fill(0),
        }
        add(ctx, a, m)
    })).inner().open();

    placed(reg.command("mesh.raw", "直接给顶点和三角形(别的程序算好的网格)。三角形按引擎的口径:正面是 cross(b − a, c − a) 指的那一侧(封闭的反了会自动翻过来);法线自动算", |ctx, a| {
        let pos = args::v3s(a, "pos", 3)?;
        let tris = args::floats(a, "tris");
        if tris.len() % 3 != 0 || tris.iter().any(|i| *i < 0.0 || *i as usize >= pos.len()) {
            return Err(args::bad("tris", format!("must hold vertex numbers in multiples of 3, each in 0 … {}", pos.len() - 1), &json!(tris.len())));
        }
        let uv = if a["uv"].is_array() { args::v2s(a, "uv", pos.len())? } else { vec![[0.0, 0.0]; pos.len()] };
        let col: Vec<[u8; 4]> = match a["color"].as_array() {
            None => vec![[255; 4]; pos.len()],
            Some(list) if list.len() == pos.len() => list
                .iter()
                .map(|c| c.as_array().filter(|c| c.len() == 4).and_then(|c| Some([0, 1, 2, 3].map(|k| c[k].as_u64().filter(|x| *x <= 255).map(|x| x as u8)))).and_then(|c| Some([c[0]?, c[1]?, c[2]?, c[3]?])))
                .collect::<Option<Vec<_>>>()
                .ok_or_else(|| args::bad("color", "needs [r, g, b, a] per vertex, integers in 0 … 255", &json!(list.len())))?,
            Some(list) => return Err(args::bad("color", format!("must have one entry per vertex ({})", pos.len()), &json!(list.len()))),
        };
        let mut m = Mesh::new();
        let mat = m.mat(args::s(a, "mat", "default"));
        for ((p, t), c) in pos.iter().zip(&uv).zip(&col) {
            m.push(*p, Y, *t, *c);
        }
        for t in tris.chunks_exact(3) {
            m.push_tri(t[0] as u32, t[1] as u32, t[2] as u32, mat);
        }
        crate::solid::outward(&mut m);
        for (name, list) in a["attrs"].as_object().into_iter().flatten() {
            let rows: Option<Vec<Vec<f32>>> = list.as_array().map(|l| l.iter().map(|r| r.as_array().map_or_else(|| r.as_f64().map(|x| vec![x as f32]), |r| r.iter().map(|x| x.as_f64().map(|x| x as f32)).collect())).collect::<Option<Vec<_>>>()).unwrap_or(None);
            let dim = rows.as_ref().and_then(|r| r.first()).map_or(0, Vec::len);
            let rows = rows.filter(|r| r.len() == pos.len() && (1..=4).contains(&dim) && r.iter().all(|x| x.len() == dim)).ok_or_else(|| args::bad("attrs", format!("{name} needs one entry per vertex ({}), each with the same 1 to 4 numbers", pos.len()), &json!(list.as_array().map(Vec::len))))?;
            m.attrs.push(engine_core_mesh::chan::Attr { name: if name.starts_with('_') { name.clone() } else { format!("_{name}") }, dim: dim as u8, dir: false, vals: rows.iter().map(|r| [0, 1, 2, 3].map(|k| r.get(k).copied().unwrap_or(0.0))).collect() });
        }
        if a["nrm"].is_array() {
            m.nrm = args::v3s(a, "nrm", pos.len())?.into_iter().take(pos.len()).map(|n| norm_or(n, Y)).collect();
        } else {
            engine_core_mesh::normals::auto(&mut m, args::f(a, "crease", 40.0));
        }
        add(ctx, a, m)
    })
    .arg("id", "string", "物体名(已有就接进去)")
    .arg("pos", "[number, number, number][]", "顶点位置(米)")
    .arg("tris", "number[]", "三角形:每 3 个顶点号一个")
    .opt("uv", "[number, number][]", "全 0", "每个顶点的 UV")
    .opt("nrm", "[number, number, number][]", "按折角自动算", "每个顶点的法线(给了就照用,不再自动算)")
    .opt("crease", "number", "40", "折角超过几度算硬边")
    .opt("color", "[number, number, number, number][]", "全白", "每个顶点的颜色 [r, g, b, a],0 … 255 的整数(GLB 的 COLOR_0;引擎里乘在底色上,风格也可以当数据读)")
    .opt("attrs", "Record<string, number[] | number[][]>", "无", "另外的顶点数据:{名字: 每个顶点一份(1 到 4 个数)},原样写进 GLB(名字前面加 _),比如风吹时摆多少"))
    .example(r#"{"id": "tri", "pos": [[0, 0, 0], [0, 1, 0], [1, 0, 0]], "tris": [0, 1, 2]}"#);
}
