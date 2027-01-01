use crate::args;
use crate::cmd_mesh::brief;
use crate::ray::Bvh;
use crate::stage::stage;
use engine_api::{Registry, Value};
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, bevel, lattice, normals, topo};

const RET: &str = "{id: string, verts: number, tris: number, size: [number, number, number]}";

fn world_tris(m: &Mesh, xf: Xf) -> Vec<[V3; 3]> {
    (0..m.nt()).map(|t| m.tri_pos(t).map(|p| xf.point(p))).collect()
}

#[allow(clippy::too_many_arguments)]
pub fn shrinkwrap(m: &mut Mesh, xf: Xf, target: &[[V3; 3]], mode: &str, offset: f32, reach: f32, amount: f32, smooth: u32) -> usize {
    let bvh = Bvh::build(target);
    let fnrm: Vec<V3> = target.iter().map(|t| norm(cross(sub(t[1], t[0]), sub(t[2], t[0])))).collect();
    let inv = xf.inverse().unwrap_or(Xf::ID);
    let w = topo::weld(&m.pos, 0.0);
    let mut disp = vec![[0f32; 3]; w.n];
    let mut hit = vec![false; w.n];
    for (c, &r) in w.rep.iter().enumerate() {
        let p = xf.point(m.pos[r as usize]);
        let q = match mode {
            "project" => {
                let n = norm(xf.normal(m.nrm[r as usize]));
                let a = bvh.hit(p, n, 0.0, reach).map(|h| (h.t, madd(p, n, h.t), h.tri));
                let b = bvh.hit(p, mul(n, -1.0), 0.0, reach).map(|h| (h.t, madd(p, n, -h.t), h.tri));
                match (a, b) {
                    (Some(a), Some(b)) => Some(if a.0 <= b.0 { (a.1, a.2) } else { (b.1, b.2) }),
                    (x, y) => x.or(y).map(|h| (h.1, h.2)),
                }
            }
            _ => bvh.nearest(p, reach).map(|(t, q, _)| (q, t)),
        };
        let Some((q, t)) = q else { continue };
        let n = fnrm[t as usize];
        if mode == "outside" && dot(sub(p, q), n) >= offset {
            continue;
        }
        disp[c] = mul(sub(madd(q, n, offset), p), amount);
        hit[c] = true;
    }
    if smooth > 0 {
        let hs = topo::halves(&m.idx, &w.class);
        let mut edges: Vec<(u32, u32)> = hs.iter().map(|h| (h.lo, h.hi)).collect();
        edges.dedup();
        for _ in 0..smooth {
            let (mut sum, mut cnt) = (vec![[0f32; 3]; w.n], vec![0u32; w.n]);
            for &(a, b) in &edges {
                sum[a as usize] = add(sum[a as usize], disp[b as usize]);
                sum[b as usize] = add(sum[b as usize], disp[a as usize]);
                cnt[a as usize] += 1;
                cnt[b as usize] += 1;
            }
            for c in 0..w.n {
                if cnt[c] > 0 && (hit[c] || len(sum[c]) > 0.0) {
                    disp[c] = lerp(disp[c], mul(sum[c], 1.0 / cnt[c] as f32), 0.5);
                }
            }
        }
    }
    let mut moved = 0;
    for (i, p) in m.pos.iter_mut().enumerate() {
        let d = disp[w.class[i] as usize];
        if d != [0.0; 3] {
            *p = inv.point(add(xf.point(*p), d));
            moved += 1;
        }
    }
    moved
}

