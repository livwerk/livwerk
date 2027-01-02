use crate::args;
use crate::cmd_mesh::brief;
use crate::scene::RScene;
use crate::stage::{Alpha, Mat, Obj, Stage, stage};
use crate::{bake, measure, simplify, unwrap, visible};
use engine_api::{Registry, Value, json};
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, check, topo};
use std::collections::BTreeMap;
use std::time::Instant;

fn diag(m: &Mesh) -> f32 {
    let (lo, hi) = m.bounds();
    len(sub(hi, lo))
}

fn outer(pos: &[V3], tris: &mut Vec<[u32; 3]>, o: &visible::Opts) -> f32 {
    let vis = visible::visible(pos, tris, o);
    let hidden = vis.iter().filter(|v| !**v).count() as f32 / tris.len().max(1) as f32;
    if hidden < 0.1 {
        return 0.0;
    }
    let mut k = 0;
    tris.retain(|_| {
        k += 1;
        vis[k - 1]
    });
    hidden
}

fn parts(pos: &[V3], tris: &mut Vec<[u32; 3]>, min: f32) -> (usize, usize) {
    let idx: Vec<u32> = tris.iter().flatten().copied().collect();
    let class: Vec<u32> = (0..pos.len() as u32).collect();
    let (comp, n) = topo::components(&idx, &class, pos.len());
    let (mut lo, mut hi) = (vec![[f32::INFINITY; 3]; n], vec![[f32::NEG_INFINITY; 3]; n]);
    for (t, tri) in tris.iter().enumerate() {
        for v in tri {
            lo[comp[t] as usize] = vmin(lo[comp[t] as usize], pos[*v as usize]);
            hi[comp[t] as usize] = vmax(hi[comp[t] as usize], pos[*v as usize]);
        }
    }
    let (all_lo, all_hi) = pos.iter().fold(([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]), |(l, h), p| (vmin(l, *p), vmax(h, *p)));
    let limit = len(sub(all_hi, all_lo)) * min;
    let drop: Vec<bool> = (0..n).map(|c| len(sub(hi[c], lo[c])) < limit).collect();
    let before = tris.len();
    let mut k = 0;
    tris.retain(|_| {
        k += 1;
        !drop[comp[k - 1] as usize]
    });
    (drop.iter().filter(|d| **d).count(), before - tris.len())
}

fn soup(m: &Mesh) -> Vec<[V3; 3]> {
    (0..m.nt()).map(|t| m.tri_pos(t)).collect()
}

pub(crate) fn closed(m: &Mesh) -> bool {
    check(m, 1e-6).closed()
}

pub(crate) fn attach(st: &mut Stage, id: &str, from_mat: &Mat, b: bake::Baked, closed: bool) {
    let name = |k: &str| format!("{id}.{k}");
    let mut m = Mat { base: [1.0; 4], base_tex: Some(name("base")), normal_tex: Some(name("normal")), alpha: Alpha::Opaque, two_sided: from_mat.two_sided && !closed, recipe: None, ..from_mat.clone() };
    m.data_tex = None;
    m.put("surf.normal", 1.0);
    m.params.retain(|k, _| !k.starts_with("pat") && !k.starts_with("stock."));
    st.texs.insert(name("base"), std::sync::Arc::new(b.base));
    st.texs.insert(name("normal"), std::sync::Arc::new(b.normal));
    if let Some(d) = b.data {
        m.put("surf.rough_map", 1.0);
        m.put("surf.metal", 1.0);
        m.data_tex = Some(name("data"));
        st.texs.insert(name("data"), std::sync::Arc::new(d));
    }
    m.params.remove("surf.emit_rgb");
    m.params.remove("surf.emit");
    m.emit_tex = None;
    st.mats.insert(id.to_string(), m);
}

