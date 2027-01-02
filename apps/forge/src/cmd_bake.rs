use crate::args;
use crate::stage::{Stage, stage};
use engine_api::{ApiError, Command, Ctx, Registry, Value, json};
use engine_core_mesh::v::*;
use engine_core_mesh::Mesh;

fn prep(st: &Stage, id: &str, a: &Value) -> Result<(Mesh, Vec<V2>, bool), ApiError> {
    let ob = st.obj(id)?;
    let mut m = ob.mesh.clone();
    m.transform(ob.xf);
    let uv2 = match args::s(a, "uv", "auto") {
        "uv" => false,
        "uv2" => true,
        "auto" => !m.uv2.is_empty(),
        _ => return Err(args::bad("uv", "must be \"uv\", \"uv2\" or \"auto\"", &a["uv"])),
    };
    if uv2 && m.uv2.is_empty() {
        return Err(ApiError::bad_args(format!("Object {id} has no second UV set")).hint("Run uv.unwrap {into: \"uv2\"} first"));
    }
    let uvs = if uv2 { m.uv2.clone() } else { m.uv.clone() };
    Ok((m, uvs, uv2))
}

fn occluders(st: &Stage, m: &Mesh, a: &Value) -> Result<Vec<[V3; 3]>, ApiError> {
    let mut soup: Vec<[V3; 3]> = (0..m.nt()).map(|t| m.tri_pos(t)).collect();
    for w in st.pick(&args::strs(a, "with")).ok().filter(|_| !args::strs(a, "with").is_empty()).unwrap_or_default() {
        let o = st.obj(&w)?;
        let mm = o.whole();
        soup.extend((0..mm.nt()).map(|t| mm.tri_pos(t)));
    }
    Ok(soup)
}

fn diag(m: &Mesh) -> f32 {
    let (lo, hi) = m.bounds();
    len(sub(hi, lo))
}

