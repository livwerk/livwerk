#[cfg(not(target_arch = "wasm32"))]
use crate::cmd_io::put_file;
use crate::cmd_io::write_file;
#[cfg(not(target_arch = "wasm32"))]
use engine_api::json;
use engine_api::{ApiError, Value};
#[cfg(not(target_arch = "wasm32"))]
use engine_assets::fmesh::doc::Doc;
use std::path::Path;

pub struct Sealed {
    bytes: Vec<u8>,
    pictures: Vec<(String, Vec<u8>)>,
    pub size: usize,
    pub told: Value,
}

#[cfg(target_arch = "wasm32")]
pub fn seal(_: &[u8], path: &Path) -> Result<Sealed, ApiError> {
    Err(ApiError::new("fmesh", format!("网页版写不了 {}", path.display())).hint("存 .glb,或者用命令行的 livwerk"))
}

#[cfg(not(target_arch = "wasm32"))]
pub fn seal(glb: &[u8], path: &Path) -> Result<Sealed, ApiError> {
    let bad = |e: String| ApiError::new("fmesh", format!("存不成 {}:{e}", path.display())).with("path", path.display().to_string()).hint(".fmesh 只装不会动的场景模型;带骨架、动作、形态键的存 .glb");
    let name = path.file_stem().and_then(|n| n.to_str()).unwrap_or("model");
    let room = std::env::temp_dir().join(format!("livwerk-fmesh-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&room);
    let (from, out) = (room.join(name).with_extension("glb"), room.join("out"));
    put_file(&from, glb)?;
    let opt = engine_fmesh::bake::Opt { pictures: None, cache: crate::keep::dir_default().map(|d| d.join("lod")).filter(|d| std::fs::create_dir_all(d).is_ok()), own: false, exact: false, finer: Vec::new(), own_from: usize::MAX, rungs: None };
    let made = engine_fmesh::bake::bake(&[&from], &out, &opt);
    let pictures: Vec<(String, Vec<u8>)> = std::fs::read_dir(out.join("tex")).into_iter().flatten().flatten().filter_map(|f| Some((f.file_name().into_string().ok()?, std::fs::read(f.path()).ok()?))).collect();
    let _ = std::fs::remove_dir_all(&room);
    let (doc, lines) = made.map_err(bad)?.pop().ok_or_else(|| bad("里面没有网格".into()))?;
    let bytes = doc.bytes();
    let back = Doc::read(&bytes).map_err(|e| bad(format!("刚写的读不回来:{e}")))?;
    let heavy: usize = pictures.iter().map(|p| p.1.len()).sum();
    let error = lines.iter().map(|l| l.off.pos).fold(0f32, f32::max) * 1000.0;
    let told = json!({"mesh_bytes": bytes.len(), "picture_bytes": heavy, "pictures": pictures.len(), "protos": back.protos.len(), "placed": back.placed.len(), "error_mm": error});
    Ok(Sealed { size: bytes.len() + heavy, bytes, pictures, told })
}

impl Sealed {
    pub fn store(&self, path: &Path) -> Result<(), ApiError> {
        let dir = path.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
        for (n, b) in &self.pictures {
            write_file(&dir.join("tex").join(n), b)?;
        }
        write_file(path, &self.bytes)
    }
}
