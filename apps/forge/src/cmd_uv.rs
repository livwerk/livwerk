use crate::args;
use crate::cmd_mesh::brief;
use crate::stage::stage;
use crate::unwrap;
use engine_api::{Registry, json};
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, topo};
use std::collections::{BTreeMap, HashMap};

pub fn positions(m: &Mesh, by_mat: bool) -> (Vec<V3>, Vec<[u32; 3]>, Vec<u32>) {
    let w = topo::weld(&m.pos, 0.0);
    let mut ids: BTreeMap<(u32, u16), u32> = BTreeMap::new();
    let mut pos = Vec::new();
    let (mut tris, mut orig) = (Vec::new(), Vec::new());
    for t in 0..m.nt() {
        let mat = if by_mat { m.tri_mat[t] } else { 0 };
        let tri = m.tri(t).map(|v| {
            let key = (w.class[v], mat);
            *ids.entry(key).or_insert_with(|| {
                pos.push(m.pos[v]);
                (pos.len() - 1) as u32
            })
        });
        if tri[0] != tri[1] && tri[1] != tri[2] && tri[0] != tri[2] {
            tris.push(tri);
            orig.push(t as u32);
        }
    }
    (pos, tris, orig)
}

pub fn rebuild(orig: &Mesh, tri_orig: &[u32], corner_uv: &[[V2; 3]], into_uv2: bool) -> Mesh {
    let mut out = orig.clone();
    out.idx.clear();
    out.tri_mat.clear();
    if into_uv2 && out.uv2.is_empty() {
        out.uv2 = vec![[0.0; 2]; out.nv()];
    }
    let nv = orig.nv();
    let mut first: Vec<Option<[u32; 2]>> = vec![None; nv];
    let mut more: HashMap<(u32, [u32; 2]), u32> = HashMap::new();
    for (pt, &ot) in tri_orig.iter().enumerate() {
        let mut ids = [0u32; 3];
        for c in 0..3 {
            let ov = orig.idx[ot as usize * 3 + c];
            let uv = corner_uv[pt][c];
            let bits = uv.map(|x| (x + 0.0).to_bits());
            let id = match first[ov as usize] {
                None => {
                    first[ov as usize] = Some(bits);
                    ov
                }
                Some(b) if b == bits => ov,
                Some(_) => *more.entry((ov, bits)).or_insert_with(|| out.push_copy(ov)),
            };
            if into_uv2 { out.uv2[id as usize] = uv } else { out.uv[id as usize] = uv }
            ids[c] = id;
        }
        out.push_tri(ids[0], ids[1], ids[2], orig.tri_mat[ot as usize]);
    }
    out.compact();
    out
}