fn gray_opts(c: &mut Command) {
    c.arg("id", "string", "物体")
        .opt("uv", "string", "\"auto\"", "\"uv\" / \"uv2\" / \"auto\"(有第 2 套就用)")
        .opt("size", "number", "512", "贴图边长")
        .opt("into", "string", "id.<种类>", "存成哪张贴图")
        .opt("pad", "number", "4", "图块外面抹开几个纹素")
        .opt("samples", "number", "48", "ao / thickness:每个纹素打几条光线")
        .opt("reach", "number", "包围盒对角线的 1/4(ao)、1/2(thickness)", "ao / thickness:光线走多远(米)")
        .opt("with", "string[]", "", "ao / thickness:还有哪些物体挡光(地面、旁边的东西)")
        .opt("scale", "number", "0.05", "curvature:曲率半径多少米时到头")
        .opt("smooth", "number", "2", "curvature:沿网格抹匀几遍")
        .opt("attach", "boolean", "true", "ao:挂到物体的各个材质上")
        .ret("{id: string, tex: string, size: [number, number], uv: string, mean: number, reach: number, attached: string[]}")
        .example(r#"{"id": "lamp", "size": 512}"#);
}

fn bake_gray(ctx: &mut Ctx, a: &Value, kind: &str) -> Result<Value, ApiError> {
    let st = stage(ctx);
    let id = args::s(a, "id", "").to_string();
    let (m, uvs, uv2) = prep(st, &id, a)?;
    let size = args::u(a, "size", 512).clamp(16, 8192);
    let pad = args::u(a, "pad", 4);
    let reach = if a["reach"].is_number() { args::pos(a, "reach", 0.1)? } else { diag(&m) * if kind == "ao" { 0.25 } else { 0.5 } };
    let samples = args::u(a, "samples", 48).clamp(1, 4096);
    let (tex, mean) = match kind {
        "ao" => crate::bake2::ao(&m, &uvs, &occluders(st, &m, a)?, size, pad, samples, reach),
        "thickness" => crate::bake2::thickness(&m, &uvs, &occluders(st, &m, a)?, size, pad, samples, reach),
        _ => crate::bake2::curvature(&m, &uvs, size, pad, args::pos(a, "scale", 0.05)?, args::u(a, "smooth", 2).min(50)),
    };
    let into = args::s(a, "into", "").to_string();
    let name = if into.is_empty() { format!("{id}.{kind}") } else { into };
    st.texs.insert(name.clone(), std::sync::Arc::new(tex));
    let mut attached = Vec::new();
    if kind == "ao" && args::b(a, "attach", true) {
        for mn in st.obj(&id)?.mesh.mats.clone() {
            let mut mt = st.mat(&mn);
            (mt.ao_tex, mt.ao_uv2) = (Some(name.clone()), uv2);
            st.mats.insert(mn.clone(), mt);
            attached.push(mn);
        }
    }
    Ok(json!({"id": id, "tex": name, "size": [size, size], "uv": if uv2 { "uv2" } else { "uv" }, "mean": mean, "reach": reach, "attached": attached}))
}

fn bake_project(ctx: &mut Ctx, a: &Value) -> Result<Value, ApiError> {
    let st = stage(ctx);
    let id = args::s(a, "id", "").to_string();
    let (m, uvs, _) = prep(st, &id, &json!({"uv": "uv"}))?;
    let vs = a["views"].as_array().filter(|v| !v.is_empty()).ok_or_else(|| ApiError::bad_args("needs views: pictures with cameras"))?;
    let mut views = Vec::new();
    for (k, v) in vs.iter().enumerate() {
        if let Some(n) = v["ref"].as_str() {
            let r = crate::cmd_ref::get(st, n)?;
            views.push(crate::project::View { name: n.to_string(), img: engine_assets::img::Rgba { width: r.img.w, height: r.img.h, data: r.img.px.clone() }, depth: None, eye: r.cam.pos, target: madd(r.cam.pos, r.cam.fwd, 1.0), up: r.cam.up, fov_y: engine_core_base::fm::atanf(r.cam.tan_half).to_degrees() * 2.0 });
            continue;
        }
        let load = |key: &str| -> Result<engine_assets::img::Rgba, ApiError> {
            let p = args::path(v, key)?;
            let bytes = std::fs::read(&p).map_err(|e| crate::cmd_io::io_err("read image", &p, e))?;
            engine_assets::img::decode(&bytes).map_err(|e| ApiError::new("bad_file", e).with("path", p.display().to_string()))
        };
        let depth = if v["depth"].is_string() {
            let r: Vec<f32> = v["depth_range"].as_array().map(|x| x.iter().filter_map(|n| n.as_f64()).map(|n| n as f32).collect()).unwrap_or_default();
            if r.len() != 2 || r[1] <= r[0] {
                return Err(args::bad("depth_range", "needs [near, far], the range of the depth picture", &v["depth_range"]));
            }
            Some(crate::project::depth_map(&load("depth")?, r[0], r[1], args::f(v, "edge", 0.03)))
        } else {
            None
        };
        views.push(crate::project::View { name: v["name"].as_str().map_or(format!("view{k}"), str::to_string), img: load("image")?, depth, eye: args::v3(v, "eye", [0.0, 0.0, -3.0])?, target: args::v3(v, "target", [0.0; 3])?, up: args::v3(v, "up", Y)?, fov_y: args::f(v, "fov_y", 35.0).clamp(1.0, 170.0) });
    }
    let o = crate::project::Opts { size: args::u(a, "size", 1024).clamp(16, 8192), power: args::f(a, "power", 4.0).max(0.0), cover: args::f(a, "cover", 0.05).max(1e-4), tol: args::f(a, "tol", 0.02).max(0.0), harmonize: args::b(a, "harmonize", true), pad: args::u(a, "pad", 12) };
    let r = crate::project::project(&m, &uvs, &occluders(st, &m, a)?, &views, &o);
    let into = args::s(a, "into", "").to_string();
    let name = if into.is_empty() { format!("{id}.proj") } else { into };
    st.texs.insert(name.clone(), std::sync::Arc::new(r.tex));
    st.texs.insert(format!("{name}.cover"), std::sync::Arc::new(r.cover));
    let mut attached = Vec::new();
    if args::b(a, "attach", true) {
        for mn in st.obj(&id)?.mesh.mats.clone() {
            let mut mt = st.mat(&mn);
            mt.base_tex = Some(name.clone());
            mt.base = [1.0; 4];
            st.mats.insert(mn.clone(), mt);
            attached.push(mn);
        }
    }
    let gains: serde_json::Map<String, Value> = r.gains.iter().map(|(n, g)| (n.clone(), json!(g))).collect();
    Ok(json!({"id": id, "tex": name, "cover_tex": format!("{name}.cover"), "size": [o.size, o.size], "texels": r.texels, "covered_area": r.covered_area, "blended_share": r.blended_share, "gains": gains, "attached": attached}))
}

fn bake_relief(ctx: &mut Ctx, a: &Value) -> Result<Value, ApiError> {
    let st = stage(ctx);
    let id = args::s(a, "id", "").to_string();
    let (m, uvs, _) = prep(st, &id, &json!({"uv": "uv"}))?;
    let tname = match args::s(a, "tex", "") { "" => format!("{id}.proj"), s => s.to_string() };
    let base = st.tex(&tname)?.clone();
    if base.w != base.h {
        return Err(ApiError::bad_args(format!("Texture {tname} is {} × {}: it must be square, the size used to unwrap", base.w, base.h)));
    }
    let o = crate::relief::Opts { radius: args::u(a, "radius", 8).clamp(1, 256), strength: args::f(a, "strength", 2.0).max(0.0), invert: args::b(a, "invert", false), pad: args::u(a, "pad", 8) };
    let r = crate::relief::relief(&m, &uvs, &base, &o);
    let into = match args::s(a, "into", "") { "" => format!("{id}.relief"), s => s.to_string() };
    st.texs.insert(into.clone(), std::sync::Arc::new(r.normal));
    st.texs.insert(format!("{into}.height"), std::sync::Arc::new(r.height));
    let mut attached = Vec::new();
    if args::b(a, "attach", true) {
        for mn in st.obj(&id)?.mesh.mats.clone() {
            let mut mt = st.mat(&mn);
            mt.normal_tex = Some(into.clone());
            mt.put("surf.normal", 1.0);
            st.mats.insert(mn.clone(), mt);
            attached.push(mn);
        }
    }
    Ok(json!({"id": id, "tex": into, "height_tex": format!("{into}.height"), "size": [base.w, base.h], "texels": r.texels, "mean_tilt": r.mean_tilt, "attached": attached}))
}

pub fn register(reg: &mut Registry) {
    reg.command("bake.relief", "浮雕:从底色贴图(缺省 id.proj)推出法线贴图 into(缺省 id.relief)和高度图 into.height:比四周(radius 纹素内)暗的凹、亮的凸,invert 反过来。只改法线,不改轮廓和碰撞。attach = 挂到各材质的法线贴图上", |ctx, a| bake_relief(ctx, a))
        .arg("id", "string", "物体(第 1 套 UV 要和贴图对得上)")
        .opt("tex", "string", "id.proj", "从哪张底色贴图推")
        .opt("radius", "number", "8", "平均取多大的方块(纹素,半径):比它小的细节才算起伏")
        .opt("strength", "number", "2", "坡乘几倍(越大起伏越深;亮度差 0.05 的边在 2 倍时偏 39°)")
        .opt("invert", "boolean", "false", "亮的凹、暗的凸")
        .opt("pad", "number", "8", "图块外面往外涂几圈")
        .opt("into", "string", "id.relief", "法线贴图存成什么名字(高度图 = 它 + .height)")
        .opt("attach", "boolean", "true", "挂到物体各材质的法线贴图上")
        .ret("{id: string, tex: string, height_tex: string, size: [number, number], texels: number, mean_tilt: number, attached: string[]}")
        .example(r#"{"id": "wall", "strength": 2}"#);
    reg.command("bake.project", "把几张带相机的图(照片、设定图)投到物体第 1 套 UV 上,出底色图 into(缺省 id.proj)和覆盖图 into.cover。各张按正对程度的 power 次方加权;harmonize 先对齐各张的整体颜色;没一张看得到的地方从周围扩散补上。相机写法同 camera.look", |ctx, a| bake_project(ctx, a))
        .arg("id", "string", "物体(要有第 1 套 UV,不重叠)")
        .arg("views", "{ref?: string, image?: string, eye?: [number, number, number], target?: [number, number, number], up?: [number, number, number], fov_y?: number, name?: string, depth?: string, depth_range?: [number, number], edge?: number}[]", "几张图和各自的相机:ref = ref.solve 解好的那张(图和相机都用它的),或者自己给 image、eye、target、up、fov_y;depth_range 是 [近, 远]")
        .opt("size", "number", "1024", "贴图边长")
        .opt("power", "number", "4", "权重 = 正对程度的几次方(大 = 基本只用最正对的那张)")
        .opt("cover", "number", "0.05", "最大权重不到它的纹素算没看到,从周围扩散")
        .opt("tol", "number", "0.02", "给了深度图时:深度对得上的容差(米)")
        .opt("harmonize", "boolean", "true", "每张图的整体颜色先往已投上去的部分对齐")
        .opt("pad", "number", "12", "图块外面往外涂几圈")
        .opt("with", "string[]", "", "还有哪些物体会挡住视线")
        .opt("into", "string", "id.proj", "存成哪张贴图")
        .opt("attach", "boolean", "true", "挂到物体各材质的底色贴图上(底色乘数改成白)")
        .ret("{id, tex, cover_tex, size, texels, covered_area, blended_share, gains, attached}")
        .example(r#"{"id": "head", "views": [{"image": "front.png", "eye": [0, 1.6, -1], "target": [0, 1.6, 0], "fov_y": 30}]}"#);

    gray_opts(reg.command("bake.ao", "烘遮蔽图(凹处暗;从表面往外半球打光线,reach 米以内被挡住的占几成)到物体 id 的 UV 上(uv:auto = 有第 2 套就用第 2 套),存成贴图 into(缺省 id.ao);attach = 挂到物体的各个材质上当 occlusionTexture(引擎拿它压环境光)", |ctx, a| bake_gray(ctx, a, "ao")));
    gray_opts(reg.command("bake.thickness", "烘厚度图(往里半球打光线,穿出去走多远 ÷ reach;白 = 厚)到物体 id 的 UV 上,存成贴图 into(缺省 id.thickness):透光、次表面的强弱照它调", |ctx, a| bake_gray(ctx, a, "thickness")));
    gray_opts(reg.command("bake.curvature", "烘曲率图(0.5 = 平,往白 = 凸棱,往黑 = 凹缝;scale = 曲率半径多少米时到头)到物体 id 的 UV 上,存成贴图 into(缺省 id.curvature):做边角磨损、缝里积灰的遮罩", |ctx, a| bake_gray(ctx, a, "curvature")));

    reg.command("bake.pattern", "把物体材质里的程序纹样(std3d 的 pat.* 参数,mat.set 的 layers;引擎的实时画面和光追本来就画得出,这一条给要交到别的软件里的素材用)和底色贴图合成一张底色图(发光的另出一张自发光图;层里改了粗糙 / 金属的另出一张 std3d 数据图),烘到物体的第 1 套 UV 上;给这个物体另起一份材质 <id>.<材质名>(别的物体用的原材质不动),纹样拿掉、贴图挂上", |ctx, a| {
        let st = stage(ctx);
        let id = args::s(a, "id", "").to_string();
        let ob = st.obj(&id)?.clone();
        let mut world = ob.mesh.clone();
        world.transform(ob.xf);
        let (size, pad) = (args::u(a, "size", 1024).clamp(16, 8192), args::u(a, "pad", 4));
        let mut done = Vec::new();
        let mut mesh = ob.mesh.clone();
        for (mi, mn) in ob.mesh.mats.iter().enumerate() {
            let mt = st.mat(mn);
            if mt.layers().is_empty() {
                continue;
            }
            let bt = mt.base_tex.as_ref().and_then(|t| st.texs.get(t)).map(|t| t.as_ref());
            let et = mt.emit_tex.as_ref().and_then(|t| st.texs.get(t)).map(|t| t.as_ref());
            let (base, emit, mr) = crate::bake2::pattern(&ob.mesh, &world, mi as u16, &mt, bt, et, size, pad);
            let new = format!("{id}.{mn}");
            let mut m2 = mt.clone();
            m2.params.retain(|k, _| !k.starts_with("pat"));
            if let Some(d) = mr {
                st.texs.insert(format!("{new}.data"), std::sync::Arc::new(d));
                m2.data_tex = Some(format!("{new}.data"));
                m2.put("surf.rough_map", 1.0);
                m2.put("surf.metal", 1.0);
            }
            m2.base = [1.0, 1.0, 1.0, mt.base[3]];
            st.texs.insert(format!("{new}.base"), std::sync::Arc::new(base));
            m2.base_tex = Some(format!("{new}.base"));
            if let Some((e, peak)) = emit {
                st.texs.insert(format!("{new}.emit"), std::sync::Arc::new(e));
                m2.emit_tex = Some(format!("{new}.emit"));
                let _ = m2.set("surf.emit_rgb", &[peak; 3]);
            }
            st.mats.insert(new.clone(), m2);
            mesh.mats[mi] = new.clone();
            done.push(new);
        }
        if done.is_empty() {
            return Err(ApiError::bad_args(format!("No material of object {id} has a pattern or layers")).hint("mat.set {pattern: {...}} or {layers: [...]} gives something to bake"));
        }
        st.obj_mut(&id)?.mesh = mesh;
        Ok(json!({"id": id, "mats": done, "size": [size, size]}))
    })
    .arg("id", "string", "物体(要有像样的第 1 套 UV;没有先 uv.unwrap)")
    .opt("size", "number", "1024", "贴图边长")
    .opt("pad", "number", "4", "图块外面抹开几个纹素")
    .ret("{id: string, mats: string[], size: [number, number]}")
    .example(r#"{"id": "vase", "size": 1024}"#);

    reg.command("tex.save", "把一张贴图存成文件:.png,或 .ktx2(带全套缩小图;format = rgba8 不压 / bc7 块压缩,zlib 超压缩 / uastc 标准的 Basis Universal,别的软件也认;引擎都认)", |ctx, a| {
        let st = stage(ctx);
        let id = args::s(a, "id", "");
        let t = st.tex(id)?;
        let path = args::path(a, "path")?;
        let ktx = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("ktx2"));
        let bytes = if ktx {
            let f = match args::s(a, "format", "bc7") { "bc7" => crate::ktx::Format::Bc7, "rgba8" => crate::ktx::Format::Rgba8, "uastc" => crate::ktx::Format::Uastc, _ => return Err(args::bad("format", "must be bc7, uastc or rgba8", &a["format"])) };
            crate::ktx::write(t, f, args::b(a, "mips", true), args::b(a, "zlib", true)).map_err(|e| ApiError::new("internal", e))?
        } else {
            engine_assets::img::encode_png(&engine_assets::img::Rgba { width: t.w, height: t.h, data: t.px.clone() }).map_err(|e| ApiError::new("internal", e))?
        };
        crate::cmd_io::write_file(&path, &bytes)?;
        let back = engine_assets::img::decode(&bytes).map_err(|e| ApiError::new("internal", format!("The saved image cannot be read back: {e}")))?;
        let mse = back.data.iter().zip(&t.px).map(|(x, y)| (*x as f64 - *y as f64).powi(2)).sum::<f64>() / t.px.len().max(1) as f64;
        let psnr = if mse > 0.0 { 10.0 * (255.0f64 * 255.0 / mse).log10() } else { 99.0 };
        Ok(json!({"id": id, "path": path.display().to_string(), "bytes": bytes.len(), "psnr_db": psnr}))
    })
    .arg("id", "string", "贴图")
    .arg("path", "string", "存到哪(.png / .ktx2)")
    .opt("format", "string", "\"bc7\"", "ktx2:bc7(块压缩,每像素 1 字节)/ uastc(Basis Universal,载入时按显卡转成 BC7、ASTC 或 ETC2;各种软件都认)/ rgba8(不压)")
    .opt("mips", "boolean", "true", "ktx2:带缩小图")
    .opt("zlib", "boolean", "true", "ktx2:再用 zlib 压一遍")
    .ret("{id: string, path: string, bytes: number, psnr_db: number}")
    .readonly()
    .example(r#"{"id": "vase.base", "path": "out/vase_base.ktx2"}"#);
}
