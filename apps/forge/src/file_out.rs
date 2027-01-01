use crate::cmd_io::{save_png, write_file};
use crate::fmesh_out::{Sealed, seal};
use crate::glb_pic::Pic;
use crate::stage::Stage;
use crate::{args, budget, glb_bake, glb_out};
use engine_api::{ApiError, Value, json};
use std::path::Path;

pub fn model(st: &Stage, ids: &[String], a: &Value, path: &Path, (sun, lamps): (Option<[f32; 6]>, Vec<[f32; 13]>)) -> Result<Value, ApiError> {
    let studio = crate::studio::on();
    let solid = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("fmesh"));
    let compact = match &a["compact"] {
        Value::Bool(b) => *b,
        _ => studio && ids.iter().map(|i| st.objs[i].mesh.nt()).sum::<usize>() > 300_000,
    };
    let home = path.parent().filter(|d| !solid || d.file_name().is_some_and(|n| n == "fmesh")).map(Path::to_path_buf).unwrap_or_else(|| path.with_file_name("fmesh"));
    let path = &home.join(path.file_name().unwrap_or_default());
    let fixed = a["textures"].is_string();
    let pic = match args::s(a, "textures", if studio { "jpg" } else { "png" }) { "ktx2" => Pic::Ktx2, "bc7" => return Err(ApiError::bad_args("GLB textures: use ktx2, png or jpg")), "jpg" => Pic::Jpg, _ => Pic::Png };
    let bake = args::b(a, "bake", if solid { studio } else { !glb_bake::LIVE.load(std::sync::atomic::Ordering::Relaxed) });
    let (dressed, mut told) = if bake && (!solid || a["bake"] == true) { glb_bake::dress(st, ids, args::u(a, "bake_size", 0))? } else { (None, if !solid && a["bake"] == false { glb_bake::lost::raw(st, ids) } else { Vec::new() }) };
    if !solid {
        told.extend(glb_bake::lost::beyond(st, ids));
    }
    let (bare, mut st) = (st, dressed.as_ref().unwrap_or(st));
    let prep = |st: &Stage, ids: &[String]| if bake { glb_bake::prepare(st, ids, args::u(a, "bake_size", 0)) } else { Ok((None, Vec::new())) };
    let write = |st: &Stage, ids: &[String], way: &budget::Way| -> Result<(Vec<u8>, Vec<String>), ApiError> {
        let mut warn = Vec::new();
        let save = glb_out::Save { pic: way.pic, cover: args::b(a, "cover", false), loose: !fixed, instancing: args::b(a, "instancing", true), compact: way.compact, pack: way.pack, still: solid, sun, lamps: lamps.clone() };
        Ok((glb_out::write_opts(st, ids, &save, &mut warn)?, warn))
    };
    let want = match &a["budget"] {
        Value::Null => (!st.budget.is_null()).then_some(&st.budget),
        Value::Bool(false) => None,
        v => Some(v),
    }.map(budget::Want::read).transpose()?;
    let own = budget::Way { pic, fixed, compact, pack: args::b(a, "pack", false) };
    let mut sealed: Option<Sealed> = None;
    let (bytes, mut warnings, fitted) = match &want {
        Some(w) => {
            let way = if solid { budget::Way { compact: true, pack: true, ..own } } else { own };
            let tools = budget::Tools { prep: &prep, write: &write };
            let mut f = budget::fit(st, ids, w, way, &tools)?;
            if bake && !solid && f.over(w) > 1.0 && !glb_bake::lost::plain(bare, ids).is_empty() {
                let raw = budget::fit(bare, ids, w, way, &budget::Tools { prep: &|_, _| Ok((None, Vec::new())), write: &write })?;
                if raw.over(w) < f.over(w) * 0.98 {
                    told = glb_bake::lost::cut(raw.stage.as_ref().unwrap_or(bare), &raw.ids).into_iter().chain(glb_bake::lost::beyond(bare, ids)).collect();
                    (st, f) = (bare, raw);
                }
            }
            let mut tight = w.clone();
            for k in 0..if solid { 4 } else { 0 } {
                let baked = if f.stage.is_none() { prep(st, ids)?.0 } else { None };
                f.bytes = write(f.stage.as_ref().or(baked.as_ref()).unwrap_or(st), &f.ids, &budget::Way { compact: false, pack: false, ..f.way })?.0;
                let s = seal(&f.bytes, path)?;
                let (size, over) = (s.size, s.size as f64 / w.most[3]);
                sealed = Some(s);
                if over <= 1.0 || k == 3 {
                    f.weigh(w, size as f64);
                    break;
                }
                tight.most[3] = tight.most[3].min(f.now[3]) / over * 0.96;
                f = budget::fit(st, ids, &tight, way, &tools)?;
            }
            (std::mem::take(&mut f.bytes), std::mem::take(&mut f.warn), Some(f))
        }
        None => {
            let (baked, warn) = prep(st, ids)?;
            let (b, more) = write(baked.as_ref().unwrap_or(st), ids, &if solid { budget::Way { compact: false, pack: false, ..own } } else { own })?;
            (b, [warn, more].concat(), None)
        }
    };
    warnings.splice(0..0, told);
    let last = fitted.as_ref().and_then(|f| f.stage.as_ref().map(|s| (s, &f.ids)));
    let tris = budget::count(last.map_or(st, |x| x.0), last.map_or(ids, |x| x.1.as_slice()))[0] as usize;
    let mut out = json!({"path": path.display().to_string(), "bytes": bytes.len(), "objects": last.map_or(ids.len(), |x| x.1.len()), "tris": tris, "hash": format!("{:016x}", crate::fnv(&bytes))});
    if solid {
        let s = match sealed { Some(x) => x, None => seal(&bytes, path)? };
        s.store(path)?;
        (out["bytes"], out["fmesh"]) = (json!(s.size), s.told);
    } else {
        write_file(path, &bytes)?;
    }
    if let Some(f) = &fitted {
        out["budget"] = f.report.clone();
        if let (Some(p), Some(s)) = (a["compare"].as_str(), &f.stage) {
            save_png(std::path::Path::new(p), &crate::budget_say::compare((st, ids), (s, &f.ids), 640)?)?;
        }
        for w in f.report["stuck"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            warnings.push(format!("Over budget: {w}"));
        }
    }
    if solid && (!st.gear.is_null() || !st.phys.is_empty()) {
        warnings.push(".fmesh stores the model only. Joints, rigid bodies and collision shapes were left out; save a .glb as well to keep them".into());
    }
    if !warnings.is_empty() {
        out["warnings"] = json!(warnings);
    }
    if !solid && args::b(a, "verify", !studio) {
        match engine_assets::load::load_glb(&bytes) {
            Ok(m) => out["engine_notes"] = json!(m.notes),
            Err(e) => return Err(ApiError::new("internal", format!("Livwerk cannot read back the GLB it wrote: {e}")).with("path", path.display().to_string())),
        }
    }
    Ok(out)
}
