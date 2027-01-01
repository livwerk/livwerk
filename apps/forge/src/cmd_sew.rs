use crate::args;
use crate::cmd_mesh::brief;
use crate::stage::{Obj, stage};
use engine_api::{ApiError, Registry, Value, json};
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, normals};

fn panels(a: &Value) -> Result<Vec<crate::sew::Panel>, ApiError> {
    let ps = a["panels"].as_array().filter(|p| p.len() >= 1).ok_or_else(|| args::bad("panels", "needs at least one panel", &a["panels"]))?;
    let pts = |v: &Value| -> Vec<V2> { v.as_array().map(|c| c.iter().filter_map(|q| Some([q[0].as_f64()? as f32, q[1].as_f64()? as f32])).collect()).unwrap_or_default() };
    ps.iter().enumerate().map(|(k, p)| {
        let name = p["name"].as_str().map_or(format!("p{k}"), str::to_string);
        let (mut corners, mut outline, mut cuts) = ([[0.0; 2]; 4], Vec::new(), Vec::new());
        if p["outline"].is_array() {
            outline = pts(&p["outline"]);
            if outline.len() < 3 {
                return Err(args::bad("panels", format!("outline of panel {k} needs at least three [x, y]"), p));
            }
            cuts = match p["cuts"].as_array() {
                Some(c) => c.iter().map(|x| x.as_u64().map(|x| x as usize)).collect::<Option<Vec<usize>>>().unwrap_or_default(),
                None => (0..outline.len()).collect(),
            };
            if cuts.len() < 2 || cuts.windows(2).any(|w| w[0] >= w[1]) || cuts.iter().any(|c| *c >= outline.len()) {
                return Err(args::bad("panels", format!("cuts of panel {k} must be at least two increasing outline point numbers: edge k runs from outline[cuts[k]] to outline[cuts[k + 1]]"), p));
            }
            if crate::sew_panel::area(&outline) > 0.0 {
                return Err(args::bad("panels", format!("outline of panel {k} is wound the wrong way: clockwise with y up, like corners"), p).hint("Reverse outline and adjust cuts"));
            }
        } else {
            let c = pts(&p["corners"]);
            if c.len() != 4 {
                return Err(args::bad("panels", format!("panel {k} needs corners (four [x, y] in meters: top left, top right, bottom right, bottom left) or outline"), p));
            }
            corners = [c[0], c[1], c[2], c[3]];
        }
        Ok(crate::sew::Panel { name, corners, outline, cuts, at: args::v3(p, "at", [0.0; 3])?, rot: args::v3(p, "rot", [0.0; 3])?, wrap: args::f(p, "wrap", 0.0).max(0.0), grade: grade(p)? })
    }).collect()
}

fn grade(p: &Value) -> Result<V2, ApiError> {
    let g = &p["grade"];
    match (g.as_f64(), g.as_array()) {
        (Some(x), _) if x > 0.0 => Ok([x as f32; 2]),
        (None, Some(a)) if a.len() == 2 && a.iter().all(|x| x.as_f64().is_some_and(|v| v > 0.0)) => Ok([a[0].as_f64().unwrap_or(1.0) as f32, a[1].as_f64().unwrap_or(1.0) as f32]),
        _ if g.is_null() => Ok([1.0, 1.0]),
        _ => Err(args::bad("panels", "grade must be positive or [across, down]", g)),
    }
}

fn seams(a: &Value, ps: &[crate::sew::Panel]) -> Result<Vec<(usize, usize, usize, usize)>, ApiError> {
    let idx = |v: &Value| -> Option<usize> { v.as_u64().map(|x| x as usize).or_else(|| v.as_str().and_then(|s| ps.iter().position(|p| p.name == s))).filter(|i| *i < ps.len()) };
    a["seams"].as_array().map(|s| s.as_slice()).unwrap_or(&[]).iter().map(|s| {
        let (pa, pb) = (idx(&s[0]), idx(&s[2]));
        let edge = |p: Option<usize>, v: &Value| p.and_then(|p| v.as_u64().map(|x| x as usize).filter(|x| *x < ps[p].sides()));
        match (pa, edge(pa, &s[1]), pb, edge(pb, &s[3])) {
            (Some(pa), Some(sa), Some(pb), Some(sb)) => Ok((pa, sa, pb, sb)),
            _ => Err(args::bad("seams", "entries must be [panel, edge, panel, edge]. Panels go by name or index; edges are 0 top, 1 right, 2 bottom, 3 left, or the segment number from cuts", s)),
        }
    }).collect()
}

