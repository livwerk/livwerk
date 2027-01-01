use crate::args;
use crate::scene::RScene;
use crate::stage::{Tex, stage};
use crate::view::{self, Mode};
use crate::cam;
use engine_api::{ApiError, Registry, Value, json};
use engine_core_mesh::v::*;
use std::collections::BTreeMap;

pub fn io_err(what: &str, path: &std::path::Path, e: impl std::fmt::Display) -> ApiError {
    ApiError::new("io", format!("Cannot {what} {}: {e}", path.display())).with("path", path.display().to_string())
}

pub fn write_file(path: &std::path::Path, bytes: &[u8]) -> Result<(), ApiError> {
    crate::fence::write(path)?;
    put_file(path, bytes)
}

pub fn put_file(path: &std::path::Path, bytes: &[u8]) -> Result<(), ApiError> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| io_err("create directory", dir, e))?;
    }
    crate::runout::output::write(path, bytes).map_err(|e| io_err("write file", path, e))
}

pub fn save_png(path: &std::path::Path, t: &Tex) -> Result<usize, ApiError> {
    let bytes = engine_assets::img::encode_png(&engine_assets::img::Rgba { width: t.w, height: t.h, data: t.px.clone() }).map_err(|e| ApiError::new("internal", e))?;
    write_file(path, &bytes)?;
    Ok(bytes.len())
}

fn layer(m: &mut crate::stage::Mat, k: usize, p: &Value) -> Result<(), ApiError> {
    let kind = args::s(p, "kind", "fbm");
    let Some(ki) = engine_core_trace::mat::PATTERN_KINDS.iter().position(|x| *x == kind) else {
        return Err(args::bad("layers", "kind must be fbm (clouds), cells (patches), veins, bands, up (upward faces: snow or moss) or height", p));
    };
    let c = args::color(p, "color", [1.0, 0.8, 0.3, 1.0])?;
    let (lo, hi) = if kind == "up" { (0.5, 0.9) } else { (0.0, 1.0) };
    let mut put = |what: &str, v: &[f32]| m.set(&format!("pat{k}.{what}"), v).map_err(|e| ApiError::bad_args(e));
    put("kind", &[ki as f32])?;
    put("scale", &[args::f(p, "scale", 4.0)])?;
    put("seed", &[args::u(p, "seed", 1) as f32])?;
    put("color", &[c[0], c[1], c[2]])?;
    put("mix", &[args::f(p, "mix", 1.0)])?;
    put("emit", &[args::f(p, "emit", 0.0)])?;
    put("lo", &[args::f(p, "lo", lo)])?;
    put("hi", &[args::f(p, "hi", hi)])?;
    put("rough", &[p["rough"].as_f64().map_or(-1.0, |v| v as f32)])?;
    put("metal", &[p["metal"].as_f64().map_or(-1.0, |v| v as f32)])
}

