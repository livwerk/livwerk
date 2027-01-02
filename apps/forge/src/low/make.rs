use super::cast::{How, Job, cast};
use super::lumps::{Lump, Shape, Want, gather, tail};
use super::plain::plains;
use super::bundle::{Tier, bundle, loosen};
use super::kinds::Finish;
use super::{atlas, kinds, steps};
use crate::args;
use crate::ray::Bvh;
use crate::stage::{Mat, Obj, Stage, Tex, stage};
use engine_api::{ApiError, Registry, Value, json};
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use std::path::Path;
use std::sync::Arc;

const STEPS: [&str; 3] = ["near", "mid", "far"];
const LOOSE: [f32; 3] = [1.0, 2.2, 6.0];
const FILL: [f32; 3] = [1.0, 2.0, 4.0];

struct Apart {
    names: Vec<String>,
    call: Option<String>,
    at: V3,
}

fn aparts(v: &Value) -> Vec<Apart> {
    let names = |v: &Value| -> Vec<String> { match v { Value::String(s) => vec![s.clone()], Value::Array(l) => l.iter().filter_map(|x| x.as_str().map(str::to_string)).collect(), _ => Vec::new() } };
    let one = |v: &Value| Apart { names: names(if v.is_object() { &v["of"] } else { v }), call: v["name"].as_str().map(str::to_string), at: v["at"].as_array().map_or([0.0; 3], |l| [0, 1, 2].map(|k| l.get(k).and_then(Value::as_f64).unwrap_or(0.0) as f32)) };
    match v {
        Value::Array(l) if l.iter().any(|x| !x.is_string()) => l.iter().map(one).collect(),
        Value::Null => Vec::new(),
        v => vec![one(v)],
    }
}

fn shades(list: &[Lump]) -> Vec<Bvh> {
    let groups = list.iter().map(|l| l.apart).max().unwrap_or(0) + 1;
    crate::par::rows(groups as u32, &|g| {
        let tris: Vec<[V3; 3]> = list.iter().filter(|l| l.apart == g as usize && !matches!(l.shape, Shape::Raw)).flat_map(|l| l.at.iter().flat_map(move |x| [&l.hi, &l.skin].into_iter().flat_map(move |m| (0..m.nt()).map(move |t| m.tri_pos(t).map(|p| x.point(p)))))).collect();
        Bvh::build(&tris)
    })
}

struct Order<'a> {
    ids: &'a [String],
    name: &'a str,
    aim: usize,
    size: u32,
    pad: u32,
    rays: u32,
    want: Want,
    wide: f32,
}

struct Made {
    meshes: Vec<Mesh>,
    kinds: Vec<(String, Finish)>,
    error: f32,
    drift: Option<(f32, f32)>,
    gone: Vec<String>,
    parts: Value,
    sheet: Value,
    mats: Vec<(String, Mat)>,
    texs: Vec<(String, Arc<Tex>)>,
}