pub fn register(reg: &mut Registry) {
    reg.command("clean.outer", "去掉从外面看不见的三角形(图生 3D 的模型多是双层壳:外层下面几毫米还有一层内层)。UV 和法线不动", |ctx, a| {
        let o = visible::Opts { res: args::u(a, "res", 512).clamp(64, 2048), ring: args::u(a, "ring", 2), ..visible::Opts::default() };
        let id = args::s(a, "id", "");
        let ob = stage(ctx).obj_mut(id)?;
        let w = topo::weld(&ob.mesh.pos, 0.0);
        let pos: Vec<V3> = w.rep.iter().map(|r| ob.mesh.pos[*r as usize]).collect();
        let tris: Vec<[u32; 3]> = (0..ob.mesh.nt()).map(|t| ob.mesh.tri(t).map(|v| w.class[v])).collect();
        let vis = visible::visible(&pos, &tris, &o);
        let before = ob.mesh.nt();
        ob.mesh.keep_tris(&vis);
        let mut out = brief(id, &ob.mesh);
        out["removed"] = json!(before - ob.mesh.nt());
        out["hidden_share"] = json!((before - ob.mesh.nt()) as f32 / before.max(1) as f32);
        Ok(out)
    })
    .arg("id", "string", "物体")
    .opt("res", "number", "512", "每台相机的像素数(边长)")
    .opt("ring", "number", "2", "看得见的那一片再往外留几圈")
    .ret("{id: string, verts: number, tris: number, removed: number, hidden_share: number}")
    .example(r#"{"id": "src"}"#);

    reg.command("clean.simplify", "减面。缺省丢掉 UV、重算法线(之后 uv.unwrap 重展、bake.textures 烘回细节);keep_uv = 保着 UV 减,贴图不用重烘,这时给 sel 就只减选中的部分,tris / ratio 说的也是这部分。开口的边不往里缩", |ctx, a| {
        if args::b(a, "keep_uv", false) {
            return crate::cmd_char::simplify_keep_uv(stage(ctx), a);
        }
        let id = args::s(a, "id", "");
        let ob = stage(ctx).obj_mut(id)?;
        let (mut pos, mut tris) = unwrap::to_positions(&ob.mesh, 0.0);
        let before = tris.len();
        let target = if a["tris"].is_number() { args::u(a, "tris", 0) as usize } else { (before as f32 * args::f(a, "ratio", 0.1).clamp(0.0, 1.0)) as usize };
        let st = if crate::studio::on() && before > 50_000 {
            let error = crate::decim::decimate(&mut pos, &mut tris, target.max(4), args::f(a, "max_error", 0.0), &|_| false);
            simplify::Stats { tris: tris.len(), error, collapses: 0, stopped_early: tris.len() > target }
        } else {
            simplify::simplify(&mut pos, &mut tris, &simplify::Opts { target: target.max(4), max_error: args::f(a, "max_error", 0.0), ..Default::default() })
        };
        let mat = ob.mesh.mats.first().cloned().unwrap_or_else(|| "default".into());
        let old = core::mem::replace(&mut ob.mesh, unwrap::from_positions(&pos, &tris, &mat, args::f(a, "crease", 50.0)));
        let carried = crate::carry::worth(&old).then(|| crate::carry::carry(&old, &mut ob.mesh, &crate::carry::What { uv2: false, ..Default::default() }));
        let mut out = brief(id, &ob.mesh);
        if let Some(c) = carried {
            out["carried"] = json!({"skin": c.skin, "morphs": c.morphs, "farthest_mm": c.farthest * 1000.0});
        }
        out["before"] = json!(before);
        out["error_mm"] = json!(st.error * 1000.0);
        out["stopped_early"] = json!(st.stopped_early);
        Ok(out)
    })
    .arg("id", "string", "物体")
    .opt("tris", "number", "按 ratio", "减到至多多少个三角形")
    .opt("ratio", "number", "0.1", "没给 tris 时:减到原来的几成")
    .opt("max_error", "number", "0", "塌缩的误差超过多少米就停(0 = 不管)")
    .opt("crease", "number", "50", "之后重算法线的硬边门槛(keep_uv 时缺省 180 = 全抹平)")
    .opt("keep_uv", "boolean", "false", "保着 UV 减(原配的贴图接着用)")
    .opt("sel", crate::sel::TY, "无", "keep_uv 时:只减这一部分,别的不动、交界上的点钉住(选区的写法见 livwerk help mesh.select)")
    .opt("uv_weight", "number", "1", "keep_uv 时:贴图错开的分量(1 = 贴图上错开 1 毫米和表面偏 1 毫米一样要紧;0 = 不管贴图,只守接缝)")
    .opt("seam_weight", "number", "1", "keep_uv 时:UV 接缝不往里缩的分量(开口的边固定是 10)")
    .ret("{id: string, verts: number, tris: number, before: number, error_mm: number, stopped_early: boolean, keep_uv?: {collapses: number, seam_edges: number, corners: [number, number]}}")
    .example(r#"{"id": "low", "tris": 12000}"#);

    reg.command("bake.textures", "烘贴图:把物体 from(原模型)表面的底色、粗糙金属、法线搬到物体 to(新网格,要先有不重叠的 UV)的贴图上,并给 to 配好材质(名字 = to)", |ctx, a| {
        let st = stage(ctx);
        let (from, to) = (args::s(a, "from", "").to_string(), args::s(a, "to", "").to_string());
        st.obj(&from)?;
        let dst = st.obj(&to)?.mesh.clone();
        let size = args::u(a, "size", 2048).clamp(64, 8192);
        let reach = if a["reach"].is_number() { args::pos(a, "reach", 0.01)? } else { diag(&dst) * 0.02 };
        let (baked, src_mat) = {
            let sc = RScene::build(st, core::slice::from_ref(&from), &BTreeMap::new());
            (bake::bake(&sc, &dst, &bake::Opts { size, pad: args::u(a, "pad", 8), reach }), sc.mat_names.first().map(|n| st.mat(n)).unwrap_or_default())
        };
        let report = json!({"to": to, "size": size, "covered": baked.covered, "fallback": baked.fallback, "missed": baked.missed, "reach_mm": reach * 1000.0});
        let closed = check(&dst, 0.0).closed();
        attach(st, &to, &src_mat, baked, closed);
        let ob = st.obj_mut(&to)?;
        ob.mesh.mats = vec![to.clone()];
        ob.mesh.tri_mat.fill(0);
        Ok(report)
    })
    .arg("from", "string", "原模型(高模)")
    .arg("to", "string", "新网格(低模)")
    .opt("size", "number", "2048", "贴图边长")
    .opt("pad", "number", "8", "图块外面抹开几个纹素")
    .opt("reach", "number", "包围盒对角线的 2%", "往原模型上找对应点时沿法线里外各找多远(米)")
    .ret("{to: string, size: number, covered: number, fallback: number, missed: number, reach_mm: number}")
    .example(r#"{"from": "src", "to": "low", "size": 2048}"#);

    reg.command("clean.compare", "量物体 a 和 b 差多少:形状(表面撒点到对方的距离,毫米)和画面(同样的机位各画一张逐像素比);给 path 另出对照图(上 a、中 b、下差 × 4)", |ctx, a| {
        let st = stage(ctx);
        let (ia, ib) = (args::s(a, "a", "").to_string(), args::s(a, "b", "").to_string());
        let (ma, mb) = (&st.obj(&ia)?.mesh, &st.obj(&ib)?.mesh);
        let (sa, sb) = (soup(ma), soup(mb));
        let samples = args::u(a, "samples", 20000) as usize;
        let (ab, ba) = (measure::deviation(&sa, &crate::ray::Bvh::build(&sb), samples), measure::deviation(&sb, &crate::ray::Bvh::build(&sa), samples));
        let mm = |d: measure::Dist| json!({"mean": d.mean * 1000.0, "p95": d.p95 * 1000.0, "max": d.max * 1000.0});
        let mut views = args::strs(a, "views");
        if views.is_empty() {
            views = ["iso", "iso2", "front", "right", "top", "az200el10"].map(String::from).to_vec();
        }
        let (mut ra, mut rb) = (RScene::build(st, core::slice::from_ref(&ia), &BTreeMap::new()), RScene::build(st, core::slice::from_ref(&ib), &BTreeMap::new()));
        (ra.sc.bump, rb.sc.bump) = (args::b(a, "bump", true), args::b(a, "bump", true));
        let cmp = measure::compare(&ra, &rb, &views, args::u(a, "cell", 384).clamp(64, 1024), 2)?;
        let (ua, ub) = (unwrap::uv_stats(ma), unwrap::uv_stats(mb));
        let psnr = cmp.views.iter().map(|v| v.1).fold(f32::INFINITY, f32::min);
        let mad = cmp.views.iter().map(|v| v.0).sum::<f32>() / cmp.views.len().max(1) as f32;
        let cell = args::u(a, "cell", 384).clamp(64, 1024);
        let back = [measure::backface_share(&ra, &views, cell, (ra.lo, ra.hi))?, measure::backface_share(&rb, &views, cell, (ra.lo, ra.hi))?];
        let mut out = json!({"a_to_b_mm": mm(ab), "b_to_a_mm": mm(ba), "backface_share": back, "image": {"mean_abs_diff": mad, "worst_psnr_db": psnr, "views": views.iter().zip(&cmp.views).map(|(v, d)| json!({"view": v, "mean_abs_diff": d.0, "psnr_db": d.1})).collect::<Vec<_>>()},
            "tris": [ma.nt(), mb.nt()], "uv_islands": [unwrap::islands(ma), unwrap::islands(mb)], "uv_fill": [ua.0, ub.0], "uv_density_range": [[ua.1, ua.2], [ub.1, ub.2]]});
        if a["path"].is_string() {
            let path = args::path(a, "path")?;
            crate::cmd_io::save_png(&path, &cmp.sheet)?;
            out["path"] = json!(path.display().to_string());
        }
        Ok(out)
    })
    .arg("a", "string", "原模型")
    .arg("b", "string", "要比的模型")
    .opt("path", "string", "不出图", "对照图存到哪(.png)")
    .opt("views", "string[]", "六个机位", "比哪些机位")
    .opt("cell", "number", "384", "每一格的边长(像素)")
    .opt("samples", "number", "20000", "形状上撒多少个点")
    .opt("bump", "boolean", "true", "画的时候用不用法线贴图(false = 两边都不用,只比底色和形状)")
    .ret("{a_to_b_mm: {mean: number, p95: number, max: number}, b_to_a_mm: {mean: number, p95: number, max: number}, backface_share: [number, number](同样的机位看过去打到单面材质背面的像素占几成:面翻了、折过去;两面画的不算), image: {mean_abs_diff: number, worst_psnr_db: number}, tris: [number, number], uv_islands: [number, number]}")
    .readonly()
    .example(r#"{"a": "src", "b": "low", "path": "cmp.png"}"#);

    reg.command("clean.auto", "一条龙清理图生 3D 的模型:物体 from 不动,另出一个物体 id —— 去看不见的内层 → 去碎块 → 减面到 tris → 重展 UV → 烘底色 / 粗糙金属 / 法线(一张 size 见方的图)。返回每一步的数", |ctx, a| {
        let t0 = Instant::now();
        let st = stage(ctx);
        let (from, id) = (args::s(a, "from", "").to_string(), args::s(a, "id", "").to_string());
        if from == id {
            return Err(args::bad("id", "must differ from from (the source model is kept for baking)", &a["id"]));
        }
        let src = st.obj(&from)?.mesh.clone();
        let size = args::u(a, "size", 2048).clamp(64, 8192);
        let mut steps = serde_json::Map::new();
        let lap = |steps: &mut serde_json::Map<String, Value>, name: &str, mut v: Value, since: &mut Instant| {
            v["ms"] = json!((since.elapsed().as_secs_f64() * 1000.0).round());
            steps.insert(name.to_string(), v);
            *since = Instant::now();
        };
        let mut t = Instant::now();
        let thin = args::s(a, "mode", "") == "thin";
        let wrap = args::b(a, "wrap", !thin);
        let (mut pos, mut tris, mut cell);
        if wrap {
            let (sp, grid, skin) = (soup(&src), args::u(a, "grid", 256).clamp(32, 512), args::f(a, "skin", 0.03));
            let go = |offset: f32| {
                let w = crate::remesh::wrap(&sp, &crate::remesh::Opts { grid, offset, skin });
                let (mut p, mut t) = (w.pos, w.tris);
                crate::manifold::weld_exact(&mut p, &mut t);
                (p, t, w.cell)
            };
            let given = args::f(a, "offset", 0.0);
            let auto = given <= 0.0;
            let mut offset = if auto { 0.8 } else { given };
            (pos, tris, cell) = go(offset);
            let mut hidden = Value::Null;
            let mut peeled: Option<f32> = None;
            if auto {
                let vis = visible::visible(&pos, &tris, &visible::Opts { ortho: 48, near: Vec::new(), per_near: 0, res: 256, ring: 1 });
                let h = vis.iter().filter(|v| !**v).count() as f32 / tris.len().max(1) as f32;
                hidden = json!(h);
                if h > 0.05 {
                    match args::s(a, "inner", "peel") {
                        "peel" => peeled = Some(outer(&pos, &mut tris, &visible::Opts::default())),
                        "rewrap" => {
                            offset = 4.0;
                            (pos, tris, cell) = go(offset);
                        }
                        "keep" => {}
                        _ => return Err(args::bad("inner", "must be peel, rewrap or keep", &a["inner"])),
                    }
                }
            }
            lap(&mut steps, "wrap", json!({"tris": tris.len(), "positions": pos.len(), "cell_mm": cell * 1000.0, "offset": offset, "hidden_at_0.8": hidden, "peeled": peeled, "uv_islands_before": unwrap::islands(&src)}), &mut t);
        } else {
            (pos, tris) = unwrap::to_positions(&src, 0.0);
            cell = 0.0;
            lap(&mut steps, "weld", json!({"tris": tris.len(), "positions": pos.len(), "uv_islands": unwrap::islands(&src)}), &mut t);
            if args::b(a, "outer", !thin) {
                let hidden = outer(&pos, &mut tris, &visible::Opts::default());
                lap(&mut steps, "outer", json!({"hidden_share": hidden, "tris": tris.len()}), &mut t);
            }
        }
        let min_part = args::f(a, "parts", 0.015);
        if min_part > 0.0 {
            let (n, gone) = parts(&pos, &mut tris, min_part);
            lap(&mut steps, "parts", json!({"removed_parts": n, "removed_tris": gone, "tris": tris.len()}), &mut t);
        }
        let target = args::u(a, "tris", 12000).max(4) as usize;
        let max_error = if a["max_error"].is_number() { args::f(a, "max_error", 0.0) } else if wrap { 0.0 } else { diag(&src) * 0.002 };
        let s = simplify::simplify(&mut pos, &mut tris, &simplify::Opts { target, max_error, ..Default::default() });
        lap(&mut steps, "simplify", json!({"tris": s.tris, "collapses": s.collapses, "error_mm": s.error * 1000.0, "limit_mm": max_error * 1000.0, "stopped_early": s.stopped_early}), &mut t);
        let (flips, unpinched, left) = crate::manifold::repair(&mut pos, &mut tris);
        let closed_slits = if wrap { crate::manifold::close(&mut tris, 64) } else { 0 };
        lap(&mut steps, "repair", json!({"flipped_edges": flips, "split_edges": unpinched, "nonmanifold_left": left, "closed_slits": closed_slits}), &mut t);
        let u = unwrap::unwrap(&pos, &tris, &unwrap::Opts { mat: &id, cone_deg: args::f(a, "cone", 75.0), min_tris: args::u(a, "min_tris", 12) as usize, size, pad: args::u(a, "pad", 4), crease_deg: args::f(a, "crease", 50.0), relax: args::u(a, "relax", 6).min(100) });
        lap(&mut steps, "unwrap", json!({"charts": u.charts, "small_charts": u.small, "conformal": u.conformal, "fill": u.fill, "texels_per_m": u.density, "stretch": [u.stretch.0, u.stretch.1], "flipped": u.flips, "verts": u.mesh.nv()}), &mut t);
        let reach = if a["reach"].is_number() { args::pos(a, "reach", 0.01)? } else { (diag(&src) * 0.02).max(cell * 3.0) };
        let (baked, src_mat) = {
            let sc = RScene::build(st, core::slice::from_ref(&from), &BTreeMap::new());
            (bake::bake(&sc, &u.mesh, &bake::Opts { size, pad: args::u(a, "bleed", 8), reach }), sc.mat_names.first().map(|n| st.mat(n)).unwrap_or_default())
        };
        lap(&mut steps, "bake", json!({"size": size, "covered": baked.covered, "fallback": baked.fallback, "missed": baked.missed}), &mut t);
        let rep = check(&u.mesh, 0.0);
        let mut u = u;
        let src_rig = st.obj(&from)?.rig.clone();
        let carried = crate::carry::worth(&src).then(|| crate::carry::carry(&src, &mut u.mesh, &crate::carry::What { uv2: false, ..Default::default() }));
        attach(st, &id, &src_mat, baked, rep.closed());
        if thin {
            if let Some(m) = st.mats.get_mut(&id) {
                m.two_sided = true;
            }
        }
        let out = json!({"id": id, "from": from, "tris": [src.nt(), u.mesh.nt()], "verts": [src.nv(), u.mesh.nv()], "uv_islands": [unwrap::islands(&src), u.charts], "closed": rep.closed(), "open_edges": rep.boundary_edges,
            "steps": steps, "ms": (t0.elapsed().as_secs_f64() * 1000.0).round(), "carried": carried.as_ref().map(|c| json!({"skin": c.skin, "morphs": c.morphs, "farthest_mm": c.farthest * 1000.0}))});
        let mut ob = Obj::new(u.mesh);
        ob.rig = src_rig.filter(|_| ob.mesh.skinned());
        st.objs.insert(id, ob);
        Ok(out)
    })
    .arg("from", "string", "原模型(不动,当烘焙的来源)")
    .arg("id", "string", "清理出来的物体叫什么")
    .opt("tris", "number", "12000", "减到至多多少个三角形")
    .opt("size", "number", "2048", "贴图边长")
    .opt("mode", "string", "", "\"thin\" = 薄片模式(花瓣、叶子、薄纱、镂空):缺省不包皮、不去内层,材质两面画")
    .opt("wrap", "boolean", "true(thin 时 false)", "先重新包一层皮(体素化再提取外表面):双层壳、碎片、三面共边都不怕;比格子细的缝会糊住。破洞让水灌进去、里面也包了一层时按 inner 处理(缺省 peel 剥掉里层,漏水的小洞处留开口,材质两面画;要封闭的给 inner: rewrap)。false = 留着原来的网格,只去内层")
    .opt("grid", "number", "256", "wrap:最长的一边切成多少格(格子越小越贴合,越慢)")
    .opt("offset", "number", "自动", "wrap:外皮先包在离原表面几格远(之后贴回去)。不给或 ≤ 0 = 0.8 格,包出来的面有 5% 以上从外面看不见(破洞让水灌进去、里面也包了一层)时按 inner 处理")
    .opt("inner", "string", "\"peel\"", "wrap 自动外扩时里面也包了一层怎么办(减狠了里外两层会互相穿过去,从外面看得见背面):peel = 看不见的剥掉(外层细节不变,漏水的小洞处成开口);rewrap = 换 4 格重包(洞封上、封闭,凹处和镂空的细节糊一些);keep = 不管")
    .opt("skin", "number", "0.03", "wrap:贴回去之后离原表面留几格(留一层薄皮,薄片的两面不叠在一起)")
    .opt("outer", "boolean", "true", "wrap 为 false 时:先去掉从外面看不见的内层(占不到一成时不动)")
    .opt("parts", "number", "0.015", "包围盒对角线不到整体这么多倍的碎块去掉(0 = 不去)")
    .opt("max_error", "number", "wrap 时 0;否则包围盒对角线的 0.2%", "减面误差超过多少米就停(宁可没减到 tris;0 = 只看 tris)")
    .opt("cone", "number", "75", "展 UV:一块里的面离平均朝向至多多少度")
    .opt("min_tris", "number", "12", "展 UV:比这还小的块并进邻居")
    .opt("pad", "number", "4", "展 UV:块和块之间留几个纹素")
    .opt("relax", "number", "6", "展 UV:切图块之前把形状抹平几遍来量朝向")
    .opt("bleed", "number", "8", "烘焙:图块外面抹开几个纹素")
    .opt("reach", "number", "包围盒对角线的 2%", "烘焙:沿法线里外各找多远(米)")
    .opt("crease", "number", "50", "法线的硬边门槛")
    .ret("{id: string, tris: [number, number], verts: [number, number], uv_islands: [number, number], closed: boolean, steps: object, ms: number}")
    .example(r#"{"from": "src", "id": "vase", "tris": 12000, "size": 2048}"#);
}