fn sew(ctx: &mut engine_api::Ctx, a: &Value) -> Result<Value, ApiError> {
    let st = stage(ctx);
    let id = args::s(a, "id", "").to_string();
    let ps = panels(a)?;
    let ss = seams(a, &ps)?;
    let mut body: Vec<[V3; 3]> = Vec::new();
    for b in st.pick(&args::strs(a, "body")).ok().filter(|_| !args::strs(a, "body").is_empty()).unwrap_or_default() {
        let o = st.obj(&b)?;
        let mut m = o.mesh.clone();
        m.transform(o.xf);
        body.extend((0..m.nt()).map(|t| m.tri_pos(t)));
    }
    let o = crate::sew::Opts {
        edge: args::pos(a, "edge", 0.02)?,
        sew_steps: args::u(a, "sew_steps", 120).min(5000),
        drape_steps: args::u(a, "drape_steps", 200).min(5000),
        dt: args::pos(a, "dt", 1.0 / 60.0)?,
        iters: args::u(a, "iters", 10).clamp(1, 100),
        gravity: args::f(a, "gravity", 9.8),
        thickness: args::f(a, "thickness", 0.004).max(0.0),
        friction: args::f(a, "friction", 0.3).max(0.0),
        damping: args::f(a, "damping", 0.1).clamp(0.0, 1.0),
        bend: args::f(a, "bend", 0.1).clamp(0.0, 1.0),
        passes: args::u(a, "passes", 4).clamp(1, 50),
    };
    let (w, h) = ps.iter().fold((0f32, 0f32), |(w, h), p| {
        let b = p.bounds();
        (w + b.1 - b.0 + 0.05, h.max(b.3 - b.2))
    });
    let uv_scale = if a["uv_scale"].is_number() { args::pos(a, "uv_scale", 1.0)? } else { 1.0 / w.max(h).max(1e-6) };
    let out = crate::sew::sew(&ps, &ss, &body, &o, uv_scale).map_err(ApiError::bad_args)?;
    let mut m = Mesh::new();
    let mat = m.mat(args::s(a, "mat", &id));
    for (p, t) in out.pos.iter().zip(&out.uv) {
        m.push(*p, Y, *t, [255; 4]);
    }
    let bvh = (!body.is_empty()).then(|| crate::ray::Bvh::build(&body));
    let vote: f32 = out.tris.iter().map(|t| {
        let p = t.map(|i| out.pos[i as usize]);
        let (n, c) = (cross(sub(p[1], p[0]), sub(p[2], p[0])), mul(add(add(p[0], p[1]), p[2]), 1.0 / 3.0));
        bvh.as_ref().and_then(|b| b.nearest(c, 1.0)).map_or(0.0, |(_, q, _)| dot(n, sub(c, q)).signum() * len(n))
    }).sum();
    let flip = vote < 0.0;
    for t in &out.tris {
        if flip { m.push_tri(t[0], t[2], t[1], mat) } else { m.push_tri(t[0], t[1], t[2], mat) }
    }
    normals::auto(&mut m, 180.0);
    st.mats.entry(m.mats[mat as usize].clone()).or_insert_with(|| crate::stage::Mat { two_sided: true, ..Default::default() });
    let b = brief(&id, &m);
    st.objs.insert(id.clone(), Obj::new(m));
    Ok(json!({"id": id, "object": b, "panels": ps.len(), "grids": out.grid, "sewn": out.sewn, "seam_gap_mm": out.seam_gap * 1000.0, "stretch_max": out.stretch, "stretch_p99": out.stretch_p99, "stretch_max_at_y": out.stretch_y, "squash_max": out.squash, "inside": out.inside, "speed": out.speed, "uv_scale": uv_scale, "flipped": flip}))
}

pub fn register(reg: &mut Registry) {
    reg.command("garment.sew", "按版片缝一件衣服:平面版片(米)摆到身体周围(at / rot,wrap = 弯成多大半径的弧),照 seams 缝上,再在重力下落到 body 上。UV = 版片坐标。结果可以再 rig.copy / shapekey.copy 跟着身体动。格子越密、子步越少布越软:1.5 厘米的格子裙子会滑下去,缺省 2 厘米是试过的", |ctx, a| sew(ctx, a))
        .arg("id", "string", "结果的物体名")
        .arg("panels", "{name?: string, corners?: [[x, y] ×4](左上、右上、右下、左下,米), outline?: [x, y][], cuts?: number[], at?: [x,y,z], rot?: [x,y,z], wrap?: number, grade?: number | [number, number]}[]", "版片:四边形给 corners;曲线外形给 outline,一圈点(y 朝上时顺时针),cuts = 分边的点号(边 k 从 outline[cuts[k]] 到 outline[cuts[k + 1]];不给 = 每段一条边)。grade = 放码:版片坐标乘它,网格和 UV 照原版片")
        .opt("seams", "[片, 边, 片, 边][]", "[]", "缝哪几对边(片 = 名字或序号;四边形的边 0 上 / 1 右 / 2 下 / 3 左,任意外形的边是 cuts 分出来的第几段;一边第 k 个点缝另一边倒数第 k 个;同一片的两条边也能缝,袖子缝成筒)")
        .opt("body", "string[]", "[]", "身体(碰撞体)")
        .opt("edge", "number", "0.02", "格子边长(米)")
        .opt("sew_steps", "number", "120", "缝的步数")
        .opt("drape_steps", "number", "200", "落定的步数")
        .opt("dt", "number", "1/60", "一步多少秒")
        .opt("iters", "number", "10", "每步拆几个子步")
        .opt("gravity", "number", "9.8", "重力")
        .opt("thickness", "number", "0.004", "离身体留多远(米)")
        .opt("friction", "number", "0.3", "和身体的摩擦")
        .opt("damping", "number", "0.1", "阻尼(太小了缝线收紧时会抖起来落不定)")
        .opt("bend", "number", "0.1", "抗弯(0 … 1;按版片上隔一条边的两点保距,太大了布绕不成筒、处处拉长)")
        .opt("passes", "number", "4", "每个子步把拉伸、抗弯解几遍(多 = 布更不容易拉长,慢)")
        .opt("mat", "string", "id", "材质名")
        .opt("uv_scale", "number", "排开后缩进 0 … 1", "1 米版片 = 多少 UV")
        .ret("{id, object, panels, grids, sewn, seam_gap_mm, stretch_max, squash_max, inside, speed, uv_scale}")
        .example(r#"{"id": "skirt", "body": ["mannequin"], "panels": [{"name": "front", "corners": [[-0.22, 0], [0.22, 0], [0.3, -0.45], [-0.3, -0.45]], "at": [0, 1.05, 0.25], "wrap": 0.3}], "seams": []}"#);
}