fn level(st: &Stage, o: &Order) -> Result<Made, ApiError> {
    let (name, size, off) = (o.name, o.size, o.want.off);
    let (list, gone) = gather(st, o.ids, &o.want);
    if list.is_empty() {
        return Err(ApiError::bad_args("It has no mesh"));
    }
    let shade = shades(&list);
    let reach = (o.wide * 0.3).min(0.25);
    let longest = o.want.texel * size as f32 * 0.42;
    let cuts = steps::near(&list, o.aim, off * if o.want.step == 0 { 12.0 } else { 1.5 }, (off, reach), longest, &shade);
    let baked: Vec<usize> = (0..list.len()).filter(|i| list[*i].bakes() && cuts[*i].low.mesh.nt() > 0).collect();
    let lows: Vec<&super::Low> = baked.iter().map(|i| &cuts[*i].low).collect();
    let full: Vec<Mesh> = baked.iter().map(|i| list[*i].full()).collect();
    let under: Vec<Vec<u16>> = crate::par::rows(baked.len() as u32, &|i| kinds::under(&full[i as usize], &lows[i as usize].mesh));
    let plain: Vec<Vec<bool>> = (0..baked.len()).map(|i| plains(st, &full[i], lows[i], &under[i], off)).collect();
    let tints: Vec<Vec<[f32; 5]>> = full.iter().map(|m| kinds::tints(st, m)).collect();
    let (mut mats, mut worn): (Vec<String>, Vec<Vec<u16>>) = (Vec::new(), vec![Vec::new(); list.len()]);
    let mut uvs: Vec<Vec<V2>> = vec![Vec::new(); list.len()];
    let charts = lows.iter().map(|l| l.sheets()).sum::<usize>();
    let (mut told, mut dress, mut texs, mut finishes) = (Value::Null, Vec::new(), Vec::new(), Vec::new());
    if !baked.is_empty() {
        let items: Vec<atlas::Item> = (0..baked.len()).map(|k| { let i = baked[k]; atlas::Item { low: lows[k], gain: list[i].gain * (1.0 + list[i].fuss) * if list[i].skin.nt() > 0 { 1.35 } else { 1.0 }, open: &cuts[i].open, ao: &cuts[i].ao, plain: &plain[k], under: &under[k], tints: &tints[k] } }).collect();
        let sheet = atlas::lay(&items, size, o.pad, o.want.texel).ok_or_else(|| {
            let mut most: Vec<(usize, &str)> = baked.iter().map(|i| (cuts[*i].low.sheets(), tail(&list[*i].name))).collect();
            most.sort_by(|a, b| b.0.cmp(&a.0));
            ApiError::new("atlas", format!("{charts} texture pieces do not fit into {size} pixels square; the most fragmented: {}", most.iter().take(4).map(|x| format!("{} ({} pieces)", x.1, x.0)).collect::<Vec<_>>().join("、")))
        }.hint("Use a larger size or fewer parts"))?;
        let jobs: Vec<Job> = baked.iter().zip(&sheet.uv).map(|(i, uv)| Job { lump: &list[*i], low: &cuts[*i].low, uv }).collect();
        let how = How { size, pad: o.pad, rays: o.rays, off, deep: o.wide * 0.5, reach, texel: 1.0 / sheet.dense };
        let c = cast(st, &jobs, &sheet, &shade, &how);
        let (kinds, of) = kinds::finishes(st, &full.iter().zip(&lows).map(|(m, l)| (m, &l.mesh)).collect::<Vec<_>>(), &under, 4);
        for ((i, uv), of) in baked.iter().zip(&sheet.uv).zip(of) {
            (worn[*i], uvs[*i]) = (of, uv.clone());
        }
        for (k, f) in kinds.iter().enumerate() {
            mats.push(if k == 0 { name.to_string() } else { format!("{name}.{}", k + 1) });
            finishes.push((mats[k].clone(), f.clone()));
            dress.push((mats[k].clone(), kinds::made(name, f)));
        }
        for (k, t) in [("base", c.base), ("normal", c.normal), ("data", c.data)] {
            texs.push((format!("{name}.{k}"), Arc::new(t)));
        }
        told = json!({"size": size, "charts": charts, "calm": sheet.calm.values().filter(|c| **c).count(), "filled": c.covered, "texel_mm": 1000.0 / sheet.dense, "dark_share": c.void});
    }
    let mut meshes: Vec<Mesh> = vec![Mesh::new(); o.want.apart.len() + 1];
    for (i, l) in list.iter().enumerate() {
        let mut m = cuts[i].low.mesh.clone();
        if l.bakes() {
            m.uv = uvs[i].clone();
            (m.mats, m.tri_mat) = (mats.clone(), worn[i].clone());
        }
        if m.nt() > 0 {
            l.places().into_iter().for_each(|x| meshes[l.apart].append(&m, x));
        }
    }
    let parts = list.iter().zip(&cuts).map(|(l, c)| json!({"name": l.name, "how": l.how(), "note": l.note, "was": (l.hi.nt() + l.skin.nt()) * l.at.len(), "tris": steps::count(l, c), "copies": l.times(), "off_mm": c.e * 1000.0, "charts": c.low.sheets()})).collect();
    let error = list.iter().zip(&cuts).filter(|x| x.0.tris.is_none()).map(|x| x.1.e.max(x.0.loss)).fold(0f32, f32::max);
    let drift = list.iter().any(|l| l.loss > 0.0).then(|| {
        let all: Vec<(&Lump, &steps::Cut)> = list.iter().zip(&cuts).filter(|x| x.0.loss == 0.0).collect();
        if all.is_empty() { (0.0, 0.0) } else { steps::outline(&all.iter().map(|x| (&x.0.hi, x.0.at.clone())).collect::<Vec<_>>(), &all.iter().map(|x| (&x.1.low.mesh, x.0.places())).collect::<Vec<_>>(), o.wide * 1.42, o.want.fill) }
    });
    Ok(Made { meshes, kinds: finishes, error, drift, gone, parts, sheet: told, mats: dress, texs })
}

