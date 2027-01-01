use crate::args;
use crate::cmd_mesh::{add, brief, placed, solid};
use crate::stage::stage;
use engine_api::{ApiError, Registry, Value, json};
use engine_core_mesh::check::check;
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, normals};

const SEL: (&str, &str, &str) = (crate::sel::TY, "无", crate::sel::DOC);

pub fn register(reg: &mut Registry) {
    reg.command("mesh.check", "体检:开口、重叠的面、翻面、法线朝里、UV 退化、权重不归一,用数说;problems 里每条带原因和改法。strict 为真时有毛病就算失败。solid 为真时按实体查:UV、权重不算毛病,另查自交(不相邻的三角形互相穿过:倒角、加厚戳出来的尖刺,拼在一起没做布尔的零件)", |ctx, a| {
        let st = stage(ctx);
        let ids = st.pick(&args::strs(a, "ids"))?;
        let tol = args::f(a, "tol", 1e-5);
        let as_solid = args::b(a, "solid", false);
        let selfhit = args::b(a, "selfhit", as_solid);
        let limit = args::u(a, "limit", 300_000) as usize;
        let (mut out, mut bad) = (Vec::new(), Vec::new());
        for id in &ids {
            let m = &st.objs[id].mesh;
            let mut r = check(m, tol);
            if as_solid {
                r.uv_degenerate = 0;
                r.bad_weights = 0;
            }
            let mut problems = r.problems();
            let hits = if selfhit { crate::selfhit::selfhits(m, limit, 5) } else { None };
            if let Some((n, at)) = &hits
                && *n > 0
            {
                problems.push(format!("{n} intersecting triangle pairs: check for spikes from beveling or thickening sharp corners, or overlapping parts (merge with mesh.boolean). First locations: {}", json!(at)));
            }
            if !problems.is_empty() {
                bad.push(json!({"id": id, "problems": problems}));
            }
            let mut o = json!({"id": id, "verts": r.verts, "tris": r.tris, "positions": r.positions, "parts": r.components, "size": sub(r.max, r.min), "min": r.min, "max": r.max,
                "area": r.area, "volume": if r.closed() { json!(r.volume) } else { Value::Null }, "closed": r.closed(), "open_edges": r.boundary_edges,
                "nonmanifold_edges": r.nonmanifold_edges, "flipped_edges": r.flipped_edges, "bad_normals": r.bad_normals, "degenerate": r.degenerate, "uv": [r.uv_min, r.uv_max], "problems": problems});
            if selfhit {
                o["self_intersections"] = hits.map_or(Value::Null, |h| json!(h.0));
            }
            out.push(o);
        }
        if args::b(a, "strict", false) && !bad.is_empty() {
            return Err(ApiError::new("check_failed", format!("{} objects failed inspection", bad.len())).with("bad", bad).hint("See each problem for the suggested fix"));
        }
        Ok(json!({"objects": out, "ok": bad.is_empty()}))
    })
    .opt("ids", "string | string[]", "全部", "查哪些物体")
    .opt("tol", "number", "0.00001", "相距多近算同一个位置(米)")
    .opt("strict", "boolean", "false", "有毛病就算命令失败(退出码 3)")
    .opt("solid", "boolean", "false", "按实体查:UV、权重不算毛病,查自交")
    .opt("selfhit", "boolean", "同 solid", "查自交(三角形多的慢:包围盒树,十万个三角形约一秒)")
    .opt("limit", "number", "300000", "三角形多于这么多不查自交(self_intersections 给 null)")
    .ret("{ok: boolean, objects: {id: string, verts: number, tris: number, closed: boolean, volume: number | null, self_intersections?: number | null, problems: string[]}[]}")
    .readonly()
    .example(r#"{"ids": "vase", "strict": true, "solid": true}"#);

    reg.command("print.check", "3D 打印前查壁厚:表面上均匀撒 samples 个点,沿法线往里打光线,到对面的距离 = 那里的壁厚;比 min_wall 薄的占几成、最薄的几处在哪。另给打印口径(右手系、Z 朝上、毫米)的尺寸和体积。strict 为真时有太薄的就算失败", |ctx, a| {
        let st = stage(ctx);
        let ids = st.pick(&args::strs(a, "ids"))?;
        let min_wall = args::pos(a, "min_wall", 0.0008)?;
        let samples = args::u(a, "samples", 20000).clamp(100, 1_000_000) as usize;
        let mut shrink = 1.0f32;
        let mut out = Vec::new();
        let mut thin_ids = Vec::new();
        let mut parts = crate::print::parts(st, &ids);
        if let Some(mm) = a["fit"].as_f64().filter(|x| *x > 0.0) {
            let (lo, hi) = parts.iter().flat_map(|p| p.tris.iter().flatten()).fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| (vmin(l, *p), vmax(h, *p)));
            let e = sub(hi, lo);
            let k = mm as f32 / 1000.0 / e[0].max(e[1]).max(e[2]).max(1e-9);
            parts.iter_mut().flat_map(|p| p.tris.iter_mut().flatten()).for_each(|p| *p = mul(*p, k));
            shrink = k;
        }
        for p in parts {
            let r = check(&st.objs[&p.name].mesh, 1e-5);
            let w = crate::print::wall(&p.tris, min_wall, samples)?;
            let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
            for q in p.tris.iter().flatten() {
                let s = [-q[0] * 1000.0, -q[2] * 1000.0, q[1] * 1000.0];
                (lo, hi) = (vmin(lo, s), vmax(hi, s));
            }
            if w.thin_share > 0.0 {
                thin_ids.push(p.name.clone());
            }
            out.push(json!({"id": p.name, "closed": r.closed(), "nonmanifold_edges": r.nonmanifold_edges, "size_mm": sub(hi, lo), "volume_cm3": if r.closed() { json!(r.volume * 1e6 * (shrink * shrink * shrink) as f64) } else { Value::Null },
                "wall_mm": {"min": w.min * 1000.0, "p5": w.p5 * 1000.0, "median": w.median * 1000.0}, "thin_share": w.thin_share, "no_hit": w.no_hit,
                "thinnest": w.worst.iter().map(|(p, t)| json!({"at": p, "mm": t * 1000.0})).collect::<Vec<_>>()}));
        }
        if args::b(a, "strict", false) && !thin_ids.is_empty() {
            return Err(ApiError::new("check_failed", format!("{} objects have walls thinner than {} mm", thin_ids.len(), min_wall * 1000.0)).with("ids", json!(thin_ids)).with("objects", json!(out)).hint("See thinnest for locations in engine coordinates (meters). Thicken those areas or increase mesh.shell thickness"));
        }
        Ok(json!({"objects": out, "ok": thin_ids.is_empty()}))
    })
    .opt("ids", "string | string[]", "全部", "查哪些物体")
    .opt("fit", "number", "原大", "按缩放到最长边多少毫米来查(和 file.save 的 fit 一样)")
    .opt("min_wall", "number", "0.0008", "最薄能打多薄(米;FDM 一般 0.8 毫米,光固化 0.3 毫米)")
    .opt("samples", "number", "20000", "撒多少个点")
    .opt("strict", "boolean", "false", "有比 min_wall 薄的就算失败(退出码 3)")
    .ret("{ok: boolean, objects: {id: string, closed: boolean, size_mm: [number, number, number], volume_cm3: number | null, wall_mm: {min: number, p5: number, median: number}, thin_share: number, thinnest: {at: [number, number, number], mm: number}[]}[]}")
    .readonly()
    .example(r#"{"ids": "bracket", "min_wall": 0.0008, "strict": true}"#);

    reg.command("mesh.shell", "抽壳:实体掏空成 thickness 厚的壳,往里长(外形不变),墙处处等厚(离每个面都正好 thickness,尖角、倒过角的地方不变薄);sel 选中的面先删掉当开口(顶上开口:{facing: {dir: [0, 1, 0], deg: 10}})", |ctx, a| {
        let t = args::pos(a, "thickness", 0.01)?;
        let id = args::s(a, "id", "").to_string();
        let st = stage(ctx);
        let sel = crate::sel::need(st, &id, a)?;
        let ob = st.obj_mut(&id)?;
        let mut opened = 0;
        if let Some(s) = sel {
            let before = ob.mesh.nt();
            ob.mesh.keep_tris(&s.tris.iter().map(|x| !x).collect::<Vec<_>>());
            opened = before - ob.mesh.nt();
        }
        crate::shell::solidify(&mut ob.mesh, t, args::f(a, "crease", 40.0));
        let mut r = brief(&id, &ob.mesh);
        r["opened_tris"] = json!(opened);
        r["solid"] = solid(&ob.mesh);
        Ok(r)
    })
    .arg("id", "string", "物体(封闭的实体)")
    .opt("thickness", "number", "0.01", "壁厚(米)")
    .opt("sel", SEL.0, SEL.1, "开口:这些面删掉(写法见 livwerk help mesh.select);不给 = 不开口(里面是封闭的空腔)")
    .opt("crease", "number", "40", "折角超过几度算硬边")
    .ret("{id: string, verts: number, tris: number, size: [number, number, number], opened_tris: number, solid: {closed: boolean, volume: number | null}}")
    .example(r#"{"id": "case", "thickness": 0.15, "sel": {"facing": {"dir": [0, 1, 0], "deg": 10}}}"#);

    reg.command("mesh.weld", "焊点 + 修:按位置并点(tol)、面积为零的三角形翻边、三个以上的面共用的边配对拆开、拆开留下的细缝补上(和 clean.auto 修网格那一步同一份,manifold.rs)。结果只留位置和第一个材质(UV 丢掉,要贴图再 uv.unwrap;法线按 crease 重算)", |ctx, a| {
        let id = args::s(a, "id", "").to_string();
        let ob = stage(ctx).obj_mut(&id)?;
        let (mut pos, mut tris) = crate::unwrap::to_positions(&ob.mesh, args::f(a, "tol", 0.0));
        crate::manifold::weld_exact(&mut pos, &mut tris);
        let (flips, split, left) = crate::manifold::repair(&mut pos, &mut tris);
        let slits = crate::manifold::close(&mut tris, 64);
        let mut m = Mesh::new();
        let mat = m.mat(ob.mesh.mats.first().map_or("", |s| s.as_str()));
        for p in &pos {
            m.push(*p, [0.0, 1.0, 0.0], [0.0, 0.0], [255; 4]);
        }
        for t in &tris {
            m.push_tri(t[0], t[1], t[2], mat);
        }
        normals::auto(&mut m, args::f(a, "crease", 40.0));
        ob.mesh = m;
        let mut r = brief(&id, &ob.mesh);
        r["repair"] = json!({"flipped_edges": flips, "split_edges": split, "nonmanifold_left": left, "closed_slits": slits});
        r["solid"] = solid(&ob.mesh);
        Ok(r)
    })
    .arg("id", "string", "物体")
    .opt("tol", "number", "0", "相距多近算同一个位置(米;0 = 完全相同才并)")
    .opt("crease", "number", "40", "折角超过几度算硬边")
    .ret("{id: string, verts: number, tris: number, repair: {}, solid: {closed: boolean, volume: number | null}}")
    .example(r#"{"id": "part"}"#);

    placed(reg.command("mesh.thread", "螺纹杆(外螺纹,沿 y 轴从 y = 0 到 length):ISO 公制牙形(60°、牙顶平 P/8、牙底平 P/4),直接造成封闭的实体(不靠布尔)。螺栓 = 它和六角头 mesh.boolean 并;螺母 = 六角柱减去它(r 放大一点留间隙)", |ctx, a| {
        let pitch = args::pos(a, "pitch", 0.0015)?;
        let o = crate::thread::Opts {
            r: args::pos(a, "r", 0.005)?,
            pitch,
            length: args::pos(a, "length", 0.03)?,
            depth: args::pos(a, "depth", 0.61343 * pitch)?,
            segs: args::u(a, "segs", 48).clamp(8, 512),
            res: args::u(a, "res", 16).clamp(4, 128),
            left: args::b(a, "left", false),
        };
        if o.depth >= o.r {
            return Err(args::bad("depth", "thread height must be less than the major radius", &a["depth"]));
        }
        if (o.length / o.pitch) as f64 * o.res as f64 * o.segs as f64 > 4e6 {
            return Err(ApiError::new("too_big", "Thread grid exceeds four million cells").hint("Reduce res, segs or length"));
        }
        let m = crate::thread::thread(args::s(a, "mat", "default"), &o);
        let mut r = add(ctx, a, m)?;
        let id = args::s(a, "id", "");
        r["solid"] = solid(&stage(ctx).obj(id)?.mesh);
        Ok(r)
    })
    .arg("id", "string", "物体名(已有就接进去)")
    .opt("r", "number", "0.005", "大径的半径(米;M10 = 0.005)")
    .opt("pitch", "number", "0.0015", "螺距(米;M10 粗牙 = 0.0015)")
    .opt("length", "number", "0.03", "长度(米)")
    .opt("depth", "number", "0.61343 × pitch", "牙高(米)")
    .opt("segs", "number", "48", "一圈几列")
    .opt("res", "number", "16", "每个螺距几行(牙形折角的精度 = 螺距 / res)")
    .opt("left", "boolean", "false", "左旋"))
    .ret("{id: string, added: {verts: number, tris: number}, verts: number, tris: number, size: [number, number, number], solid: {closed: boolean, volume: number | null}}")
    .example(r#"{"id": "bolt", "r": 0.005, "pitch": 0.0015, "length": 0.03, "at": [0, 0.008, 0]}"#);

    placed(reg.command("mesh.text", "立体字:字形轮廓挤出成封闭的实体。字在 xy 平面里,正面在 z = 0 朝 +z(livwerk 的 front 机位看是正的)、往 −z 挤 depth;基线 y = 0,多行(\\n)往下排。缺省字体是内置的 DejaVu Sans 子集(只有 ASCII);中文给 font(TrueType,比如仓库的 fonts/cjk-common.ttf)", |ctx, a| {
        let text = args::s(a, "text", "");
        if text.trim().is_empty() {
            return Err(args::bad("text", "must not be empty", &a["text"]));
        }
        let extra = match a["font"].as_str() {
            Some(p) => Some(std::fs::read(p).map_err(|e| ApiError::new("io", format!("Cannot read font {p}: {e}")))?),
            None => None,
        };
        let mut fonts = Vec::new();
        if let Some(b) = &extra {
            fonts.push(crate::ttf::Font::parse(b).map_err(|e| args::bad("font", e, &a["font"]))?);
        }
        fonts.push(crate::ttf::Font::parse(engine_assets::font::FALLBACK).map_err(|e| ApiError::new("internal", e))?);
        let align = match &a["align"] {
            Value::String(s) if s == "center" => 0.5,
            Value::String(s) if s == "right" => 1.0,
            Value::Number(n) => n.as_f64().unwrap_or(0.0) as f32,
            _ => 0.0,
        };
        let o = crate::text3d::Opts { size: args::pos(a, "size", 0.1)?, depth: args::pos(a, "depth", 0.02)?, line: args::f(a, "line", 1.25), spacing: args::f(a, "spacing", 0.0), align, steps: args::u(a, "steps", 6).clamp(1, 32) };
        let (polys, missing) = crate::text3d::layout(&fonts, text, &o);
        if polys.is_empty() {
            return Err(ApiError::bad_args(format!("No glyphs rendered for “{text}”. The default font lacks these characters. Specify a TrueType font with font: \"font.ttf\"")).with("missing", json!(missing)));
        }
        let m = crate::text3d::solid(args::s(a, "mat", "default"), &polys, o.depth);
        let mut r = add(ctx, a, m)?;
        let id = args::s(a, "id", "");
        r["missing"] = json!(missing);
        r["solid"] = solid(&stage(ctx).obj(id)?.mesh);
        Ok(r)
    })
    .arg("id", "string", "物体名(已有就接进去)")
    .arg("text", "string", "字(\\n 换行)")
    .opt("size", "number", "0.1", "字号(米,一个 em 的高)")
    .opt("depth", "number", "0.02", "厚度(米)")
    .opt("font", "string", "内置(ASCII)", "TrueType 字体文件(.ttf,glyf 轮廓);找不到的字回到内置的")
    .opt("align", "number | \"left\" | \"center\" | \"right\"", "0", "对齐:0 左、0.5 中、1 右(按每行的宽)")
    .opt("line", "number", "1.25", "行距(字号的倍数)")
    .opt("spacing", "number", "0", "字距(字号的倍数)")
    .opt("steps", "number", "6", "曲线每段展成几截"))
    .ret("{id: string, added: {verts: number, tris: number}, verts: number, tris: number, size: [number, number, number], missing: string[], solid: {closed: boolean, volume: number | null}}")
    .example(r#"{"id": "sign", "text": "LIVWERK", "size": 0.2, "depth": 0.03, "align": "center"}"#);
}
