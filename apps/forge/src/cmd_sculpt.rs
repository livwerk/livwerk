use crate::args;
use crate::cmd_form::curve;
use crate::rmesh;
use crate::sm::Sm;
use crate::stage::{Stage, stage};
use crate::stroke::{self, BRUSHES, Brush, Profile, Stamp, Stroke};
use crate::way::Hint;
use engine_api::{ApiError, Command, Registry, Value, json};
use engine_core_mesh::v::*;

const V3T: &str = "[number, number, number]";
const LIST: &str = "number | number[]";

fn view_ray(v: &Value) -> Result<Option<(V3, [usize; 2])>, ApiError> {
    Ok(match v {
        Value::Null => None,
        Value::String(s) => Some(match s.as_str() {
            "front" => ([0.0, 0.0, -1.0], [0, 1]),
            "back" => ([0.0, 0.0, 1.0], [0, 1]),
            "right" => ([-1.0, 0.0, 0.0], [2, 1]),
            "left" => ([1.0, 0.0, 0.0], [2, 1]),
            "top" => ([0.0, -1.0, 0.0], [0, 2]),
            "bottom" => ([0.0, 1.0, 0.0], [0, 2]),
            _ => return Err(args::bad("view", "must be front, back, left, right, top, bottom or a direction [x, y, z]", v)),
        }),
        _ => Some((norm_or(args::v3(&json!({"v": v}), "v", Z)?, Z), [0, 1])),
    })
}

fn points(a: &Value, ray: Option<(V3, [usize; 2])>) -> Result<Vec<V3>, ApiError> {
    let one = [a["at"].clone()];
    let list: &[Value] = if a["path"].is_array() { a["path"].as_array().map(|x| x.as_slice()).unwrap_or(&[]) } else { &one };
    let mut out = Vec::new();
    for p in list {
        let n: Vec<f32> = p.as_array().map(|l| l.iter().filter_map(|x| x.as_f64().map(|x| x as f32)).collect()).unwrap_or_default();
        out.push(match (n.len(), ray) {
            (3, _) => [n[0], n[1], n[2]],
            (2, Some((_, k))) => { let mut q = [0.0; 3]; (q[k[0]], q[k[1]]) = (n[0], n[1]); q }
            (2, None) => return Err(args::bad("path", "points with two numbers need view (the side to project from)", p)),
            _ => return Err(args::bad(if a["path"].is_array() { "path" } else { "at" }, "points must be [x, y, z], or [across, up] when view is given", p)),
        });
    }
    if out.is_empty() { Err(args::bad("path", "needs at least one point", &a["path"])) } else { Ok(out) }
}

fn profile(v: &Value) -> Result<Profile, ApiError> {
    Ok(match v {
        Value::Null => Profile::Smooth,
        Value::Array(_) => {
            let c = args::floats(&json!({"c": v}), "c");
            if c.len() < 2 { return Err(args::bad("profile", "as an array needs at least two numbers, center to edge", v)) }
            Profile::Curve(c)
        }
        _ => match v.as_str().unwrap_or("") {
            "smooth" => Profile::Smooth,
            "sharp" => Profile::Sharp,
            "round" => Profile::Round,
            "flat" => Profile::Flat,
            "linear" => Profile::Linear,
            _ => return Err(args::bad("profile", "must be smooth, sharp, round, flat, linear or a list of numbers", v)),
        },
    })
}