fn make(st: &mut Stage, a: &Value) -> Result<(Value, Option<Stage>), ApiError> {
    let ids = st.pick(&args::strs(a, "ids"))?;
    for id in &ids {
        let o = &st.objs[id];
        if o.rig.is_some() || o.mesh.skinned() || !o.mesh.morphs.is_empty() {
            return Err(ApiError::bad_args(format!("{id} has a skeleton or shape keys and cannot be reduced")).hint("Make the low-poly model first, then bind the skeleton"));
        }
    }
    let name = match args::s(a, "name", "") { "" => "low".to_string(), n => n.to_string() };
    let (lo, hi) = ids.iter().map(|i| st.objs[i].bounds()).fold(([f32::MAX; 3], [f32::MIN; 3]), |(a, b), (l, h)| (vmin(a, l), vmax(b, h)));
    let wide = (0..3).map(|k| hi[k] - lo[k]).fold(1e-6, f32::max);
    let off = if a["tol"].is_number() { args::pos(a, "tol", 1.0)? } else { (wide / 500.0).min(0.0015) };
    let fill = if a["fill"].is_number() { args::f(a, "fill", 0.0).max(0.0) } else { off * 6.0 };
    let bare = args::u(a, "size", 2048) == 0;
    if !bare {
        crate::glb_bake::settle(st, &ids)?;
    }
    let size = if bare { 2048 } else { args::u(a, "size", 2048).clamp(256, 8192).next_power_of_two() };
    let aim = args::u(a, "tris", 45_000) as usize;
    let area: f64 = ids.iter().map(|i| crate::budget_tris::spread(&st.objs[i])).sum();
    let apart = aparts(&a["apart"]);
    let share = [1.0, args::f(a, "mid", 0.25), args::f(a, "far", 0.08)].map(|x| x.clamp(0.0, 1.0));
    let label = |g: usize| if g == 0 { name.clone() } else { let x = &apart[g - 1]; format!("{name}.{}", x.call.as_deref().unwrap_or_else(|| x.names.first().map_or("apart", |s| tail(s)))) };
    let seat = |g: usize| Xf::translate(if g == 0 { [0.0; 3] } else { apart[g - 1].at });
    let whole: Vec<(Mesh, Vec<Xf>)> = ids.iter().map(|i| (st.objs[i].mesh.clone(), st.objs[i].places())).collect();
    let whole: Vec<(&Mesh, Vec<Xf>)> = whole.iter().map(|(m, x)| (m, x.clone())).collect();
    let mut out = json!({"name": name});
    let (mut levels, mut told): (Vec<(usize, Vec<Mesh>, Vec<(String, Finish)>, Vec<(String, Arc<Tex>)>, f32)>, Vec<Value>) = (Vec::new(), Vec::new());
    let eyes: Vec<V3> = a["eye"].as_array().into_iter().flatten().filter_map(|p| Some([p[0].as_f64()? as f32, p[1].as_f64()? as f32, p[2].as_f64()? as f32])).collect();
    let steps: Vec<(usize, f32)> = share.into_iter().enumerate().filter(|x| x.1 > 0.0).collect();
    let own = &*st;
    let done: Vec<Result<(usize, Made, (f32, f32)), ApiError>> = crate::par::rows(steps.len() as u32, &|i| {
        let (k, share) = steps[i as usize];
        let size = size >> k;
        let call = if k == 0 { name.clone() } else { format!("{name}.{}", STEPS[k]) };
        let parts = a["parts"].as_object().into_iter().flatten().map(|(p, v)| {
            let mut v = if v.is_number() { json!({"tris": v}) } else { v.clone() };
            if let Some(n) = v["tris"].as_f64() {
                v["tris"] = json!(n * share as f64);
            }
            (p.clone(), v)
        }).collect();
        let want = Want { off: off * LOOSE[k], fill: fill * FILL[k], parts, apart: apart.iter().map(|x| x.names.clone()).collect(), texel: (area as f32 * 0.55 / 0.65).sqrt() / size as f32, step: k, wide, eyes: eyes.clone(), bare };
        let o = Order { ids: &ids, name: &call, aim: (aim as f32 * share) as usize, size, pad: args::u(a, "pad", size / 512).clamp(3, 64), rays: args::u(a, "rays", 48).clamp(4, 1024), want, wide };
        let m = level(own, &o)?;
        let drift = m.drift.unwrap_or_else(|| steps::outline(&whole, &m.meshes.iter().map(|m| (m, vec![Xf::ID])).collect::<Vec<_>>(), wide * 1.42, o.want.fill));
        Ok((k, m, drift))
    });
    for one in done {
        let (k, mut m, (mid, worst)) = one?;
        m.mats.into_iter().for_each(|(n, x)| { st.mats.insert(n, x); });
        m.texs.iter().for_each(|(n, x)| { st.texs.insert(n.clone(), x.clone()); });
        m.meshes.iter_mut().enumerate().for_each(|(g, m)| m.transform(Xf::translate(mul(seat(g).t, -1.0))));
        told.push(json!({"level": STEPS[k], "tris": m.meshes.iter().map(Mesh::nt).sum::<usize>(), "verts": m.meshes.iter().map(Mesh::nv).sum::<usize>(), "error_mm": m.error.max(worst) * 1000.0, "outline_mm": [mid * 1000.0, worst * 1000.0], "sheet": m.sheet}));
        if k == 0 {
            (out["parts"], out["gone"]) = (m.parts, json!(m.gone));
            out["seats"] = m.meshes.iter().enumerate().filter(|x| x.1.nt() > 0).map(|(g, _)| json!({"name": label(g), "at": seat(g).t})).collect();
        }
        let least = levels.last().map_or(0.0, |l| l.4 * 2.5);
        levels.push((k, m.meshes, m.kinds, m.texs, m.error.max(mid * 2.0).max(worst * 0.3).max(least)));
    }
    out["was"] = json!(whole.iter().map(|(m, x)| m.nt() * x.len()).sum::<usize>());
    for id in &ids {
        st.objs.remove(id);
    }
    STEPS.iter().for_each(|k| out[*k] = json!([]));
    let packed = a["dir"].is_string().then(|| {
        let tiers: Vec<Tier> = levels.iter().map(|l| Tier { meshes: &l.1, kinds: &l.2, texs: l.3.iter().map(|t| t.1.clone()).collect(), error: l.4 }).collect();
        bundle(st, &name, &tiers, &(0..=apart.len()).map(label).collect::<Vec<_>>())
    });
    for (k, ms, ..) in levels {
        for (g, m) in ms.into_iter().enumerate().filter(|x| x.1.nt() > 0) {
            let id = if k == 0 { label(g) } else { format!("{}.{}", label(g), STEPS[k]) };
            st.objs.insert(id.clone(), Obj { xf: seat(g), ..Obj::new(m) });
            [&mut st.scans, &mut st.afloat, &mut st.through].into_iter().for_each(|l| l.push(id.clone()));
            if let Some(l) = out[STEPS[k]].as_array_mut() {
                l.push(json!(id));
            }
        }
    }
    out["tris"] = told[0]["tris"].clone();
    out["levels"] = json!(told);
    Ok((out, packed))
}