pub fn register(reg: &mut Registry) {
    reg.command("mesh.recipe", "按形体配方造(engine_assets::recipe —— 引擎的 object.load {recipe} 用的是同一份实现):一串 [步骤, {参数}] 的结果接进物体 id;配方里 mat 给的颜色记成材质的底色(没定过的材质)", |ctx, a| {
        let id = args::s(a, "id", "").to_string();
        if id.is_empty() {
            return Err(args::bad("id", "must not be empty", &a["id"]));
        }
        let mut colors = Vec::new();
        let m = engine_assets::recipe::mesh(&a["steps"], &mut colors).map_err(|e| engine_api::ApiError::bad_args(e).with("param", "steps"))?;
        let st = stage(ctx);
        for (name, c) in colors {
            if !st.mats.contains_key(&name) {
                let mut mat = st.mat(&name);
                mat.base = c;
                if c[3] < 1.0 {
                    mat.alpha = crate::stage::Alpha::Blend;
                }
                st.mats.insert(name, mat);
            }
        }
        let ob = st.objs.entry(id.clone()).or_insert_with(|| crate::stage::Obj::new(Mesh::new()));
        ob.mesh.append(&m, args::place(a)?);
        Ok(brief(&id, &ob.mesh))
    })
    .arg("id", "string", "接进哪个物体(没有就新建)")
    .arg("steps", "[string, object][]", "配方:造形 box / sphere / cylinder / capsule / torus / plane / lathe / sweep / extrude,一组 group {steps},材质 mat,修改 subdivide / solidify / displace / relax / twist / taper / bend / bevel / lattice / mirror / array / move / normals / boolean")
    .opt("at", "[number, number, number]", "[0, 0, 0]", "整份摆在哪")
    .opt("rot", "[number, number, number]", "[0, 0, 0]", "整份转多少(度)")
    .opt("scale", "number | [number, number, number]", "1", "整份放大多少")
    .ret(RET)
    .example(r#"{"id": "stool", "steps": [["mat", {"name": "wood", "color": [0.5, 0.3, 0.15]}], ["cylinder", {"r": 0.2, "h": 0.04, "at": [0, 0.45, 0]}], ["group", {"steps": [["cylinder", {"r": 0.02, "h": 0.45, "at": [0.12, 0.225, 0]}], ["array", {"count": 3, "rot": [0, 120, 0]}]]}], ["bevel", {"width": 0.004, "segments": 2}]]}"#);

    reg.command("mesh.bevel", "倒角:折角大于 angle 度的棱倒成 width 米宽的边;segments = 1 是斜切,多段是圆角。任意网格都行(不要求四边形)", |ctx, a| {
        let id = args::s(a, "id", "");
        let sel = crate::sel::need(stage(ctx), id, a)?;
        let ob = stage(ctx).obj_mut(id)?;
        let pick = sel.as_ref().map(|s| s.tris.as_slice());
        let list = |k: &str| if a[k].is_array() { args::v3s(a, k, 0).map(|l| l.into_iter().map(norm).collect::<Vec<_>>()) } else { Ok(Vec::new()) };
        let (face, run) = (list("face")?, list("along")?);
        let skip: Vec<Vec<f32>> = a["skip"].as_array().into_iter().flatten().map(|s| s.as_array().into_iter().flatten().filter_map(|x| x.as_f64().map(|x| x as f32)).collect()).collect();
        let kept = |n: [V3; 2]| !skip.iter().filter(|s| s.len() == 6).any(|s| { let p = [[s[0], s[1], s[2]], [s[3], s[4], s[5]]]; (0..2).any(|k| dot(n[0], p[k]) > 0.99 && dot(n[1], p[1 - k]) > 0.99) });
        let all = face.is_empty() && run.is_empty();
        let want = |n: [V3; 2], d: V3| kept(n) && (all || face.iter().any(|f| dot(n[0], *f) > 0.9 || dot(n[1], *f) > 0.9) || run.iter().any(|r| engine_core_base::fm::absf(dot(d, *r)) > 0.95));
        let n = bevel::bevel_some(&mut ob.mesh, args::pos(a, "width", 0.01)?, args::u(a, "segments", 3), args::f(a, "angle", 30.0), args::f(a, "crease", 30.0), pick, if all && skip.is_empty() { None } else { Some(&want) });
        let mut out = brief(id, &ob.mesh);
        out["edges"] = n.into();
        Ok(out)
    })
    .arg("id", "string", "物体")
    .opt("width", "number", "0.01", "倒多宽(米;挨得近的棱自动收窄,不会翻过去)")
    .opt("segments", "number", "3", "几段(1 = 斜切)")
    .opt("angle", "number", "30", "折角超过几度的棱才倒")
    .opt("crease", "number", "30", "倒完重算法线:折角超过它的留硬边")
    .opt("sel", crate::sel::TY, "无", "只倒两侧的面都选中的棱(选区,写法见 livwerk help mesh.select)")
    .opt("face", "[number, number, number][]", "无", "只倒朝这些方向的面四周的棱:[[0, 1, 0]] = 顶面一圈")
    .opt("along", "[number, number, number][]", "无", "只倒顺着这些方向的棱:[[0, 1, 0]] = 竖着的;和 face 一起给时合起来算")
    .opt("skip", "number[][]", "无", "不倒哪几条棱,每条写它两侧面的朝向:[[0, 1, 0, 0, 0, -1]] = 顶面和背面之间那条")
    .ret("{id: string, verts: number, tris: number, size: [number, number, number], edges: number}")
    .example(r#"{"id": "crate", "width": 0.02, "segments": 4}"#);

    reg.command("mesh.lattice", "晶格变形:物体外面套一个 res 个控制点的格子(缺省 = 包围盒),move 里的控制点挪一挪,物体跟着光滑地变(Bernstein)", |ctx, a| {
        let id = args::s(a, "id", "");
        let ob = stage(ctx).obj_mut(id)?;
        let res = args::floats(a, "res");
        let res = if res.len() == 3 { [res[0] as usize, res[1] as usize, res[2] as usize] } else { [3, 3, 3] };
        let (lo, hi) = ob.mesh.bounds();
        let mut lat = lattice::Lattice::new(res, args::v3(a, "lo", lo)?, args::v3(a, "hi", hi)?);
        for (k, mv) in a["move"].as_array().map(|v| v.as_slice()).unwrap_or(&[]).iter().enumerate() {
            let x: Vec<f32> = mv.as_array().map(|v| v.iter().filter_map(Value::as_f64).map(|f| f as f32).collect()).unwrap_or_default();
            let at = (x.len() == 6).then(|| lat.at(x[0] as usize, x[1] as usize, x[2] as usize)).flatten();
            let Some(i) = at else { return Err(args::bad(&format!("move[{k}]"), format!("must be [i, j, k, dx, dy, dz] with i j k inside the grid (0 … {:?} − 1)", lat.res), mv)) };
            lat.pts[i] = add(lat.pts[i], [x[3], x[4], x[5]]);
        }
        lattice::deform(&mut ob.mesh, &lat, args::f(a, "crease", 40.0));
        Ok(brief(id, &ob.mesh))
    })
    .arg("id", "string", "物体")
    .opt("res", "[number, number, number]", "[3, 3, 3]", "每个方向几个控制点(2 … 9)")
    .opt("move", "[[i, j, k, dx, dy, dz], …]", "[]", "挪哪几个控制点、挪多少(米)")
    .opt("lo", "[number, number, number]", "包围盒的最小角", "格子的最小角")
    .opt("hi", "[number, number, number]", "包围盒的最大角", "格子的最大角")
    .opt("crease", "number", "40", "变完重算法线:折角超过它的留硬边")
    .ret(RET)
    .example(r#"{"id": "vase", "res": [2, 3, 2], "move": [[0, 2, 0, -0.05, 0, -0.05], [1, 2, 1, 0.05, 0, 0.05]]}"#);

    reg.command("mesh.shrinkwrap", "贴合包裹:把物体 id 的顶点贴到物体 target 的表面上(衣服贴身、补丁贴皮、防穿透)。mode:nearest 贴到最近的面、project 沿法线打、outside 只推出钻进去的点", |ctx, a| {
        let mode = args::s(a, "mode", "nearest").to_string();
        if !["nearest", "project", "outside"].contains(&mode.as_str()) {
            return Err(args::bad("mode", "must be \"nearest\", \"project\" or \"outside\"", &a["mode"]));
        }
        let st = stage(ctx);
        let t = st.obj(args::s(a, "target", ""))?;
        let tris = world_tris(&t.mesh, t.xf);
        let id = args::s(a, "id", "");
        let ob = st.obj_mut(id)?;
        let xf = ob.xf;
        let n = shrinkwrap(&mut ob.mesh, xf, &tris, &mode, args::f(a, "offset", 0.0), args::pos(a, "reach", 1.0)?, args::f(a, "amount", 1.0).clamp(0.0, 1.0), args::u(a, "smooth", 0).min(200));
        normals::auto(&mut ob.mesh, args::f(a, "crease", 40.0));
        let mut out = brief(id, &ob.mesh);
        out["moved"] = n.into();
        Ok(out)
    })
    .arg("id", "string", "要贴的物体")
    .arg("target", "string", "贴到谁身上")
    .opt("mode", "string", "\"nearest\"", "nearest / project / outside")
    .opt("offset", "number", "0", "离表面多远(米,沿目标的面往外)")
    .opt("reach", "number", "1", "只管离表面这么近的点(米)")
    .opt("amount", "number", "1", "挪满的几成(0 … 1)")
    .opt("smooth", "number", "0", "位移沿网格抹几遍(局部平滑:贴合后不起楞)")
    .opt("crease", "number", "40", "贴完重算法线:折角超过它的留硬边")
    .ret("{id: string, verts: number, tris: number, size: [number, number, number], moved: number}")
    .example(r#"{"id": "patch", "target": "body", "mode": "outside", "offset": 0.002, "smooth": 3}"#);
}
