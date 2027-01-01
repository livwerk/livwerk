use crate::args;
use crate::cmd_mesh::brief;
use crate::stage::{Obj, stage};
use engine_api::{ApiError, Ctx, Registry, Value, json};
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, modify, noise, normals, select, select_ops};

fn axis(a: &Value, key: &str, default: usize) -> Result<usize, ApiError> {
    match a[key].as_str() {
        None => Ok(default),
        Some("x") => Ok(0),
        Some("y") => Ok(1),
        Some("z") => Ok(2),
        _ => Err(args::bad(key, "must be \"x\", \"y\" or \"z\"", &a[key])),
    }
}

fn edit(ctx: &mut Ctx, a: &Value, f: impl FnOnce(&mut Mesh) -> Result<(), ApiError>) -> Result<Value, ApiError> {
    let id = args::s(a, "id", "");
    let ob = stage(ctx).obj_mut(id)?;
    f(&mut ob.mesh)?;
    Ok(brief(id, &ob.mesh))
}

fn edit_sel(ctx: &mut Ctx, a: &Value, weighted: bool, full: impl FnOnce(&mut Mesh), part: impl FnOnce(&Mesh, &[bool], &[f32]) -> Vec<V3>) -> Result<Value, ApiError> {
    let id = args::s(a, "id", "");
    let st = stage(ctx);
    let sel = crate::sel::need(st, id, a)?;
    let ob = st.obj_mut(id)?;
    let Some(s) = sel else {
        full(&mut ob.mesh);
        return Ok(brief(id, &ob.mesh));
    };
    let w = s.weights(&ob.mesh);
    let moved = part(&ob.mesh, &s.tris, &w);
    let wb: Vec<f32> = if weighted { w.iter().map(|x| if *x > 0.0 { 1.0 } else { 0.0 }).collect() } else { w.clone() };
    select::blend(&mut ob.mesh, &moved, &wb);
    let t = select::touched(&ob.mesh, &w);
    select::renormal(&mut ob.mesh, &t);
    let mut out = brief(id, &ob.mesh);
    out["selected"] = json!(s.count());
    out["moved_verts"] = json!(w.iter().filter(|x| **x > 0.0).count());
    Ok(out)
}

fn sel_pivot(m: &Mesh, sel: &[bool], low: Option<usize>) -> V3 {
    let (lo, hi) = select::bounds(m, sel);
    let mut c = mul(add(lo, hi), 0.5);
    if let Some(k) = low {
        c[k] = lo[k];
    }
    c
}

const RET: &str = "{id: string, verts: number, tris: number, size: [number, number, number], selected?: number}";
const SEL: (&str, &str, &str) = (crate::sel::TY, "无", crate::sel::DOC);