pub fn register(reg: &mut Registry) {
    reg.command("uv.unwrap", "自动展 UV:切成朝向相近的图块、每块保角摊平、排进一张方图(贴图密度处处一样)。缺省:原来的 UV 丢掉、多种材质并成一种(名字 = 物体名)、法线按折角重算,蒙皮 / 形态键 / 自定义量重投影过来;keep_mats = 每个面留着自己的材质(图块不跨材质)、法线和别的通道原样;into = \"uv2\" 展进第 2 套 UV(烘遮蔽 / 光照图用),第 1 套不动", |ctx, a| {
        let id = args::s(a, "id", "");
        let (keep, into) = (args::b(a, "keep_mats", false), args::s(a, "into", "uv"));
        if !["uv", "uv2"].contains(&into) {
            return Err(args::bad("into", "must be \"uv\" or \"uv2\"", &a["into"]));
        }
        let ob = stage(ctx).obj_mut(id)?;
        if crate::studio::on() && into == "uv" && ob.mesh.nt() >= crate::fastuv::BIG {
            let u = crate::fastuv::atlas(&ob.mesh, keep, args::u(a, "size", 2048).clamp(64, 8192), args::u(a, "pad", 4), 75.0);
            ob.mesh = u.mesh;
            if !keep {
                ob.mesh.mats = vec![id.to_string()];
                ob.mesh.tri_mat.iter_mut().for_each(|x| *x = 0);
            }
            let mut out = brief(id, &ob.mesh);
            (out["into"], out["mats"], out["charts"], out["texels_per_m"]) = (json!(into), json!(ob.mesh.mats), json!(u.charts), json!(u.density));
            return Ok(out);
        }
        let (pos, tris, orig) = if keep || into == "uv2" { positions(&ob.mesh, keep) } else { let (p, t) = unwrap::to_positions(&ob.mesh, 0.0); (p, t, Vec::new()) };
        let size = args::u(a, "size", 2048).clamp(64, 8192);
        let u = unwrap::unwrap(&pos, &tris, &unwrap::Opts { mat: id, cone_deg: args::f(a, "cone", 75.0), min_tris: args::u(a, "min_tris", 12) as usize, size, pad: args::u(a, "pad", 4), crease_deg: args::f(a, "crease", 50.0), relax: args::u(a, "relax", 6).min(100) });
        let mut carried = json!(null);
        if keep || into == "uv2" {
            ob.mesh = rebuild(&ob.mesh, &orig, &u.corner_uv, into == "uv2");
        } else {
            let old = core::mem::replace(&mut ob.mesh, u.mesh);
            if crate::carry::worth(&old) {
                let c = crate::carry::carry(&old, &mut ob.mesh, &crate::carry::What::default());
                carried = json!({"skin": c.skin, "morphs": c.morphs, "farthest_mm": c.farthest * 1000.0});
            }
        }
        let mut out = brief(id, &ob.mesh);
        out["into"] = json!(into);
        out["mats"] = json!(ob.mesh.mats);
        out["charts"] = json!(u.charts);
        out["small_charts"] = json!(u.small);
        out["conformal"] = json!(u.conformal);
        out["fill"] = json!(u.fill);
        out["texels_per_m"] = json!(u.density);
        out["stretch"] = json!([u.stretch.0, u.stretch.1]);
        out["flipped"] = json!(u.flips);
        out["carried"] = carried;
        Ok(out)
    })
    .arg("id", "string", "物体")
    .opt("keep_mats", "boolean", "false", "每个面留着自己的材质(各材质的图块分开,排在同一张图里);法线、蒙皮、形态键原样")
    .opt("into", "string", "\"uv\"", "\"uv\" = 第 1 套(贴图用);\"uv2\" = 第 2 套(遮蔽、光照图;第 1 套不动)")
    .opt("cone", "number", "75", "一块里的面离这一块的平均朝向至多多少度(越大块越少、拉伸越大)")
    .opt("min_tris", "number", "12", "比这还小的块并进邻居")
    .opt("size", "number", "2048", "贴图边长(排版和留边按它算)")
    .opt("pad", "number", "4", "块和块之间留几个纹素")
    .opt("relax", "number", "6", "切图块之前把形状抹平几遍来量朝向(细碎的起伏不把块切碎;0 = 不抹)")
    .opt("crease", "number", "50", "缺省做法里重算法线的硬边门槛")
    .ret("{id: string, verts: number, tris: number, into: string, mats: string[], charts: number, conformal: number, fill: number, texels_per_m: number, stretch: [number, number], carried: object | null}")
    .example(r#"{"id": "low", "size": 2048}"#);

    reg.command("uv.facet", "没有方向的料(颗粒、裂纹)铺在弯的面上:按 26 个朝向分块投影,块和块沿着边对齐,拉长不超过一成多;平的照 uv.box", |ctx, a| {
        let id = args::s(a, "id", "");
        let from = args::floats(a, "from");
        let from = [from.first().copied().unwrap_or(0.0), from.get(1).copied().unwrap_or(0.0)];
        let st = stage(ctx);
        let tile = st.obj(id)?.mesh.mats.iter().find_map(|m| st.tiles.get(m).copied()).unwrap_or([1.0; 2]);
        let m = &mut st.obj_mut(id)?.mesh;
        let Some(mut corner) = Some(&*m).filter(|m| crate::facet_uv::bent(m)).and_then(|m| crate::facet_uv::lay(m, from)) else { return Ok(json!({"id": id, "bent": false})) };
        corner.iter_mut().flatten().for_each(|p| *p = [p[0] / tile[0], p[1] / tile[1]]);
        let all: Vec<u32> = (0..m.nt() as u32).collect();
        *m = rebuild(m, &all, &corner, false);
        Ok(json!({"id": id, "bent": true}))
    }).open().inner();

    reg.command("uv.drape", "把布摊平了铺上去:弯的面先展平,纹路处处一样大,经线朝 to;turn 转几度,flip 左右镜像,vee 从中线往两边对成人字(零件的 drape 用的)", |ctx, a| {
        let id = args::s(a, "id", "");
        let st = stage(ctx);
        let tile = st.obj(id)?.mesh.mats.iter().find_map(|m| st.tiles.get(m).copied()).unwrap_or([1.0; 2]);
        let want = crate::laid::Want { to: norm_or(args::v3(a, "to", Y)?, Y), turn: args::f(a, "turn", 0.0), flip: args::b(a, "flip", false), vee: args::b(a, "vee", false), crease: args::f(a, "crease", 50.0) };
        let m = &mut st.obj_mut(id)?.mesh;
        let (mut corner, told) = crate::laid::lay(m, &want);
        corner.iter_mut().flatten().for_each(|p| *p = [p[0] / tile[0], p[1] / tile[1]]);
        let all: Vec<u32> = (0..m.nt() as u32).collect();
        *m = rebuild(m, &all, &corner, false);
        Ok(json!({"id": id, "charts": told.charts, "pull": told.pull, "closed": told.closed}))
    }).open().inner();

    reg.command("uv.picture", "一张图正好铺满正面:沿最薄的那个轴投影,UV 从 0 到 1(look 的 image 用的)", |ctx, a| {
        let id = args::s(a, "id", "");
        let ob = stage(ctx).obj_mut(id)?;
        let (lo, hi) = ob.mesh.bounds();
        let s = sub(hi, lo).map(|x| x.max(1e-9));
        let k = (0..3).min_by(|x, y| s[*x].total_cmp(&s[*y])).expect("三个轴");
        for v in 0..ob.mesh.nv() {
            let p = ob.mesh.pos[v];
            let up = (hi[1] - p[1]) / s[1];
            ob.mesh.uv[v] = match k {
                0 => [(p[2] - lo[2]) / s[2], up],
                1 => [(hi[0] - p[0]) / s[0], (p[2] - lo[2]) / s[2]],
                _ => [(hi[0] - p[0]) / s[0], up],
            };
        }
        Ok(brief(id, &ob.mesh))
    })
    .arg("id", "string", "物体")
    .ret("{id: string, verts: number, tris: number, min: [number, number, number], max: [number, number, number]}");

    reg.command("uv.box", "方盒投影的 UV(平铺用):每个三角形按法线最朝哪个轴,投到和它垂直的那个平面上,size 米 = 一个 UV 单位 —— 墙面、地面上的平铺贴图密度处处一样、不拉伸。\
         缺省放进第 2 套(独有图集在第 1 套、第 2 套给引擎 std3d 的平铺细节层:detail.tile = 每个 UV 单位平铺几遍),原来的 UV 不动;顶点只在投影方向变了的地方拆开", |ctx, a| {
        let id = args::s(a, "id", "");
        let into = args::s(a, "into", "uv2");
        if !["uv", "uv2"].contains(&into) {
            return Err(args::bad("into", "must be \"uv\" or \"uv2\"", &a["into"]));
        }
        let size = args::f(a, "size", 1.0);
        if !(size > 1e-4 && size.is_finite()) {
            return Err(args::bad("size", "must be positive (meters)", &a["size"]));
        }
        let st = stage(ctx);
        let own = a["size"].is_null();
        let grain = ["x", "y", "z"].iter().position(|g| *g == args::s(a, "grain", ""));
        let from = args::floats(a, "from");
        let from = [from.first().copied().unwrap_or(0.0), from.get(1).copied().unwrap_or(0.0)];
        let tiles: Vec<[f32; 2]> = st.obj(id)?.mesh.mats.iter().map(|m| st.tiles.get(m).filter(|_| own).map_or([size; 2], |t| [t[0], -t[1]])).collect();
        let ob = st.obj_mut(id)?;
        let m = &ob.mesh;
        let mut corner = Vec::with_capacity(m.nt());
        let mut axes = [0usize; 3];
        for t in 0..m.nt() {
            let p = m.tri(t).map(|v| m.pos[v]);
            let n = cross(sub(p[1], p[0]), sub(p[2], p[0]));
            let k = (0..3).max_by(|x, y| n[*x].abs().total_cmp(&n[*y].abs()).then(y.cmp(x))).expect("三个轴");
            axes[k] += 1;
            let (i, j) = match grain {
                Some(g) if g != k => (3 - g - k, g),
                _ => [(2, 1), (0, 2), (0, 1)][k],
            };
            let s = if n[k] < 0.0 && k != 1 { -1.0 } else { 1.0 };
            let k = tiles[m.tri_mat[t] as usize];
            corner.push(p.map(|q| [s * q[i] / k[0] + from[0], q[j] / k[1] + from[1]]));
        }
        let all: Vec<u32> = (0..m.nt() as u32).collect();
        ob.mesh = rebuild(&ob.mesh, &all, &corner, into == "uv2");
        let mut out = brief(id, &ob.mesh);
        out["into"] = json!(into);
        out["size"] = json!(size);
        out["faces_by_axis"] = json!(axes);
        Ok(out)
    })
    .arg("id", "string", "物体")
    .opt("into", "string", "\"uv2\"", "\"uv2\" = 第 2 套(缺省;第 1 套不动)、\"uv\" = 第 1 套")
    .opt("size", "number", "材质记着的平铺尺寸(tex.surface / tex.from_image 出的),没有就 1", "多少米 = 一个 UV 单位")
    .opt("grain", "string", "无", "木纹、拉丝顺着哪个轴走:\"x\"、\"y\" 或 \"z\"(贴图的 v 方向对准它;端头那两面照常)")
    .opt("from", "[number, number]", "[0, 0]", "整体错开多少个 UV 单位(几个一样的零件各错开一点,花纹就不重样)")
    .ret("{id: string, verts: number, tris: number, into: string, size: number, faces_by_axis: [number, number, number]}")
    .example(r#"{"id": "wall", "size": 1}"#);

    reg.command("uv.fit", "圆的、弯的物体自己带的 UV 换成按材质的平铺尺寸:绕一圈正好铺整数遍,接缝对得上", |ctx, a| {
        let id = args::s(a, "id", "");
        let (span, from, flat, cross) = (args::floats(a, "span"), args::f(a, "from", 0.0), args::b(a, "caps", false), args::b(a, "cross", false));
        let st = stage(ctx);
        let tile = st.obj(id)?.mesh.mats.iter().find_map(|m| st.tiles.get(m).copied()).unwrap_or([1.0; 2]);
        let m = &mut st.obj_mut(id)?.mesh;
        let most = m.uv.iter().map(|u| u[0]).fold(1e-6f32, f32::max);
        let (wide, high) = (span.first().copied().unwrap_or(1.0) * most, span.get(1).copied().unwrap_or(1.0));
        let (one, two) = if cross { (tile[1], tile[0]) } else { (tile[0], tile[1]) };
        let k = if args::b(a, "plain", false) { 1.0 / one } else { (wide / one).round().max(1.0) / most };
        let lay = |u: [f32; 2]| { let (x, y) = (u[0] * k, u[1] * high / two + from); if cross { [y, x] } else { [x, y] } };
        let corner: Vec<[[f32; 2]; 3]> = (0..m.nt()).map(|t| {
            let (v, p) = (m.tri(t), m.tri_pos(t));
            let level = flat && (p[0][1] - p[1][1]).abs().max((p[0][1] - p[2][1]).abs()) < 1e-6;
            [0, 1, 2].map(|i| if level { [p[i][0] / tile[0] + from, p[i][2] / tile[1]] } else { lay(m.uv[v[i]]) })
        }).collect();
        let all: Vec<u32> = (0..m.nt() as u32).collect();
        *m = rebuild(m, &all, &corner, false);
        Ok(json!({"id": id, "around": k * most}))
    }).open().inner();

    reg.command("uv.swap", "两套 UV 对调(第 2 套没有时报错)", |ctx, a| {
        let id = args::s(a, "id", "");
        let ob = stage(ctx).obj_mut(id)?;
        if ob.mesh.uv2.is_empty() {
            return Err(engine_api::ApiError::bad_args(format!("Object {id} has no second UV set")).hint("Run uv.unwrap {into: \"uv2\"} first"));
        }
        let m = &mut ob.mesh;
        core::mem::swap(&mut m.uv, &mut m.uv2);
        Ok(brief(id, &ob.mesh))
    })
    .arg("id", "string", "物体")
    .ret("{id: string, verts: number, tris: number}")
    .example(r#"{"id": "lamp"}"#);

    reg.command("uv.drop", "去掉第 2 套 UV", |ctx, a| {
        let id = args::s(a, "id", "");
        let ob = stage(ctx).obj_mut(id)?;
        ob.mesh.uv2.clear();
        Ok(brief(id, &ob.mesh))
    })
    .arg("id", "string", "物体")
    .ret("{id: string, verts: number, tris: number}")
    .example(r#"{"id": "lamp"}"#);
}
