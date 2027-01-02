use crate::blend::{Blend, View};
use crate::blend_mesh::{BMesh, apply, read_mesh, world};
use crate::cmd_blend::id_name;
use engine_api::{ApiError, Value, json};
use std::collections::BTreeMap;

pub struct MeshObj {
    pub name: String,
    pub mesh: BMesh,
    pub rec: Value,
}

fn mod_type(st: &str) -> String {
    let stem = st.strip_suffix("ModifierData").unwrap_or(st);
    match stem {
        "LaplacianSmooth" => "LAPLACIANSMOOTH".into(),
        _ => {
            let mut s = String::new();
            for (i, c) in stem.chars().enumerate() {
                if c.is_uppercase() && i > 0 {
                    s.push('_');
                }
                s.push(c.to_ascii_uppercase());
            }
            s
        }
    }
}

fn asset(ob: &View) -> Result<Value, ApiError> {
    let Some(ad) = ob.sub("id")?.deref("asset_data", "AssetMetaData")? else { return Ok(Value::Null) };
    let s = |k: &str| -> Result<String, ApiError> { if ad.has(k) { Ok(ad.cstr(k)?.unwrap_or_default()) } else { Ok(String::new()) } };
    let tags: Vec<String> = if ad.has("tags") { ad.list("tags", "AssetTag", 10_000)?.iter().map(|t| t.text("name").unwrap_or_default()).collect() } else { Vec::new() };
    Ok(json!({"license": s("license")?, "author": s("author")?, "copyright": s("copyright")?, "description": s("description")?, "tags": tags}))
}

pub fn mesh_objects(b: &Blend, want: &[String]) -> Result<Vec<MeshObj>, ApiError> {
    let want: Vec<String> = want.iter().map(|w| w.to_lowercase()).filter(|w| !w.is_empty()).collect();
    let mut out = Vec::new();
    for k in b.blocks.iter().filter(|k| &k.code == b"OB\0\0") {
        let ob = b.view(k, 0)?;
        let data = ob.ptr("data")?;
        if b.block_at(data).map(|d| &d.code[..2]) != Some(b"ME") {
            continue;
        }
        let name = id_name(&ob)?;
        if !want.is_empty() && !want.iter().any(|w| name.to_lowercase().contains(w.as_str())) {
            continue;
        }
        let me = b.view_as(data, "Mesh")?.ok_or_else(|| ApiError::new("bad_file", "Cannot read the mesh block"))?;
        let mut mesh = read_mesh(&me).map_err(|e| e.with("object", name.clone()))?;
        let mut mods = Vec::new();
        for (st, md) in ob.list_at("modifiers", "ModifierData", 1000)? {
            let levels = match st {
                "SubsurfModifierData" => b.view_as(addr_of(b, &md), st)?.map(|v| v.int("levels")).transpose()?,
                "MultiresModifierData" => b.view_as(addr_of(b, &md), st)?.map(|v| v.int("lvl")).transpose()?,
                _ => None,
            };
            mods.push(json!({"type": mod_type(st), "name": md.text("name")?, "levels": levels}));
            if st == "MirrorModifierData" {
                let mm = b.view_as(addr_of(b, &md), st)?.ok_or_else(|| ApiError::new("bad_file", "Cannot read the mirror modifier"))?;
                crate::blend_mirror::apply_mirror(&mut mesh, &ob, &mm).map_err(|e| e.with("object", name.clone()))?;
            }
        }
        let m = world(&ob)?;
        let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for p in &mesh.pos {
            for c in 0..3 {
                lo[c] = lo[c].min(p[c]);
                hi[c] = hi[c].max(p[c]);
            }
        }
        let dims: Vec<f64> = (0..3).map(|c| {
            let s = (m[c][0] * m[c][0] + m[c][1] * m[c][1] + m[c][2] * m[c][2]).sqrt();
            let d = if mesh.pos.is_empty() { 0.0 } else { (hi[c] - lo[c]) * s };
            (d as f64 * 1e4).round() / 1e4
        }).collect();
        for p in mesh.pos.iter_mut() {
            let w = apply(&m, *p);
            *p = [w[0], w[2], -w[1]];
        }
        let mut sizes: BTreeMap<String, usize> = BTreeMap::new();
        for f in &mesh.faces {
            *sizes.entry(f.len().to_string()).or_default() += 1;
        }
        let rec = json!({"name": name, "verts": mesh.pos.len(), "faces": mesh.faces.len(), "face_sizes": sizes, "modifiers": mods,
            "uv_layers": mesh.uv_names, "vertex_groups": mesh.vgroups, "shape_keys": mesh.shape_keys, "dims": dims, "asset": asset(&ob)?, "notes": mesh.notes});
        out.push(MeshObj { name, mesh, rec });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

fn addr_of(b: &Blend, v: &View) -> u64 {
    b.addr_at(v.at)
}

pub fn safe(name: &str) -> String {
    name.chars().map(|c| if c.is_alphanumeric() || "-_.".contains(c) { c } else { '_' }).collect()
}

pub fn obj_text(m: &BMesh, out: &mut String, vbase: usize, tbase: usize) -> usize {
    use std::fmt::Write;
    for p in &m.pos {
        let _ = writeln!(out, "v {:.6} {:.6} {:.6}", p[0], p[1], p[2]);
    }
    let mut corner = tbase;
    match &m.uv {
        Some(uv) => {
            for f in uv {
                for t in f {
                    let _ = writeln!(out, "vt {:.6} {:.6}", t[0], t[1]);
                }
            }
            for f in &m.faces {
                out.push('f');
                for v in f {
                    corner += 1;
                    let _ = write!(out, " {}/{}", vbase + *v as usize + 1, corner);
                }
                out.push('\n');
            }
        }
        None => {
            for f in &m.faces {
                out.push('f');
                for v in f {
                    let _ = write!(out, " {}", vbase + *v as usize + 1);
                }
                out.push('\n');
            }
        }
    }
    corner
}

pub fn texts(b: &Blend) -> Result<Vec<(String, String)>, ApiError> {
    let mut out = Vec::new();
    for k in b.blocks.iter().filter(|k| &k.code == b"TX\0\0") {
        let t = b.view(k, 0)?;
        let lines: Vec<String> = t.list("lines", "TextLine", 10_000_000)?.iter().map(|l| l.cstr("line").map(|s| s.unwrap_or_default())).collect::<Result<_, _>>()?;
        out.push((id_name(&t)?, lines.join("\n")));
    }
    out.sort();
    Ok(out)
}

pub fn id_names(b: &Blend, code: &[u8; 2]) -> Result<Vec<String>, ApiError> {
    let mut v: Vec<String> = b.blocks.iter().filter(|k| k.code[..2] == code[..] && k.code[2] == 0).map(|k| b.view(k, 0).and_then(|x| id_name(&x))).collect::<Result<_, _>>()?;
    v.sort();
    Ok(v)
}