fn stroke_of(st: &Stage, a: &Value) -> Result<Stroke, ApiError> {
    let name = args::s(a, "brush", "draw");
    let brush = BRUSHES.iter().find(|b| b.0 == name).map(|b| b.1).ok_or_else(|| args::bad("brush", format!("must be {}", BRUSHES.iter().map(|b| b.0).collect::<Vec<_>>().join(", ")), &a["brush"]))?;
    let ray = view_ray(&a["view"])?;
    let raw = points(a, ray)?;
    let path = if args::b(a, "curve", true) && raw.len() > 2 { curve(&raw, args::b(a, "closed", false), 8) } else { raw };
    let mut r = args::floats(a, "r");
    if r.is_empty() {
        r = vec![0.05];
    }
    let big = r.iter().copied().fold(0f32, f32::max);
    if big <= 0.0 || r.iter().any(|x| !x.is_finite() || *x < 0.0) {
        return Err(args::bad("r", "must be positive (meters), or several values along the path", &a["r"]));
    }
    r.iter_mut().for_each(|x| *x = x.max(big * 0.02));
    let mut depth = args::floats(a, "depth");
    if depth.is_empty() {
        depth = vec![match brush { Brush::Draw | Brush::Inflate | Brush::Clay | Brush::Stamp | Brush::Noise => big * 0.3, Brush::Crease => -big * 0.3, _ => 0.0 }];
    }
    let mut mirror = Vec::new();
    for s in args::strs(a, "sym") {
        let k = ["x", "y", "z"].iter().position(|x| *x == s).ok_or_else(|| args::bad("sym", "must be x, y or z", &a["sym"]))?;
        let c = args::v3(a, "center", [0.0; 3])?[k];
        if path.iter().any(|p| (p[k] - c).abs() > big * 0.05) || args::v3(a, "move", [0.0; 3])?[k] != 0.0 {
            mirror.push((k, c));
        }
    }
    let stamp = if brush == Brush::Stamp {
        let t = args::s(a, "tex", "");
        let tex = st.texs.get(t).cloned().ok_or_else(|| args::bad("tex", "must be a texture (a height map from tex.load or tex.make): white raises, black lowers", &a["tex"]))?;
        let up = if a["up"].is_null() { None } else { Some(norm_or(args::v3(a, "up", Y)?, Y)) };
        Some(Stamp { aspect: tex.w as f32 / tex.h.max(1) as f32, tex, up, turn: args::f(a, "turn", 0.0), tile: args::b(a, "tile", false), mid: args::f(a, "mid", 0.0) })
    } else {
        None
    };
    let small = r.iter().copied().fold(f32::INFINITY, f32::min).max(big * 0.25);
    let detail = if a["detail"].is_number() { args::f(a, "detail", 0.0).max(0.0) } else { match brush { Brush::Smooth | Brush::Mask => 0.0, Brush::Stamp => big / 40.0, Brush::Crease | Brush::Pinch => small / 8.0, Brush::Grab => big / 6.0, _ => small / 5.0 } };
    Ok(Stroke {
        brush, path, r, depth, detail, stamp, mirror,
        strength: args::f(a, "strength", 1.0).clamp(0.0, 1.0),
        profile: if a["profile"].is_null() && brush == Brush::Crease { Profile::Sharp } else if a["profile"].is_null() && brush == Brush::Stamp { Profile::Flat } else { profile(&a["profile"])? },
        ray: ray.map(|r| r.0),
        snap: args::b(a, "snap", true),
        through: args::b(a, "through", false),
        mv: args::v3(a, "move", [0.0; 3])?,
        rot: args::v3(a, "rot", [0.0; 3])?,
        scale: args::f(a, "scale", 1.0),
        iters: args::u(a, "iters", 6).clamp(1, 200),
        freq: args::f(a, "freq", 4.0 / big),
        seed: args::u(a, "seed", 1),
        pinch: args::f(a, "pinch", 0.35).clamp(0.0, 1.0),
        value: args::f(a, "value", 1.0).clamp(0.0, 1.0),
        along: if a["dir"].is_null() { None } else { Some(norm_or(args::v3(a, "dir", Y)?, Y)) },
    })
}

