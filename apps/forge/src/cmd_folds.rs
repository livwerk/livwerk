use crate::args;
use crate::folds::{Field, Opts, Style, apply};
use crate::sm::Sm;
use crate::stage::stage;
use engine_api::{Registry, Value, json};
use engine_core_mesh::v::*;

pub fn register(reg: &mut Registry) {
    reg.command("sculpt.folds", "顺着力线长出布褶(或者发丝、褶裥):给两条以上的 guides —— 每条从受力点(肩、腰带、胯、肘、膝)画到布垂下去的地方,排成一排;中间自动铺满自然的褶:脊窄谷宽、两侧不对称、有的分叉、有的并拢、有的半路消失,越靠近受力点挤得越密越浅。style: \"hair\" 出一丝丝的发流(头发、胡须、毛、流水),\"pleat\" 出整齐的百褶。网格不够密的地方自动加密", |ctx, a| {
        let st = stage(ctx);
        let id = args::s(a, "id", "").to_string();
        let list = a["guides"].as_array().filter(|l| l.len() >= 2).ok_or_else(|| args::bad("guides", "needs at least two lines, each a list of [x, y, z]", &a["guides"]))?;
        let mut raw = list.iter().map(|g| args::v3s(&json!({"guides": g}), "guides", 2)).collect::<Result<Vec<_>, _>>()?;
        for s in args::strs(a, "sym") {
            let k = ["x", "y", "z"].iter().position(|x| *x == s).ok_or_else(|| args::bad("sym", "must be x, y or z", &a["sym"]))?;
            let o: Vec<Vec<V3>> = raw.iter().map(|g| g.iter().map(|p| { let mut q = *p; q[k] = -q[k]; q }).collect()).collect();
            raw.push(Vec::new());
            raw.extend(o);
        }
        let ob = st.obj_mut(&id)?;
        let mut m = Sm::new(&ob.mesh, ob.xf);
        let soup: Vec<[V3; 3]> = m.tris.iter().map(|t| t.map(|v| m.pos[v as usize])).collect();
        let bvh = crate::ray::Bvh::build(&soup);
        let (lo, hi) = m.pos.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| (vmin(l, *p), vmax(h, *p)));
        let diag = dist(lo, hi);
        let style = match args::s(a, "style", "cloth") { "cloth" => Style::Cloth, "pleat" => Style::Pleat, "hair" => Style::Hair, _ => return Err(args::bad("style", "must be cloth, pleat or hair", &a["style"])) };
        let hair = style == Style::Hair;
        let closed = args::b(a, "closed", false);
        let (mut moved, mut width, mut full) = (0, 0.0f32, false);
        for part in raw.split(|g| g.is_empty()) {
            let f = Field::new(part, closed, args::f(a, "sag", 0.0), &bvh, &soup, diag);
            let across = f.gap * f.units();
            let count = if a["count"].is_number() { args::pos(a, "count", 8.0)? } else { (part.len() as f32 * if hair { 8.0 } else { 3.0 }).max(3.0) };
            width = across / count;
            let o = Opts {
                count, style, closed,
                depth: args::f(a, "depth", width * if hair { 0.22 } else { 0.42 }),
                irregular: args::f(a, "irregular", match style { Style::Cloth => 0.8, Style::Pleat => 0.0, Style::Hair => 0.5 }).clamp(0.0, 1.5),
                skew: args::f(a, "skew", match style { Style::Cloth => 0.45, Style::Pleat => 0.85, Style::Hair => 0.0 }).clamp(-0.95, 0.95),
                branch: args::f(a, "branch", if style == Style::Cloth { 0.45 } else { 0.0 }).clamp(0.0, 1.0),
                start: args::f(a, "start", if hair { 0.6 } else { 0.35 }).clamp(0.0, 1.5),
                end: args::f(a, "end", 0.0).clamp(0.0, 1.0),
                edge: args::f(a, "edge", width * if hair { 2.0 } else { 0.9 }).max(1e-6),
                steep: args::f(a, "sharp", 1.35).clamp(0.6, 3.0),
                detail: args::f(a, "detail", width / if hair { 18.0 } else { 14.0 }).max(diag * 1e-5),
                seed: args::u(a, "seed", 1).wrapping_mul(131),
                limit: m.pos.len().max(args::u(a, "max_tris", 3_000_000) as usize / 2),
                melt: args::u(a, "melt", if hair { 0 } else { 2 }).min(50),
            };
            moved += apply(&mut m, &f, &o);
            full |= m.pos.len() >= o.limit;
        }
        ob.mesh = m.mesh(args::f(a, "crease", 70.0));
        ob.xf = Xf::ID;
        let mut out = crate::cmd_mesh::brief(&id, &ob.mesh);
        out["moved_verts"] = json!(moved);
        out["fold_width"] = json!(width);
        let mut warn: Vec<Value> = Vec::new();
        if moved == 0 { warn.push(json!(format!("{id}: no surface near guides, nothing changed"))) }
        if full { warn.push(json!(format!("{id}: triangle limit reached, folds are incomplete. Raise max_tris or use a coarser detail"))) }
        if !warn.is_empty() { out["warnings"] = json!(warn) }
        Ok(out)
    })
    .arg("id", "string", "物体")
    .arg("guides", "[number, number, number][][]", "力线:每条从受力点往布垂下 / 拉过去的方向画(自动贴到最近的表面),从一侧到另一侧依次排;几条的起点挨在一起 = 从一点放射出来。2 … 10 条就够,褶子的条数用 count 定")
    .opt("count", "number", "每条 guide 约 3 道", "从第一条到最后一条之间一共几道褶(hair:几绺,每绺里还有细丝)")
    .opt("depth", "number", "褶宽的 0.42(hair 0.22)", "脊到谷多深(米;挤得密的地方自动变浅)")
    .opt("sag", "number", "0", "每条线中间往下坠多少米(两头吊着的布:胸前的 U 形褶、搭在两臂间的披巾)")
    .opt("closed", "boolean", "false", "最后一条接回第一条(绕一圈的裙子、袖口、柱子上的帷幔)")
    .opt("irregular", "number", "0.8", "疏密、深浅、起止有多不齐(0 = 一样齐)")
    .opt("skew", "number", "0.45", "往一侧倒多少(正 = 倒向后一条 guide;0 = 对称)")
    .opt("branch", "number", "0.45", "分叉、并拢的多少(0 … 1)")
    .opt("sharp", "number", "1.35", "脊的形状:小 = 尖窄,大(2 以上)= 圆钝")
    .opt("start", "number", "0.35", "起点处深浅是最深处的几成(受力点绷着,浅)")
    .opt("end", "number", "0", "末端收掉几成(1 = 到头完全抹平)")
    .opt("edge", "number", "0.9 个褶宽", "两侧和两头往外多远淡掉(米)")
    .opt("style", "string", "\"cloth\"", "cloth 布褶、pleat 百褶、hair 发丝")
    .opt("sym", "string", "无", "\"x\" = 左右各来一份")
    .opt("detail", "number", "褶宽的 1/14", "三角形最细到多长(米)")
    .opt("melt", "number", "2(hair 0)", "完了抹几遍")
    .opt("max_tris", "number", "3000000", "加密到这么多三角形就不再加")
    .opt("crease", "number", "70", "之后重算法线的硬边门槛")
    .opt("seed", "number", "1", "随机种子")
    .ret("{id: string, verts: number, tris: number, size: [number, number, number], moved_verts: number, fold_width: number, warnings?: string[]}")
    .example(r#"{"id": "skirt", "closed": true, "count": 26, "guides": [[[0, 1, 0.2], [0, 0, 0.45]], [[0.2, 1, 0], [0.45, 0, 0]], [[0, 1, -0.2], [0, 0, -0.45]], [[-0.2, 1, 0], [-0.45, 0, 0]]]}"#);
}