fn save(own: &Stage, dir: &Path, a: &Value, out: &mut Value) -> Result<(), ApiError> {
    let form = args::s(a, "format", "fmesh");
    if !["fmesh", "glb"].contains(&form) {
        return Err(ApiError::bad_args(format!("Unknown format {form}")).hint("Use fmesh or glb"));
    }
    crate::fence::write(dir)?;
    let solid = form == "fmesh";
    let mut files = Vec::new();
    let mut list = out["seats"].clone();
    for s in list.as_array_mut().into_iter().flatten() {
        let id = s["name"].as_str().unwrap_or_default().to_string();
        let path = dir.join(format!("{}.{form}", id.replace(['/', '\\'], "_")));
        let r = crate::file_out::model(own, std::slice::from_ref(&id), &json!({"textures": args::s(a, "textures", "bc7"), "bake": false, "budget": false}), &path, (None, Vec::new()))?;
        let path = std::path::PathBuf::from(r["path"].as_str().unwrap_or_default());
        if !solid {
            let io = |e: std::io::Error| ApiError::new("io", format!("{}:{e}", path.display()));
            let (glb, pictures) = loosen(&std::fs::read(&path).map_err(io)?)?;
            std::fs::create_dir_all(dir.join("tex")).map_err(io)?;
            pictures.iter().try_for_each(|(n, b)| std::fs::write(dir.join("tex").join(n), b)).map_err(io)?;
            std::fs::write(&path, glb).map_err(io)?;
        }
        s["file"] = json!(path.file_name().map(|n| n.to_string_lossy().to_string()));
        files.push(json!({"path": path.display().to_string(), "bytes": std::fs::metadata(&path).map_or(0, |m| m.len())}));
    }
    let levels: Vec<Value> = out["levels"].as_array().into_iter().flatten().map(|l| json!({"level": l["level"], "tris": l["tris"], "error_mm": l["error_mm"], "outline_mm": l["outline_mm"]})).collect();
    let path = if solid { dir.join("fmesh") } else { dir.to_path_buf() }.join(format!("{}.json", args::s(out, "name", "low").replace(['/', '\\'], "_")));
    std::fs::write(&path, json!({"levels": levels, "parts": list}).to_string()).map_err(|e| ApiError::new("io", format!("{}:{e}", path.display())))?;
    out["files"] = json!(files);
    Ok(())
}

