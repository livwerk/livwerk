use crate::clip::{Chan, Clip, Track};
use crate::glb_in::Loaded;
use crate::rig::Rig;
use engine_api::ApiError;

fn bad(e: impl Into<String>) -> ApiError {
    ApiError::new("bad_file", e)
}

pub struct Opts<'a> {
    pub split: bool,
    pub rig: Option<(&'a str, &'a Rig)>,
    pub only: Vec<String>,
    pub tex: crate::fbx_tex::TexIn,
    pub scene: bool,
    pub hidden: bool,
    pub sides: bool,
    pub bones: bool,
    pub solve: bool,
    pub baked: Option<std::path::PathBuf>,
}


pub fn sniff(bytes: &[u8], path: &std::path::Path) -> &'static str {
    let ext = path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).unwrap_or_default();
    if bytes.starts_with(b"glTF") {
        "glb"
    } else if engine_assets::vmd::is_vmd(bytes) {
        "vmd"
    } else if engine_assets::pmx::is_mmd(bytes) {
        "pmx"
    } else if bytes.starts_with(b"Kaydara FBX Binary") {
        "fbx"
    } else if bytes.starts_with(b"#usda") {
        "usda"
    } else if ext == "obj" {
        "obj"
    } else if ext == "gltf" {
        "gltf"
    } else if bytes.starts_with(b"BLENDER") || ext == "blend" && crate::blend::is_blend(bytes) {
        "blend"
    } else {
        "unknown"
    }
}

pub fn read(bytes: &[u8], path: &std::path::Path, id: &str, o: &Opts) -> Result<(&'static str, Loaded), ApiError> {
    let fmt = sniff(bytes, path);
    let got = match fmt {
        "glb" => crate::glb_in::read(bytes, id, o.split)?,
        "pmx" => crate::model_in::read(&engine_assets::pmx::load(bytes).map_err(bad)?, id, o.split)?,
        "vmd" => vmd(bytes, id, o.rig)?,
        "obj" => crate::obj::read(bytes, id, path)?,
        "fbx" => crate::fbx::read(bytes, id, o.split, &crate::fbx_tex::Opts { dir: path.parent(), t: o.tex })?,
        "usda" => crate::usda::read(bytes, id)?,
        "blend" => blend(bytes, path, id, o)?,
        "gltf" => crate::glb_in::read(&crate::gltf_in::to_glb(bytes, path.parent().unwrap_or(std::path::Path::new(".")))?, id, o.split)?,
        _ => return Err(bad("Unknown file format").hint("Supported: GLB, glTF, OBJ, binary FBX, USD text (.usda), .blend, PMX (or a ZIP with one) and VMD")),
    };
    Ok((fmt, got))
}

fn vmd(bytes: &[u8], id: &str, rig: Option<(&str, &Rig)>) -> Result<Loaded, ApiError> {
    let (rn, rig) = rig.ok_or_else(|| ApiError::bad_args("VMD holds motion and needs rig, usually <id>.rig of a PMX read with file.load"))?;
    let v = engine_assets::vmd::read(bytes).map_err(bad)?;
    let (names, c) = engine_assets::vmd::to_clip(&v, id.to_string());
    let mut clip = Clip { rig: rn.to_string(), duration: c.duration, ..Clip::default() };
    let mut notes = Vec::new();
    let mut missing: Vec<&str> = Vec::new();
    for ch in &c.channels {
        let name = &names[ch.node];
        let Some(b) = rig.find(name) else {
            if !missing.contains(&name.as_str()) {
                missing.push(name);
            }
            continue;
        };
        let (chan, vals) = match ch.path {
            engine_assets::ChannelPath::Translation => (Chan::T, ch.values.chunks_exact(3).flat_map(|d| [rig.bones[b].t[0] + d[0], rig.bones[b].t[1] + d[1], rig.bones[b].t[2] + d[2]]).collect()),
            engine_assets::ChannelPath::Rotation => (Chan::R, ch.values.clone()),
            engine_assets::ChannelPath::Scale => (Chan::S, ch.values.clone()),
        };
        clip.tracks.push(Track { bone: name.clone(), chan, times: ch.times.clone(), vals, step: ch.step });
    }
    if !missing.is_empty() {
        notes.push(format!("Skeleton {rn} lacks these bones, their tracks were dropped: {}", missing.iter().take(20).copied().collect::<Vec<_>>().join(", ")));
    }
    Ok(Loaded { objs: Vec::new(), mats: Vec::new(), texs: Vec::new(), rigs: Vec::new(), clips: vec![(id.to_string(), clip)], notes, extra: Default::default() })
}

fn blend(bytes: &[u8], path: &std::path::Path, id: &str, o: &Opts) -> Result<Loaded, ApiError> {
    let b = crate::blend::Blend::parse(bytes)?;
    if o.scene {
        return crate::blend_scene::read(&b, id, &crate::blend_scene::Opts { split: o.split, only: &o.only, tex_max: o.tex.tex_max, dir: path.parent(), hidden: o.hidden, sides: o.sides, bones: o.bones, solve: o.solve, baked: o.baked.as_deref() });
    }
    let objs = crate::blend_out::mesh_objects(&b, &o.only)?;
    if objs.is_empty() {
        return Err(bad("No mesh objects in the .blend file, or only filtered out all of them"));
    }
    let notes: Vec<String> = objs.iter().flat_map(|m| m.rec["notes"].as_array().cloned().unwrap_or_default()).filter_map(|n| n.as_str().map(str::to_string)).collect();
    let mut got = Loaded { objs: Vec::new(), mats: Vec::new(), texs: Vec::new(), rigs: Vec::new(), clips: Vec::new(), notes, extra: Default::default() };
    if o.split {
        for m in objs.iter().filter(|m| !m.mesh.faces.is_empty()) {
            let mut text = String::new();
            crate::blend_out::obj_text(&m.mesh, &mut text, 0, 0);
            let one = crate::obj::read(text.as_bytes(), &format!("{id}.{}", m.name), path)?;
            got.objs.extend(one.objs);
            got.mats.extend(one.mats);
        }
    } else {
        let (mut text, mut vbase, mut tbase) = (String::new(), 0usize, 0usize);
        for m in &objs {
            tbase = crate::blend_out::obj_text(&m.mesh, &mut text, vbase, tbase);
            vbase += m.mesh.pos.len();
        }
        let one = crate::obj::read(text.as_bytes(), id, path)?;
        got.objs.extend(one.objs);
        got.mats.extend(one.mats);
    }
    Ok(got)
}