fn run(st: &mut Stage, a: &Value) -> Result<Value, ApiError> {
    let id = args::s(a, "id", "").to_string();
    let mut list = Vec::new();
    match a["strokes"].as_array() {
        None => list.push(stroke_of(st, a)?),
        Some(l) => for (i, s) in l.iter().enumerate() {
            let mut m = a.clone();
            if let Some(o) = m.as_object_mut() {
                o.remove("strokes");
                s.as_object().ok_or_else(|| args::bad("strokes", "needs an object for each stroke", s))?.iter().for_each(|(k, v)| drop(o.insert(k.clone(), v.clone())));
            }
            list.push(stroke_of(st, &m).map_err(|e| e.with("stroke", i))?);
        },
    }
    let ob = st.obj_mut(&id)?;
    let mut m = Sm::new(&ob.mesh, ob.xf);
    if m.tris.is_empty() {
        return Err(ApiError::bad_args(format!("Object {id} has no triangles")));
    }
    let limit = m.pos.len().max(args::u(a, "max_tris", 4_000_000) as usize / 2);
    let mut soup: Vec<[V3; 3]> = m.tris.iter().map(|t| t.map(|v| m.pos[v as usize])).collect();
    let mut bvh = crate::ray::Bvh::build(&soup);
    let (lo, hi) = m.pos.iter().fold((m.pos[0], m.pos[0]), |(l, h), p| (vmin(l, *p), vmax(h, *p)));
    let diag = dist(lo, hi);
    let every = if soup.len() > 300_000 { 40 } else { 12 };
    let (mut touched, mut empty) = (0, Vec::new());
    let once = args::b(a, "together", false);
    if once {
        if list.iter().any(|s| matches!(s.brush, Brush::Smooth | Brush::Mask)) {
            return Err(args::bad("together", "cannot be combined with smooth or mask strokes. Use a separate call", &a["together"]));
        }
        let c = stroke::together(&mut m, &list, &Hint { bvh: &bvh, diag }, limit, args::u(a, "melt", 1).min(50));
        touched = c.iter().sum();
        empty = c.iter().enumerate().filter(|(_, n)| **n == 0).map(|(i, _)| i).collect();
    }
    for (i, s) in list.iter().enumerate().filter(|_| !once) {
        if i > 0 && i % every == 0 {
            soup = m.tris.iter().map(|t| t.map(|v| m.pos[v as usize])).collect();
            bvh = crate::ray::Bvh::build(&soup);
        }
        let n = stroke::apply(&mut m, s, &Hint { bvh: &bvh, diag }, limit);
        touched += n;
        if n == 0 {
            empty.push(i);
        }
    }
    if m.pos.iter().flatten().any(|x| !x.is_finite()) {
        return Err(ApiError::new("internal", "Sculpting produced invalid numbers and was not applied").hint("Check r and depth for extreme values"));
    }
    ob.mesh = m.mesh(args::f(a, "crease", 60.0));
    ob.xf = Xf::ID;
    let mut out = crate::cmd_mesh::brief(&id, &ob.mesh);
    out["touched"] = json!(touched);
    if !empty.is_empty() {
        out["missed"] = json!(empty);
        out["warnings"] = json!([format!("{id}: strokes {empty:?} missed the surface (path too far away, or view points past it)")]);
    }
    if m.pos.len() >= limit {
        out["warnings"] = json!([format!("{id}: triangle limit reached, later strokes were not refined. Raise max_tris or use a coarser detail")]);
    }
    Ok(out)
}