pub fn register(reg: &mut Registry) {
    reg.command("clean.low", "高模烘到低模:ids 里的零件换成低模,烘成一套图(底色、法线、粗糙遮蔽金属),一次出近、中、远三档,图的边长逐档减半。绕轴转的重新旋一圈,N 重对称的做一瓣,左右对称的做一半,认不出的普通减面;看不见的面去掉。高模从工作台上拿掉,近档留在原位,中远档是 <名>.mid、<名>.far", |ctx, a| {
        let (mut out, packed) = make(stage(ctx), a)?;
        if let (Some(dir), Some(own)) = (a["dir"].as_str(), packed) {
            save(&own, Path::new(dir), a, &mut out)?;
        }
        Ok(out)
    })
    .arg("ids", "string | string[]", "哪些物体")
    .opt("name", "string", "low", "低模叫什么")
    .opt("tris", "number", "45000", "近档一共多少个三角形")
    .opt("size", "number", "2048", "贴图边长;0 不烘图,只减面,料名、两套 UV、顶点色都留着")
    .opt("tol", "number", "最长边的 1/500,至多 0.0015", "外轮廓许差多少米;比它小的起伏进法线。只在远处看的大东西给大些")
    .opt("fill", "number", "tol 的 6 倍", "多宽以内的孔和沟填平、交给贴图(米);0 = 不填")
    .opt("parts", "object", "", "按部件名单独定:{ 胎面: 12000 } 或 { 胎面: { tris: 12000, gain: 贴图密几倍, keep: true 留着平铺纹 } }")
    .opt("apart", "(string | string[] | {of: string | string[], at?: [number, number, number], name?: string})[]", "", "哪些件单独成一个物体(会自己动的:车门、方向盘、不跟着轮子转的卡钳):被它挡着的面照样留,遮蔽互不相干。at 是转轴上的一点,存出来的模型以它为原点")
    .opt("eye", "[number, number, number][]", "", "人会从哪几个点往外看(车里、屋里的眼睛位置):从那里看得到的面都留着;工作台上别的零件算遮挡")
    .opt("mid", "number", "0.25", "中档的面数占近档几成;0 = 不做")
    .opt("far", "number", "0.08", "远档的面数占近档几成;0 = 不做")
    .opt("pad", "number", "size / 256", "贴图块之间留几个纹素")
    .opt("rays", "number", "48", "遮蔽每个纹素几条光线")
    .opt("dir", "string", "不存", "每个物体存一个文件到这个目录,三档在同一个文件里,引擎按远近自己换;贴图在 tex/ 里,三档共用。另存一份 <名>.json:各件的转轴、各档面数和误差")
    .opt("format", "\"fmesh\" | \"glb\"", "fmesh", "glb = 中远档放在 primitive 的 extras.lods,贴图写成 uri")
    .opt("textures", "\"bc7\" | \"ktx2\" | \"png\"", "bc7", "存的贴图格式")
    .ret("{name: string, was: number, tris: number, gone: string[], near: string[], mid: string[], far: string[], seats: {name: string, at: [number, number, number]}[], levels: {level: string, tris: number, verts: number, error_mm: number, outline_mm: [number, number], sheet: {size: number, charts: number, calm: number, filled: number, texel_mm: number, dark_share: number} | null}[], parts: {name: string, how: string, note: string, was: number, tris: number, copies: number, off_mm: number, charts: number}[], files?: {path: string, bytes: number}[]}")
    .example(r#"{"ids": ["tyre", "rim"], "name": "wheel", "tris": 45000}"#)
    .inner();
}