pub fn register(reg: &mut Registry) {
    reg.command("mesh.copy", "把物体 from 按摆放复制一份,接进物体 id(没有就新建)", |ctx, a| {
        let xf = args::place(a)?;
        crate::cmd_inst::put(stage(ctx), args::s(a, "from", ""), args::s(a, "id", ""), vec![xf], crate::cmd_inst::wanted(a))
    })
    .arg("from", "string", "抄哪个物体")
    .arg("id", "string", "接进哪个物体(可以就是 from 自己)")
    .opt("at", "[number, number, number]", "[0, 0, 0]", "挪到哪")
    .opt("rot", "[number, number, number]", "[0, 0, 0]", "欧拉角(度)")
    .opt("scale", "number | [number, number, number]", "1", "放大倍数(负数 = 镜像)")
    .opt("instance", "boolean", "false", crate::cmd_inst::INSTANCE)
    .ret(RET)
    .example(r#"{"from": "leg", "id": "table", "at": [0.4, 0, 0.3]}"#);

    reg.command("mesh.array", "阵列:把物体 from 复制 count 份接进物体 id,第 k 份 = 把 at / rot / scale 这一步连做 k 次(k 从 0 起)。绕 y 轴转着排:rot [0, 360 / 份数, 0]", |ctx, a| {
        let step = args::place(a)?;
        let count = args::u(a, "count", 2).clamp(1, 100_000);
        let mut xf = Xf::ID;
        let xfs = (0..count).map(|_| { let x = xf; xf = step.mul(xf); x }).collect();
        crate::cmd_inst::put(stage(ctx), args::s(a, "from", ""), args::s(a, "id", ""), xfs, crate::cmd_inst::wanted(a))
    })
    .arg("from", "string", "抄哪个物体")
    .arg("id", "string", "接进哪个物体")
    .arg("count", "number", "一共几份")
    .opt("at", "[number, number, number]", "[0, 0, 0]", "每一步挪多少")
    .opt("rot", "[number, number, number]", "[0, 0, 0]", "每一步转多少(度,绕原点)")
    .opt("scale", "number | [number, number, number]", "1", "每一步放大多少")
    .opt("instance", "boolean", "false", crate::cmd_inst::INSTANCE)
    .ret(RET)
    .example(r#"{"from": "baluster", "id": "railing", "count": 12, "at": [0.15, 0, 0]}"#);

    reg.command("mesh.mirror", "镜像:在物体里加一份关于 axis = 0 这个平面对称的自己(左右对称的东西做一半就行)", |ctx, a| {
        let k = axis(a, "axis", 0)?;
        edit(ctx, a, |m| {
            let mut s = [1.0f32; 3];
            s[k] = -1.0;
            let copy = m.clone();
            m.append(&copy, Xf::scale(s));
            Ok(())
        })
    })
    .arg("id", "string", "物体")
    .opt("axis", "string", "\"x\"", "关于哪根轴的零平面对称:x、y、z")
    .ret(RET)
    .example(r#"{"id": "car_body", "axis": "x"}"#);

    reg.command("mesh.move", "挪动物体的网格(烘进顶点):先缩放、再转、再平移。给 sel 只挪选中的那部分(转和缩放绕选区的中心;soft 渐弱)", |ctx, a| {
        let xf = args::place(a)?;
        let ob = stage(ctx).obj_mut(args::s(a, "id", ""))?;
        if a["sel"].is_null() && !ob.inst.is_empty() {
            ob.inst.iter_mut().for_each(|i| *i = xf.mul(*i));
            return Ok(crate::cmd_inst::info(args::s(a, "id", ""), ob));
        }
        edit_sel(ctx, a, false, |m| m.transform(xf), |m, s, _| {
            let c = sel_pivot(m, s, None);
            let x = Xf::translate(c).mul(xf).mul(Xf::translate(mul(c, -1.0)));
            m.pos.iter().map(|p| x.point(*p)).collect()
        })
    })
    .arg("id", "string", "物体")
    .opt("sel", SEL.0, SEL.1, SEL.2)
    .opt("at", "[number, number, number]", "[0, 0, 0]", "平移(米)")
    .opt("rot", "[number, number, number]", "[0, 0, 0]", "欧拉角(度)")
    .opt("scale", "number | [number, number, number]", "1", "放大倍数")
    .ret(RET)
    .example(r#"{"id": "crate", "at": [0, 0.5, 0], "rot": [0, 30, 0]}"#);

    reg.command("mesh.join", "把几个物体并成一个(并完原来的那几个就没了)", |ctx, a| {
        let ids = args::strs(a, "ids");
        let id = args::s(a, "id", "");
        let st = stage(ctx);
        st.pick(&ids)?;
        let mut all = Mesh::new();
        for k in &ids {
            if let Some(o) = st.objs.remove(k) {
                o.places().into_iter().for_each(|x| all.append(&o.mesh, x));
            }
        }
        st.objs.insert(id.to_string(), Obj::new(all));
        Ok(brief(id, &st.objs[id].mesh))
    })
    .arg("ids", "string[]", "要并的物体")
    .arg("id", "string", "并成的物体叫什么(可以沿用其中一个的名字)")
    .ret(RET)
    .example(r#"{"ids": ["top", "leg1", "leg2"], "id": "table"}"#);

    reg.command("mesh.delete", "删掉物体;给 sel 只删一个物体里选中的那些面(没人用的顶点一起去掉)", |ctx, a| {
        let st = stage(ctx);
        let ids = args::strs(a, "ids");
        st.pick(&ids)?;
        if !a["sel"].is_null() {
            let [id] = ids.as_slice() else { return Err(args::bad("ids", "must be a single object when sel is given", &a["ids"])) };
            let s = crate::sel::need(st, id, a)?.map(|s| s.tris).unwrap_or_default();
            let ob = st.obj_mut(id)?;
            let before = ob.mesh.nt();
            ob.mesh.keep_tris(&s.iter().map(|x| !x).collect::<Vec<_>>());
            let mut out = brief(id, &ob.mesh);
            out["removed_tris"] = json!(before - ob.mesh.nt());
            return Ok(out);
        }
        for k in &ids {
            st.objs.remove(k);
        }
        Ok(json!({"left": st.objs.len()}))
    })
    .arg("ids", "string | string[]", "要删的物体")
    .opt("sel", SEL.0, SEL.1, "只删这个物体里选中的面(写法见 livwerk help mesh.select)")
    .ret("{left: number} | {id, verts, tris, size, removed_tris}")
    .example(r#"{"ids": ["tmp"]}"#);

    reg.command("mesh.normals", "重算法线:折角不超过 crease 度的抹平,超过的留成硬边。给 ball = 不重算,把法线换成球形的(从这一团的中心朝外:面片拼的树冠、灌木整团像一个球那样受光,不再一片亮一片暗;sel 只换选中的那部分,比如只换叶子的材质)", |ctx, a| {
        if !a["ball"].is_null() {
            return crate::ballnrm::cmd(ctx, a);
        }
        edit(ctx, a, |m| {
            normals::auto(m, args::f(a, "crease", 40.0));
            Ok(())
        })
    })
    .arg("id", "string", "物体")
    .opt("crease", "number", "40", "折角超过几度算硬边(0 = 全硬,180 = 全软)")
    .opt("ball", "boolean | {at?: [number, number, number], drop?: number, fit?: number, mix?: number}", "无", "球形法线(true = 全用缺省):at 中心(世界坐标;缺省 = 选中部分的包围盒中心往下挪 drop × 半高,drop 缺省 0);fit 各轴按半轴压多少再取方向(0 直接取、1 压成球(缺省)、2 椭球面的法线);mix 和原来的法线混多少(缺省 1 = 全换)。返回值多一项 ball: {verts, center, half}")
    .opt("sel", SEL.0, SEL.1, "只给 ball 用:只换选中的面用到的顶点(写法见 livwerk help mesh.select)")
    .ret(RET)
    .example(r#"{"id": "tree", "ball": {"drop": 0.5}, "sel": {"mat": "leaves"}}"#);

    reg.command("mesh.flip", "里外翻过来(绕向和法线都反)", |ctx, a| edit(ctx, a, |m| {
        m.flip();
        Ok(())
    }))
    .arg("id", "string", "物体")
    .ret(RET)
    .example(r#"{"id": "room"}"#);

    reg.command("mesh.solidify", "加厚:把一张面变成有厚度的壳(往法线的反方向长出里层,开口封上;缺省等厚 —— 离每个面都正好 thickness,尖角不变薄)。给 sel 只加厚选中的那块(选区的边上封一圈,别处不动)。实体掏空、开口用 mesh.shell", |ctx, a| {
        let t = args::pos(a, "thickness", 0.01)?;
        let sel = crate::sel::need(stage(ctx), args::s(a, "id", ""), a)?;
        edit(ctx, a, |m| {
            match &sel {
                None if args::b(a, "even", true) => crate::shell::solidify(m, t, args::f(a, "crease", 40.0)),
                None => modify::solidify(m, t, args::f(a, "crease", 40.0)),
                Some(s) => {
                    select_ops::solidify(m, &s.tris, t);
                }
            }
            Ok(())
        })
    })
    .arg("id", "string", "物体")
    .opt("sel", SEL.0, SEL.1, SEL.2)
    .opt("thickness", "number", "0.01", "厚度(米)")
    .opt("even", "boolean", "true", "等厚;false = 沿平均法线挪(尖角处墙变薄,和游戏运行时的形体配方一样)")
    .opt("crease", "number", "40", "折角超过几度算硬边")
    .ret(RET)
    .example(r#"{"id": "bowl", "thickness": 0.004}"#);

    reg.command("mesh.subdivide", "细分:每个三角形拆成 4 个,做 levels 遍。smooth 为真时越分越圆(Loop 细分)。给 sel 只细分选中的那块(只加点不磨圆,挨着的面拆成两三个,不留裂缝)", |ctx, a| {
        let sel = crate::sel::need(stage(ctx), args::s(a, "id", ""), a)?;
        edit(ctx, a, |m| {
            let levels = args::u(a, "levels", 1).clamp(1, 6);
            if m.nt() << (2 * levels) > 20_000_000 {
                return Err(ApiError::new("too_big", format!("Subdividing {levels} times exceeds 20 million triangles")).hint("Use fewer levels"));
            }
            let mut s = sel.map(|s| s.tris);
            for _ in 0..levels {
                match s.take() {
                    None => modify::subdivide(m, args::b(a, "smooth", true), args::f(a, "crease", 180.0)),
                    Some(x) => s = Some(select_ops::subdivide(m, &x)),
                }
            }
            Ok(())
        })
    })
    .arg("id", "string", "物体")
    .opt("sel", SEL.0, SEL.1, SEL.2)
    .opt("levels", "number", "1", "做几遍(每遍三角形数 × 4)")
    .opt("smooth", "boolean", "true", "挪位置磨圆;false = 只加点")
    .opt("crease", "number", "180", "细分后重算法线的硬边门槛")
    .ret(RET)
    .example(r#"{"id": "cushion", "levels": 2}"#);

    reg.command("mesh.displace", "置换:表面沿法线按噪声起伏(石头、树皮、夯土)。kind:fbm(连绵的起伏)、cells(一格一格的凹坑)", |ctx, a| {
        let (amount, freq, seed, oct) = (args::f(a, "amount", 0.02), args::f(a, "freq", 4.0), args::u(a, "seed", 1), args::u(a, "octaves", 4));
        let cells = match args::s(a, "kind", "fbm") {
            "fbm" => false,
            "cells" => true,
            _ => return Err(args::bad("kind", "must be \"fbm\" or \"cells\"", &a["kind"])),
        };
        let f = move |p: V3| -> f32 {
            let q = mul(p, freq);
            amount * if cells { noise::cells(q, seed).0 - 0.5 } else { noise::fbm(q, oct, 2.0, 0.5, seed) }
        };
        let crease = args::f(a, "crease", 60.0);
        let wave = crate::rise::Wave { amount, freq, octaves: oct, cells, seed };
        edit_sel(ctx, a, false, |m| crate::rise::raise(m, &wave, crease), |m, _, _| modify::displace_pos(m, &f))
    })
    .arg("id", "string", "物体")
    .opt("sel", SEL.0, SEL.1, SEL.2)
    .opt("amount", "number", "0.02", "起伏的幅度(米)")
    .opt("freq", "number", "4", "每米几个起伏")
    .opt("kind", "string", "\"fbm\"", "fbm 或 cells")
    .opt("octaves", "number", "4", "fbm 叠几层(越多越碎)")
    .opt("seed", "number", "1", "随机种子")
    .opt("crease", "number", "60", "之后重算法线的硬边门槛")
    .ret(RET)
    .example(r#"{"id": "rock", "amount": 0.08, "freq": 2.5, "seed": 7}"#);

    reg.command("mesh.relax", "抹平:每个位置往邻居的平均挪(开口上的点不动)。给 sel 只抹选中的那块(soft 渐弱,选区外的点不动)", |ctx, a| {
        let (iters, amount) = (args::u(a, "iters", 5).min(1000), args::f(a, "amount", 0.5).clamp(0.0, 1.0));
        let crease = args::f(a, "crease", 180.0);
        edit_sel(ctx, a, true, |m| modify::relax(m, iters, amount, crease), |m, _, w| modify::relax_pos(m, iters, amount, Some(w)))
    })
    .arg("id", "string", "物体")
    .opt("sel", SEL.0, SEL.1, SEL.2)
    .opt("iters", "number", "5", "做几遍")
    .opt("amount", "number", "0.5", "每遍挪多少(0 … 1)")
    .opt("crease", "number", "180", "之后重算法线的硬边门槛")
    .ret(RET)
    .example(r#"{"id": "blob", "iters": 10}"#);

    reg.command("mesh.twist", "拧:沿一根轴每米拧若干度", |ctx, a| {
        let (k, d) = (axis(a, "axis", 1)?, args::f(a, "deg_per_m", 90.0));
        edit_sel(ctx, a, false, |m| modify::twist(m, k, d), |m, s, _| modify::twist_pos(m, k, d, sel_pivot(m, s, Some(k))))
    })
    .arg("id", "string", "物体")
    .opt("sel", SEL.0, SEL.1, SEL.2)
    .opt("axis", "string", "\"y\"", "沿哪根轴")
    .opt("deg_per_m", "number", "90", "每米拧几度")
    .ret(RET)
    .example(r#"{"id": "horn", "deg_per_m": 180}"#);

    reg.command("mesh.taper", "收:沿一根轴从最低处到最高处,横截面从 from 倍变到 to 倍", |ctx, a| {
        let (k, k0, k1, crease) = (axis(a, "axis", 1)?, args::f(a, "from", 1.0), args::f(a, "to", 0.5), args::f(a, "crease", 40.0));
        edit_sel(ctx, a, false, |m| modify::taper(m, k, k0, k1, crease), |m, s, _| modify::taper_pos(m, k, k0, k1, select::bounds(m, s), sel_pivot(m, s, None)))
    })
    .arg("id", "string", "物体")
    .opt("sel", SEL.0, SEL.1, SEL.2)
    .opt("axis", "string", "\"y\"", "沿哪根轴")
    .opt("from", "number", "1", "最低处的倍数")
    .opt("to", "number", "0.5", "最高处的倍数")
    .opt("crease", "number", "40", "之后重算法线的硬边门槛")
    .ret(RET)
    .example(r#"{"id": "leg", "from": 1, "to": 0.6}"#);

    reg.command("mesh.bend", "弯:沿 axis 的全长一共弯 deg 度,往 toward 轴的正方向弯(axis 最低处不动;网格沿 axis 要有足够的分段)", |ctx, a| {
        let (k, t) = (axis(a, "axis", 1)?, axis(a, "toward", 0)?);
        if k == t {
            return Err(args::bad("toward", "must differ from axis", &a["toward"]));
        }
        let deg = args::f(a, "deg", 45.0);
        edit_sel(ctx, a, false, |m| modify::bend(m, k, t, deg), |m, s, _| modify::bend_pos(m, k, t, deg, select::bounds(m, s), sel_pivot(m, s, None)))
    })
    .arg("id", "string", "物体")
    .opt("sel", SEL.0, SEL.1, SEL.2)
    .opt("axis", "string", "\"y\"", "沿哪根轴弯")
    .opt("toward", "string", "\"x\"", "往哪根轴的正方向弯")
    .opt("deg", "number", "45", "一共弯几度")
    .ret(RET)
    .example(r#"{"id": "pipe", "deg": 90}"#);

    reg.command("mesh.tint", "给物体的顶点色刷一个颜色(乘在底色上)", |ctx, a| {
        let c = args::color(a, "color", [1.0; 4])?;
        let sel = crate::sel::need(stage(ctx), args::s(a, "id", ""), a)?;
        edit(ctx, a, |m| {
            let b = [crate::color::to_byte(c[0]), crate::color::to_byte(c[1]), crate::color::to_byte(c[2]), (c[3] * 255.0 + 0.5) as u8];
            match sel {
                None => m.col.fill(b),
                Some(s) => {
                    let w = s.weights(m);
                    for (col, w) in m.col.iter_mut().zip(w) {
                        *col = core::array::from_fn(|k| (col[k] as f32 + (b[k] as f32 - col[k] as f32) * w + 0.5) as u8);
                    }
                }
            }
            Ok(())
        })
    })
    .arg("id", "string", "物体")
    .opt("sel", SEL.0, SEL.1, SEL.2)
    .arg("color", "[number, number, number] | string", "颜色:[r, g, b](线性 0 … 1)或 \"#rrggbb\"")
    .ret(RET)
    .example(r##"{"id": "leaf", "color": "#6a8f3c"}"##);
}