pub fn register(reg: &mut Registry) {
    reg.command("mat.set", "定一种材质(只改给了的项;新材质是中灰)。和游戏同一套:底色、贴图、镂空、双面,加标准受光(std3d)的参数 set(look.params {style: \"std3d\"} 列全部)。实时画面、film.render、存 GLB 都照它。贴图给 tex.load / tex.make 起的名字", |ctx, a| {
        let name = args::s(a, "name", "");
        let st = stage(ctx);
        let mut m = st.mat(name);
        if let Some(k) = a["kind"].as_str() {
            if !crate::material::KINDS.iter().any(|x| x.0 == k) {
                return Err(args::bad("kind", "must be generic, skin, face, eye, mouth, hair or cloth", &a["kind"]));
            }
            m.kind = k.to_string();
        }
        m.base = args::color(a, "color", m.base)?;
        for (key, slot) in [("tex", &mut m.base_tex), ("normal", &mut m.normal_tex), ("data", &mut m.data_tex), ("emit_tex", &mut m.emit_tex), ("ao", &mut m.ao_tex)] {
            if let Some(t) = a[key].as_str() {
                if t.is_empty() {
                    *slot = None;
                } else {
                    st.tex(t)?;
                    *slot = Some(t.to_string());
                }
            }
        }
        if let Some(t) = a["mr"].as_str().filter(|t| !t.is_empty()) {
            let d = crate::datatex::from_mr(st, t, m.ao_tex.as_deref())?;
            m.data_tex = Some(d);
            m.put("surf.rough_map", 1.0);
            m.put("surf.metal", 1.0);
        }
        if let Some(t) = a["tile"].as_f64().filter(|t| *t > 0.0) {
            st.tiles.insert(name.to_string(), [t as f32; 2]);
        }
        m.two_sided = args::b(a, "two_sided", m.two_sided);
        m.alpha = match a["alpha"].as_str() {
            None => match m.alpha {
                crate::stage::Alpha::Mask(c) => crate::stage::Alpha::Mask(args::f(a, "cutoff", c)),
                x => x,
            },
            Some("opaque") => crate::stage::Alpha::Opaque,
            Some("mask") => crate::stage::Alpha::Mask(args::f(a, "cutoff", 0.5)),
            Some("blend") => crate::stage::Alpha::Blend,
            _ => return Err(args::bad("alpha", "must be \"opaque\", \"mask\" or \"blend\"", &a["alpha"])),
        };
        if a["alpha"].is_string() || a["cutoff"].is_number() {
            m.params.remove("hair.cut");
            m.params.remove("shadow.cut");
        }
        for (k, v) in a["set"].as_object().into_iter().flatten() {
            let vals: Vec<f32> = match v {
                Value::String(_) => {
                    let c = args::color(&json!({"c": v}), "c", [0.0; 4])?;
                    vec![c[0], c[1], c[2]]
                }
                Value::Array(x) => x.iter().filter_map(|n| n.as_f64().map(|n| n as f32)).collect(),
                _ => v.as_f64().map(|n| n as f32).into_iter().collect(),
            };
            if v.is_null() {
                m.params.remove(k);
                continue;
            }
            m.set(k, &vals).map_err(|e| ApiError::bad_args(e).with("param", k.clone()).hint("Use look.params {style: \"std3d\"} to list parameters"))?;
        }
        for (k, _) in a["game"].as_object().into_iter().flatten() {
            m.params.insert(k.clone(), args::floats(&a["game"], k));
        }
        for (k, v) in a["mul"].as_object().into_iter().flatten() {
            let f = v.as_f64().ok_or_else(|| args::bad("mul", "requires numeric multipliers", v))? as f32;
            let now: Vec<f32> = m.get(k).iter().map(|x| x * f).collect();
            m.set(k, &now).map_err(|e| ApiError::bad_args(e).with("param", k.clone()))?;
        }
        if let Some(l) = a["layers"].as_array() {
            if l.len() > engine_core_trace::mat::LAYERS {
                return Err(args::bad("layers", "at most 3 layers", &a["layers"]));
            }
            m.params.retain(|k, _| !k.starts_with("pat"));
            m.put("pat.n", l.len() as f32);
            for (k, p) in l.iter().enumerate() {
                layer(&mut m, k, p)?;
            }
        }
        st.mats.insert(name.to_string(), m);
        Ok(json!({"name": name}))
    })
    .arg("name", "string", "材质名(造形命令的 mat)")
    .opt("kind", "string", "不改(初值 generic)", "材质种类:generic / skin / face / eye / mouth / hair / cloth(和引擎的 material.set {kind} 一样:定用哪个画法、套预设的哪一段)")
    .opt("color", "[number, number, number] | string", "不改", "底色:[r, g, b](线性 0 … 1)或 \"#rrggbb\"")
    .opt("tex", "string", "不改", "底色贴图(给空串 = 拿掉)")
    .opt("normal", "string", "不改", "法线贴图(切线空间,绿朝上;强度是参数 surf.normal)")
    .opt("data", "string", "不改", "std3d 的数据图(线性):r 粗糙(surf.rough_map = 1 时读)、g 清漆的强度(surf.coat_map)、b 凹处、a 金属(乘 surf.metal)")
    .opt("mr", "string", "无", "glTF 口径的粗糙(G)金属(B)贴图:换成一张数据图(和引擎载入 GLB 同一个拼法)挂到 data,并设 surf.rough_map = 1、surf.metal = 1")
    .opt("emit_tex", "string", "不改", "自发光贴图(乘参数 surf.emit_rgb)")
    .opt("ao", "string", "不改", "遮蔽图(R 通道;存 GLB 时写 occlusionTexture,引擎拿它压环境光)")
    .opt("alpha", "string", "不改(初值 opaque)", "opaque、mask(镂空)、blend(半透明)")
    .opt("tile", "number", "不改", "贴图一张铺多少米(uv.box 照它铺)")
    .opt("cutoff", "number", "0.5", "mask 的门槛(已经是 mask 的材质单给它也改;存 GLB 时一并写成 std3d 的 hair.cut / shadow.cut)")
    .opt("two_sided", "boolean", "不改(初值 false)", "两面都画")
    .opt("set", "Record<string, number | number[] | string | null>", "无", "std3d 的参数,按全名,常用的:surf.rough、surf.metal、surf.coat、surf.sheen、surf.emit_rgb、surf.transmit、surf.ior、surf.trans(透光)、surf.normal、spec.strength。全部见 look.params。颜色给 [r, g, b] 或 \"#rrggbb\";null = 回到缺省")
    .opt("game", "Record<string, number | number[]>", "无", "游戏自己着色器的参数,原样写进 GLB 的 extras.std3d.params")
    .opt("mul", "Record<string, number>", "无", "把 std3d 参数现在的值乘几倍(在 set 之后算;颜色三个通道一起乘):{\"surf.emit_rgb\": 3}")
    .opt("layers", "{kind?: string, scale?: number, seed?: number, color?: [number, number, number] | string, mix?: number, emit?: number, lo?: number, hi?: number, rough?: number, metal?: number}[]", "不改", "程序纹样(至多 3 层,写成 std3d 的 pat.n、pat<k>.*;实时画面和光追都画得出):每层一个遮罩(fbm / cells / veins / bands 按表面的位置算,up = 朝上的面、height = 按高度,lo / hi 是门槛),遮罩处底色往 color 混 mix、粗糙 / 金属往给的值混、另加 emit 倍的自发光;给空表 = 拿掉")
    .ret("{name: string}")
    .example(r##"{"name": "brass", "color": "#b08d57", "set": {"surf.metal": 1, "surf.rough": 0.35}}"##);

    reg.command("tex.load", "读一张图(PNG / JPG / KTX2 / DDS / TGA)当贴图。DDS 的双通道法线(ATI2 / BC5)自动由 RG 补出 B", |ctx, a| {
        let path = args::path(a, "path")?;
        let bytes = std::fs::read(&path).map_err(|e| io_err("read file", &path, e))?;
        let mut im = crate::imgfile::decode(&bytes, &path).map_err(|e| ApiError::new("bad_file", e).with("path", path.display().to_string()))?;
        let dx = match args::s(a, "normal", "") { "" | "gl" => false, "dx" => true, _ => return Err(args::bad("normal", "must be gl or dx", &a["normal"])) };
        if dx || im.two_channel {
            crate::imgfile::fix_normal(&mut im.px, dx, im.two_channel);
        }
        let id = args::s(a, "id", "");
        let t = crate::imgfile::shrink(Tex { w: im.w, h: im.h, px: im.px, srgb: args::b(a, "srgb", true) }, args::u(a, "max", 0));
        let size = [t.w, t.h];
        stage(ctx).texs.insert(id.to_string(), std::sync::Arc::new(t));
        Ok(json!({"id": id, "size": size}))
    })
    .arg("id", "string", "贴图名")
    .arg("path", "string", "图片文件")
    .opt("srgb", "boolean", "true", "颜色贴图给 true;法线、粗糙金属这类数据贴图给 false")
    .opt("normal", "string", "gl", "法线贴图的口径:gl = 绿朝上(glTF、引擎),原样用;dx = 绿朝下(DirectX),读进来时取反")
    .opt("max", "number", "0", "最长边封到多少像素(一半一半地缩;0 = 不封)")
    .ret("{id: string, size: [number, number]}")
    .example(r#"{"id": "wood", "path": "art/wood.png"}"#);

    reg.command("file.save", "把物体(连同材质、贴图、骨架、动作、刚体、高斯)存成 GLB,引擎直接能读。.fmesh = 引擎的成品格式,载入快得多,只装不会动的场景模型;存进同级的 fmesh/,游戏里照旧写 .glb 的名字。.obj = OBJ + MTL + 底色 PNG,只有网格和材质;.stl / .3mf 给 3D 打印,只有网格,缺省毫米,不封闭的不存(check: false 才存)", |ctx, a| {
        let (sun, lamps) = if args::b(a, "lights", false) { crate::runtime::written(ctx) } else { (None, Vec::new()) };
        let st = stage(ctx);
        let ids = st.pick(&args::strs(a, "ids"))?;
        let path = args::path(a, "path")?;
        let ext = path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).unwrap_or_default();
        if ext == "stl" || ext == "3mf" {
            let (scale, unit) = crate::print::unit_scale(args::s(a, "units", "mm")).ok_or_else(|| args::bad("units", "must be mm, cm, m or inch", &a["units"]))?;
            if args::b(a, "check", true) {
                for id in &ids {
                    let r = engine_core_mesh::check::check(&st.objs[id].mesh, 1e-5);
                    if !r.closed() || r.nonmanifold_edges > 0 {
                        return Err(ApiError::new("check_failed", format!("{id} is not a closed solid: {} open edges and {} edges shared by at least three faces", r.boundary_edges, r.nonmanifold_edges))
                            .hint("Slicers require a closed solid. Inspect with mesh.check {solid: true}, repair with mesh.weld or export with check: false"));
                    }
                }
            }
            let parts = crate::print::parts(st, &ids);
            let scale = match a["fit"].as_f64() {
                Some(mm) if mm > 0.0 => {
                    let (lo, hi) = parts.iter().flat_map(|p| p.tris.iter().flatten()).fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| (vmin(l, *p), vmax(h, *p)));
                    let e = sub(hi, lo);
                    mm as f32 * scale / 1000.0 / e[0].max(e[1]).max(e[2]).max(1e-9)
                }
                Some(_) => return Err(args::bad("fit", "must be positive (mm)", &a["fit"])),
                None => scale,
            };
            let bytes = if ext == "stl" { crate::print::stl(&parts, scale) } else { crate::print::threemf(&parts, scale, unit) };
            write_file(&path, &bytes)?;
            let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
            for p in parts.iter().flat_map(|p| p.tris.iter().flatten()) {
                let q = [-p[0] * scale, -p[2] * scale, p[1] * scale];
                (lo, hi) = (vmin(lo, q), vmax(hi, q));
            }
            let tris: usize = parts.iter().map(|p| p.tris.len()).sum();
            return Ok(json!({"path": path.display().to_string(), "bytes": bytes.len(), "objects": ids.len(), "tris": tris, "hash": format!("{:016x}", crate::fnv(&bytes)), "units": unit, "size": sub(hi, lo)}));
        }
        if ext == "obj" {
            let mtl = path.with_extension("mtl");
            let mname = mtl.file_name().and_then(|n| n.to_str()).unwrap_or("out.mtl").to_string();
            let (o, m, texs) = crate::obj::write(st, &ids, &mname)?;
            write_file(&path, o.as_bytes())?;
            write_file(&mtl, m.as_bytes())?;
            for (file, t) in &texs {
                save_png(&path.with_file_name(file), st.tex(t)?)?;
            }
            let tris: usize = ids.iter().map(|i| st.objs[i].mesh.nt()).sum();
            return Ok(json!({"path": path.display().to_string(), "bytes": o.len(), "objects": ids.len(), "tris": tris, "hash": format!("{:016x}", crate::fnv(o.as_bytes())), "textures": texs.len()}));
        }
        crate::file_out::model(st, &ids, a, &path, (sun, lamps))
    })
    .arg("path", "string", "存到哪(.glb;.fmesh = 引擎成品;.obj = OBJ;.stl / .3mf = 3D 打印)")
    .opt("units", "\"mm\" | \"cm\" | \"m\" | \"inch\"", "mm", ".stl / .3mf 的单位(引擎里是米)")
    .opt("fit", "number", "原大(1 米 = 1000 毫米)", ".stl / .3mf:整个等比缩放到最长边这么多毫米(建筑、雕像这种大东西打小样:fit: 180)")
    .opt("check", "boolean", "true", ".stl / .3mf:先查封闭、没有三面共用的边,不过就不存")
    .opt("ids", "string | string[]", "全部", "存哪些物体")
    .opt("bake", "boolean", "true(.fmesh:false)", "程序花纹(mat.set 的 layers,metal、rind、crumb 的纹理,rain 的雨痕)烘成标准 PBR 贴图写进去,别的查看器(three.js、Blender)也看得到。一种材质一套图,一样的零件共用;没有程序花纹的材质不动。false = 不烘,warnings 里说每种材质少了什么。工作台上的东西不变")
    .opt("bake_size", "number", "按面积和花纹的疏密,至多 2048(平铺贴图上叠花纹的至多 4096)", "bake 的贴图边长")
    .opt("instancing", "boolean", "true", "实例物体(mesh.place、instance: true)写成 EXT_mesh_gpu_instancing,网格只存一份;false = 全部展开(给不认这个扩展的软件)")
    .opt("compact", "boolean", if crate::studio::on() { "三十万三角形以上时 true" } else { "false" }, "顶点压成整数(KHR_mesh_quantization;位置的精度 = 物体尺寸的六万分之一),文件约小一半;three.js、Blender 直接认")
    .opt("budget", "string | {target?: string, tris?: number, draws?: number, tex?: number | string, file?: number | string} | false", "脚本里 budget(…) 定的,没定就不压", "存的时候压进预算:目标档 mobile-web、web、pc,或自己定面数、绘制次数、贴图显存、文件大小(MB)的上限。自动换实例、并材质、减面、烘法线贴图、缩贴图;压不进去时 budget.stuck、budget.cut 说卡在哪、砍哪里。工作台上的东西不变")
    .opt("compare", "string", "不画", "预算压过以后,前后各一张拼成的对比图存到哪(.png)")
    .opt("verify", "boolean", if crate::studio::on() { "false" } else { "true" }, "存完用引擎的载入读回一遍,把它接不上的东西列在 engine_notes 里")
    .opt("pack", "boolean", "false", "顶点、索引、动作再用 meshopt 压一遍(EXT_meshopt_compression;连带 compact),解开极快,文件小一大截;three.js、Babylon、引擎都认,Blender 不认")
    .opt("lights", "boolean", "false", "把现在布的灯(light.set 的主光、light.many 的灯)也写进去(KHR_lights_punctual)")
    .opt("textures", "\"png\" | \"jpg\" | \"ktx2\"", if crate::studio::on() { "jpg" } else { "png" }, "贴图怎么存:png;jpg = 不透明的大图存 JPEG,小五到十倍;ktx2 = 通用的 KTX2(带缩小图),显存是四分之一,网页、手机都认。宽高不是 4 的倍数的照旧 PNG")
    .opt("cover", "boolean", "false", "存 ktx2 时,镂空(mask)材质的底色图各级缩小图按覆盖率修不透明度:让缩小以后\"高过门槛的像素占几成\"和原图一样(远处的叶子、铁艺不会整片消失或糊成实心)。缺省不修")
    .ret("{path: string, bytes: number, objects: number, tris: number, hash: string, budget?: {target: string, ok: boolean, want: object, was: object, now: object, did: string[], most: object, stuck?: string[], cut?: string[]}, fmesh?: {mesh_bytes: number, picture_bytes: number, pictures: number, protos: number, placed: number, error_mm: number}, warnings?: string[], engine_notes?: string[], units?: string, size?: [number, number, number]}")
    .readonly()
    .example(r#"{"path": "out/lantern.glb"}"#);

    reg.command("file.load", "读一个模型文件:GLB、.gltf、FBX、OBJ、PMX(或它的 ZIP)、.usda、.blend(缺省只读控制网格,scene: true 读成场景)。VMD 套到 rig 上成片段 id。网格并成物体 id(split = 每个节点一个物体),材质、贴图、骨架、形态键、动作一起进来,名字前面加 \"id.\"。不执行文件里的东西", |ctx, a| {
        let path = args::path(a, "path")?;
        let bytes = std::fs::read(&path).map_err(|e| io_err("read file", &path, e))?;
        let id = args::s(a, "id", "");
        let st = stage(ctx);
        let rn = args::s(a, "rig", "");
        let rig = if rn.is_empty() { None } else { Some((rn, st.rig(rn)?)) };
        let tex = crate::fbx_tex::TexIn {
            spec_mr: match args::s(a, "spec", "") { "" => false, "mr" => true, _ => return Err(args::bad("spec", "must be mr", &a["spec"])) },
            normal_dx: match args::s(a, "normal", "gl") { "gl" => false, "dx" => true, _ => return Err(args::bad("normal", "must be gl or dx", &a["normal"])) },
            tex_max: args::u(a, "tex_max", 0),
            weld: args::b(a, "weld", false),
        };
        let (fmt, got) = crate::import::read(&bytes, &path, id, &crate::import::Opts { split: args::b(a, "split", false), rig, only: args::strs(a, "objects"), tex, scene: args::b(a, "scene", false), hidden: args::b(a, "hidden", false), sides: args::b(a, "sides", false), bones: args::b(a, "bones", false), solve: args::b(a, "constraints", true), baked: if a["baked"].is_null() { None } else { Some(args::path(a, "baked")?) } }).map_err(|e| e.with("path", path.display().to_string()))?;
        let objs: Vec<Value> = got.objs.iter().map(|(k, o)| crate::cmd_mesh::brief(k, &o.mesh)).collect();
        let (nm, nt) = (got.mats.len(), got.texs.len());
        let rigs: Vec<Value> = got.rigs.iter().map(|(k, r)| json!({"id": k, "bones": r.bones.len()})).collect();
        let clips: Vec<Value> = got.clips.iter().map(|(k, c)| json!({"id": k, "duration": c.duration})).collect();
        st.objs.extend(got.objs);
        st.mats.extend(got.mats);
        st.texs.extend(got.texs.into_iter().map(|(k, t)| (k, std::sync::Arc::new(t))));
        st.rigs.extend(got.rigs);
        st.clips.extend(got.clips);
        let extra = got.extra;
        let (splats, bodies, lights) = (extra.clouds.len(), extra.phys.len(), extra.lamps.len() + extra.sun.is_some() as usize);
        st.clouds.extend(extra.clouds);
        st.phys.extend(extra.phys);
        if args::b(a, "lights", false) {
            crate::runtime::take(ctx, extra.sun, extra.lamps)?;
        }
        Ok(json!({"format": fmt, "objects": objs, "materials": nm, "textures": nt, "rigs": rigs, "clips": clips, "splats": splats, "bodies": bodies, "lights": lights, "notes": got.notes, "bytes": bytes.len()}))
    })
    .arg("path", "string", "模型文件")
    .arg("id", "string", "物体名(VMD:片段名)")
    .opt("split", "boolean", "false", "每个带网格的节点一个物体(名字 = id.节点名);GLB 自带的刚体只有这样才留得住")
    .opt("lights", "boolean", "false", "GLB 自带的灯(KHR_lights_punctual)也点上:方向光当主光,点光、聚光加进 light.many")
    .opt("rig", "string", "", "VMD:套在哪副骨架上(骨按名字认)")
    .opt("objects", "string[]", "全部", ".blend:只要名字里含这些词的物体(不分大小写)")
    .opt("spec", "string", "", "FBX:mr = 材质的 SpecularColor 贴图当粗糙(G)金属(B)图接(按金属粗糙做的素材;FBX 里它本来是高光色,缺省不接)")
    .opt("normal", "string", "gl", "FBX:法线贴图的口径,gl = 绿朝上(原样用)/ dx = 绿朝下(DirectX,读进来时取反)")
    .opt("tex_max", "number", "0", "FBX、.blend 的场景读法:贴图最长边封到多少像素(0 = 不封)")
    .opt("scene", "boolean", "false", ".blend:读成场景 —— 每个网格物体的摆放烘进顶点,面带着各自的材质(节点树里原理化 / 漫射 BSDF 的底色图、法线图,透明方式),贴图取内嵌的(没内嵌的只在 .blend 旁边按相对路径找),法线按平滑 / 自动平滑重算;修改器、自定义法线、顶点色、自发光不认(见返回的 notes)。false = 控制网格(老读法,只认 3.6 起的布局)")
    .opt("hidden", "boolean", "false", ".blend 的场景读法:渲染里看不见的物体也读(缺省不读:物体自己关了渲染、所在的集合关了渲染或在视图层里排除了、不在当前场景里)")
    .opt("sides", "boolean", "false", ".blend 的场景读法:单面 / 两面照 Blender 的背面剔除开关(Blender 里没勾剔除的材质两面都画);缺省只有镂空、半透明的两面画,不透明的单面")
        .opt("bones", "boolean", "false", "读 .blend 场景时,骨架、蒙皮、形态键、动作也读:每个顶点至多 4 根骨;柔性骨每个接缝多一个关节(骨名#序号);骨架名 id.<骨架物体名>。片段 <骨架>.saved = 存档时的姿势,<骨架>.<动作名> = 逐帧取样(约束、IK、驱动器已算进去),<物体>.<动作名> = 形态键的动画。不认的约束(收缩包裹、要 Python 的驱动器)数在 notes 里")
    .opt("constraints", "boolean", "true", "bones 的动作片段里约束 / IK / 驱动器求不求值;false = 只按关键帧做正向运动学(以前的做法)")
        .opt("baked", "string", "无", "bones:Blender 逐帧烘好的姿势(.npz)。给了就拿它出动作片段(里面有的骨架不再自己求值):livwerk 不认的东西(要 Python 的驱动器、收缩包裹 …)靠它补。这条路上柔性骨接缝的形状参数取存档里的值(被驱动器管着的会不准),形态键的驱动器不求值")
    .opt("weld", "boolean", "false", "FBX:顶点按法线、UV 的值去重(每个角各写一份的文件,顶点数能少几倍;缺省照文件里的下标,旧素材的顶点次序不变)")
    .ret("{format: string, objects: {id: string, verts: number, tris: number, size: [number, number, number]}[], materials: number, textures: number, rigs: object[], clips: object[], splats: number, bodies: number, lights: number, notes: string[], bytes: number}")
    .example(r#"{"path": "in/vase.glb", "id": "src"}"#);

    reg.command("view.sheet", "预览图:几个机位拼成一张联排图(PNG),看素材做得对不对。背面(面翻了、没封口)涂成洋红。看法 mode:shaded、normal、uv、wire、id", |ctx, a| {
        let st = stage(ctx);
        let ids = st.pick(&args::strs(a, "ids"))?;
        let path = args::path(a, "path")?;
        let mut views = args::strs(a, "views");
        if views.is_empty() {
            views = ["iso", "front", "right", "top"].map(String::from).to_vec();
        }
        let (cell, aa) = (args::u(a, "cell", 512).clamp(32, 2048), args::u(a, "aa", 2));
        let mode = Mode::parse(args::s(a, "mode", "shaded"))?;
        let sc = RScene::build(st, &ids, &BTreeMap::new());
        let (img, cells) = view::sheet(&sc, &views, cell, aa, mode)?;
        save_png(&path, &img)?;
        let layout = views.iter().zip(&cells).map(|(v, c)| cam::named(v, sc.lo, sc.hi, 1.0).map(|cam| json!({"view": v, "rect": c, "lens": crate::imprint::lens(&|x, y| cam.ray(x, y, 1.0))}))).collect::<Result<Vec<_>, _>>()?;
        Ok(json!({"path": path.display().to_string(), "size": [img.w, img.h], "cells": layout, "tris": sc.tris(), "min": sc.lo, "max": sc.hi}))
    })
    .arg("path", "string", "存到哪(.png)")
    .opt("ids", "string | string[]", "全部", "画哪些物体")
    .opt("views", "string[]", "[\"iso\", \"front\", \"right\", \"top\"]", cam::VIEWS)
    .opt("cell", "number", "512", "每一格的边长(像素)")
    .opt("aa", "number", "2", "每个像素 aa × aa 个采样")
    .opt("mode", "string", "\"shaded\"", Mode::NAMES)
    .ret("{path: string, size: [number, number], cells: {view: string, rect: [number, number, number, number]}[], tris: number}")
    .readonly()
    .example(r#"{"path": "out/lantern.png", "views": ["iso", "front", "az120el15"]}"#);

    reg.command("stage.list", "工作台上现在有什么:物体(顶点、三角形、尺寸、材质)、材质、贴图、骨架、动作片段", |ctx, _| {
        let st = stage(ctx);
        let objs: Vec<Value> = st.objs.iter().map(|(id, o)| {
            let (lo, hi) = o.bounds();
            let mut j = json!({"id": id, "verts": o.mesh.nv(), "tris": o.mesh.nt() * o.copies(), "size": sub(hi, lo), "min": lo, "max": hi, "mats": o.mesh.mats, "rig": o.rig, "follow": o.follow, "skinned": o.mesh.skinned()});
            if !o.inst.is_empty() {
                j["instances"] = json!(o.inst.len());
            }
            j
        }).collect();
        let rigs: Vec<Value> = st.rigs.iter().map(|(id, r)| json!({"id": id, "bones": r.bones.len()})).collect();
        let clips: Vec<Value> = st.clips.iter().map(|(id, c)| json!({"id": id, "rig": c.rig, "duration": c.duration, "tracks": c.tracks.len()})).collect();
        let texs: Vec<Value> = st.texs.iter().map(|(id, t)| json!({"id": id, "size": [t.w, t.h], "srgb": t.srgb})).collect();
        Ok(json!({"objects": objs, "materials": st.mats.keys().collect::<Vec<_>>(), "textures": texs, "rigs": rigs, "clips": clips}))
    })
    .no_args()
    .readonly()
    .ret("{objects: {id: string, verts: number, tris: number, size: [number, number, number], min: [number, number, number], max: [number, number, number], mats: string[], instances?: number}[], materials: string[], textures: object[], rigs: object[], clips: object[]}");
}