fn stroke_args(c: &mut Command) {
    c.arg("id", "string", "物体")
        .opt("brush", "string", "\"draw\"", "draw 推出去(depth 负 = 压进去)、inflate 沿法线鼓、clay 堆泥、flatten 压平、scrape 只削高处、fill 只填低处、smooth 抹顺、pinch 收拢、crease 深沟(depth 正 = 棱)、grab 抓着挪(move / rot / scale)、stamp 盖印(tex 的明暗当高低)、noise 起伏、mask 画遮罩(value 1 = 之后的笔不动这里,0 = 擦掉)")
        .opt("path", "[number, number, number][] | [number, number][]", "用 at", "笔走过的点(世界坐标,米;自动连成光滑曲线、贴到最近的表面)。给了 view 就从那一面打到表面上,点可以只写两个数:front / back [x, y]、left / right [z, y]、top / bottom [x, z]")
        .opt("at", V3T, "无", "只点一下时的位置(同 path 的一个点)")
        .opt("view", "string | [number, number, number]", "贴最近的表面", "从哪一面打到表面上:front(从 +z 往里)/ back / right(从 +x)/ left / top / bottom,或打过去的方向")
        .opt("r", LIST, "0.05", "笔的半径(米);给几个数 = 从起点到终点渐变(两头收尖给 [0.002, 0.01, 0.002])")
        .opt("depth", LIST, "± 0.3 × r", "推出 / 压进多少米(正 = 出、负 = 进),也可以沿路渐变;flatten / scrape / fill 是平面再往外挪多少")
        .opt("strength", "number", "1", "smooth / flatten / scrape / fill / pinch / clay 的力度(0 … 1)")
        .opt("profile", "string | number[]", "\"smooth\"", "从中心到边缘怎么弱下去:smooth 圆顺、sharp 尖、round 半圆的脊、flat 平顶、linear,或一串数(中心 → 边缘)。crease 缺省 sharp,stamp 缺省 flat")
        .opt("detail", "number", "按 r", "笔下的三角形至少细到这么长(米),不够就地加密;0 = 不加密")
        .opt("sym", "string | string[]", "无", "对称:\"x\" = 关于 x = center[0] 的平面另一边也来一笔;可以给几个轴")
        .opt("center", V3T, "[0, 0, 0]", "对称平面过哪一点")
        .opt("curve", "boolean", "true", "path 连成光滑曲线;false = 折线")
        .opt("closed", "boolean", "false", "path 首尾相接")
        .opt("snap", "boolean", "true", "path 贴到表面上;false = 点就在给的位置(比如绕着轴心抓一大块)")
        .opt("through", "boolean", "false", "半径里隔着空的另一层表面也动(缺省只动和笔连着的那一片:雕上唇不碰下唇)")
        .opt("dir", V3T, "这一带的平均法线", "draw / clay / stamp 固定往这个方向推")
        .opt("move", V3T, "[0, 0, 0]", "grab:挪多少(米)")
        .opt("rot", V3T, "[0, 0, 0]", "grab:绕笔的中点转几度")
        .opt("scale", "number", "1", "grab:以笔的中点放大几倍")
        .opt("tex", "string", "无", "stamp:哪张贴图当高度(白高黑低,透明处不动)")
        .opt("up", V3T, "朝上", "stamp:图的上边朝哪")
        .opt("turn", "number", "0", "stamp:图再转几度")
        .opt("tile", "boolean", "false", "stamp:沿 path 一张接一张铺(卵箭纹、回纹、链条、缝线)")
        .opt("mid", "number", "0", "stamp:多亮算不动(0.5 = 灰的不动、白凸黑凹)")
        .opt("iters", "number", "6", "smooth 抹几遍")
        .opt("pinch", "number", "0.35", "crease 往沟里收多少(0 … 1)")
        .opt("freq", "number", "4 / r", "noise:每米几个起伏")
        .opt("seed", "number", "1", "noise 的种子")
        .opt("value", "number", "1", "mask:画成多少")
        .opt("strokes", "object[]", "无", "一次画很多笔:每笔一个对象,键同上,没写的用外面的;比一笔调一次快得多")
        .opt("together", "boolean", "false", "strokes 里的笔全都对着动笔之前的表面算、再一起生效(衣褶、发丝、羽毛、铠甲这种一排排挨着的:互相不打架、不断线;凸的取最高、凹的取最深)")
        .opt("melt", "number", "1", "together:完了抹几遍,让褶子之间融开")
        .opt("max_tris", "number", "4000000", "加密到这么多三角形就不再加")
        .opt("crease", "number", "60", "之后重算法线:折角超过几度算硬边")
        .ret("{id: string, verts: number, tris: number, size: [number, number, number], touched: number, missed?: number[], warnings?: string[]}")
        .example(r#"{"id": "head", "sym": "x", "strokes": [{"brush": "crease", "view": "front", "path": [[0.012, 0.09], [0.03, 0.094], [0.045, 0.088]], "r": [0.002, 0.005, 0.002], "depth": -0.002}, {"brush": "clay", "view": "front", "path": [[0.01, 0.112], [0.03, 0.118], [0.05, 0.11]], "r": 0.008, "depth": 0.004}]}"#);
}

pub fn register(reg: &mut Registry) {
    stroke_args(reg.command("sculpt.stroke", "雕一笔或很多笔:笔刷沿曲线走,贴着表面推、压、堆、抹、收、抓、盖印,笔下不够细就地加密。位置全用坐标说,对称、渐粗渐细都有。UV 会丢(雕完 uv.unwrap 再烘);高模的细节用 clean.simplify 减出低模,bake.textures 烘成法线贴图、bake.ao 烘遮蔽", |ctx, a| run(stage(ctx), a)));

    reg.command("sculpt.mask", "遮罩:哪里不让 sculpt.stroke / stone.weather 动(1 = 完全不动)。按选区设、清掉、反过来、抹软;随手画用 sculpt.stroke {brush: \"mask\"}", |ctx, a| {
        let st = stage(ctx);
        let id = args::s(a, "id", "").to_string();
        let sel = crate::sel::need(st, &id, a)?;
        let ob = st.obj_mut(&id)?;
        let w = sel.map(|s| s.weights(&ob.mesh));
        let v = args::f(a, "value", 1.0).clamp(0.0, 1.0);
        let k = match ob.mesh.attr(crate::sm::MASK) {
            Some(k) => k,
            None => {
                let n = ob.mesh.nv();
                ob.mesh.attrs.push(engine_core_mesh::chan::Attr { name: crate::sm::MASK.into(), dim: 1, dir: false, vals: vec![[0.0; 4]; n] });
                ob.mesh.attrs.len() - 1
            }
        };
        let vals = &mut ob.mesh.attrs[k].vals;
        match args::s(a, "op", "set") {
            "set" => vals.iter_mut().enumerate().for_each(|(i, x)| { let t = w.as_ref().map_or(1.0, |w| w[i]); x[0] += (v - x[0]) * t }),
            "invert" => vals.iter_mut().for_each(|x| x[0] = 1.0 - x[0]),
            "clear" => drop(ob.mesh.attrs.remove(k)),
            "blur" => {
                let mut m = Sm::new(&ob.mesh, Xf::ID);
                for _ in 0..args::u(a, "iters", 5).min(200) {
                    let (mut s, mut n) = (vec![0f32; m.pos.len()], vec![0f32; m.pos.len()]);
                    m.tris.iter().for_each(|t| (0..3).for_each(|k| { let (x, y) = (t[k] as usize, t[(k + 1) % 3] as usize); s[x] += m.mask[y]; n[x] += 1.0 }));
                    m.mask.iter_mut().zip(s.iter().zip(&n)).filter(|(_, (_, n))| **n > 0.0).for_each(|(x, (s, n))| *x = 0.5 * *x + 0.5 * s / n);
                }
                ob.mesh = m.mesh(60.0);
            }
            _ => return Err(args::bad("op", "must be set, invert, clear or blur", &a["op"])),
        }
        let covered = ob.mesh.attr(crate::sm::MASK).map_or(0.0, |k| ob.mesh.attrs[k].vals.iter().filter(|x| x[0] > 0.5).count() as f32 / ob.mesh.nv().max(1) as f32);
        Ok(json!({"id": id, "masked": covered}))
    })
    .arg("id", "string", "物体")
    .opt("op", "string", "\"set\"", "set 设成 value、invert 反过来、clear 全清、blur 抹软")
    .opt("sel", crate::sel::TY, "全部", "set:只设选中的面(写法见 livwerk help mesh.select;soft 渐弱)")
    .opt("value", "number", "1", "set 成多少")
    .opt("iters", "number", "5", "blur 几遍")
    .ret("{id: string, masked: number}")
    .example(r#"{"id": "bust", "sel": {"y": [null, 0.1], "soft": 0.02}}"#);

    reg.command("sculpt.remesh", "重铺三角形:拉长的拆、挤在一起的并、换边、抹匀,再贴回原来的表面 —— 雕了很多笔之后三角形乱了就来一遍;平的地方可以稀、弯的地方密(min / error)。UV 会丢", |ctx, a| {
        let st = stage(ctx);
        let id = args::s(a, "id", "").to_string();
        let sel = crate::sel::need(st, &id, a)?;
        let ob = st.obj_mut(&id)?;
        let max = if a["size"].is_number() { args::pos(a, "size", 0.01)? } else { engine_core_base::fm::sqrtf(ob.mesh.area() as f32 / ob.mesh.nt().max(1) as f32 * 2.3) };
        let min = args::f(a, "min", max * if a["error"].is_number() { 0.2 } else { 1.0 }).clamp(max * 0.01, max);
        let o = rmesh::Opts { min, max, err: args::f(a, "error", 0.0).max(0.0), iters: args::u(a, "iters", 4).clamp(1, 20), crease: args::f(a, "crease", 50.0), limit: args::u(a, "max_tris", 4_000_000) as usize / 2 };
        let bvh = sel.map(|s| {
            let soup: Vec<[V3; 3]> = (0..ob.mesh.nt()).filter(|t| s.tris[*t]).map(|t| ob.mesh.tri_pos(t).map(|p| ob.xf.point(p))).collect();
            crate::ray::Bvh::build(&soup)
        });
        let mut m = Sm::new(&ob.mesh, ob.xf);
        match &bvh {
            None => rmesh::remesh(&mut m, &o, None),
            Some(b) => rmesh::remesh(&mut m, &o, Some(&|p| b.nearest(p, max * 0.1).is_some())),
        }
        ob.mesh = m.mesh(o.crease);
        ob.xf = Xf::ID;
        let mut out = crate::cmd_mesh::brief(&id, &ob.mesh);
        out["edge"] = json!([min, max]);
        out["solid"] = crate::cmd_mesh::solid(&ob.mesh);
        Ok(out)
    })
    .arg("id", "string", "物体")
    .opt("size", "number", "按现在的疏密", "边长多少米(给了 error 时是最稀处的)")
    .opt("error", "number", "0", "给了就按弯曲程度定疏密:弦和弧至多差多少米")
    .opt("min", "number", "size(给了 error 时 0.2 × size)", "最密处的边长")
    .opt("sel", crate::sel::TY, "全部", "只重铺选中的部分")
    .opt("crease", "number", "50", "折角超过几度的棱留住不动")
    .opt("iters", "number", "4", "做几遍")
    .opt("max_tris", "number", "4000000", "至多多少三角形")
    .ret("{id: string, verts: number, tris: number, size: [number, number, number], edge: [number, number], solid: {closed: boolean, volume: number | null}}")
    .example(r#"{"id": "head", "size": 0.004, "error": 0.0002}"#);
}
