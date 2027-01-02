use crate::model::Model;
use std::path::{Path, PathBuf};

pub mod block;
pub mod doc;
pub mod frame;
pub mod load;
pub mod packed;
pub mod plain;
pub mod streams;
pub mod tex;
pub mod wire;

pub use frame::is;
pub use load::fit;

#[derive(Clone, Debug, PartialEq)]
pub enum Bad {
    New(u32),
    Old(u32),
    Unknown(String, u16),
    Broken(String),
}

impl Bad {
    pub fn broken(s: impl Into<String>) -> Bad {
        Bad::Broken(s.into())
    }
}

impl std::fmt::Display for Bad {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Bad::New(v) => write!(f, "The file is too new (major version {v}, this program reads up to {}). Update the program", frame::MAJOR),
            Bad::Old(v) => write!(f, "The file is too old (major version {v}, this program reads from {} on). Convert it with Forge first", frame::OLDEST),
            Bad::Unknown(t, v) => write!(f, "The file needs section {t} (version {v}), which this program does not know. Update the program"),
            Bad::Broken(s) => write!(f, "The file is damaged: {s}"),
        }
    }
}

const TAIL: [u8; 8] = *b"FMESHDIR";
const EDGE: u64 = 64 << 10;

pub fn mark(path: &Path) -> std::io::Result<String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(path)?;
    let len = f.metadata()?.len();
    let mut b = Vec::with_capacity(2 * EDGE as usize);
    f.by_ref().take(EDGE).read_to_end(&mut b)?;
    if len > EDGE {
        f.seek(SeekFrom::Start(len.saturating_sub(EDGE).max(EDGE)))?;
        f.take(EDGE).read_to_end(&mut b)?;
    }
    Ok(format!("{len}-{}", wire::hex(wire::digest(&b))))
}

pub fn beside(glb: &Path) -> Option<PathBuf> {
    let dir = glb.parent()?.join("fmesh");
    (glb.extension()? == "glb").then(|| dir.join(glb.file_stem().unwrap_or_default()).with_extension("fmesh")).filter(|p| p.is_file())
}

fn say(glb: &Path, why: &str) {
    let then = if glb.is_file() { "; reading the GLB instead" } else { ", and there is no GLB beside it" };
    eprintln!("FMESH {}:{why}{then}", glb.file_name().unwrap_or_default().to_string_lossy());
}

fn paired(glb: &Path) -> Option<Vec<u8>> {
    let at = beside(glb)?;
    let b = std::fs::read(&at).ok()?;
    let told = frame::Frame::open(&b).and_then(|f| doc::source(&f));
    let told = match told {
        Ok(t) => t,
        Err(e) => {
            say(glb, &e.to_string());
            return None;
        }
    };
    let now = match mark(glb) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        m => Some(m.ok()),
    };
    if now.is_some_and(|m| told.iter().find(|x| x.0 == "mark").map(|x| x.1.clone()) != m) {
        say(glb, "the GLB has changed and the .fmesh is outdated; bake it again");
        return None;
    }
    Some(signed(b, glb))
}

fn signed(mut b: Vec<u8>, from: &Path) -> Vec<u8> {
    let from = from.to_string_lossy();
    b.extend_from_slice(from.as_bytes());
    b.extend_from_slice(&(from.len() as u64).to_le_bytes());
    b.extend_from_slice(&TAIL);
    b
}

fn baked(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "fmesh")
}

pub fn direct(path: &Path) -> Option<Vec<u8>> {
    if cfg!(target_arch = "wasm32") || !baked(path) { None } else { std::fs::read(path).ok().filter(|b| is(b)).map(|b| signed(b, path)) }
}

pub fn swap(path: &Path) -> Option<Vec<u8>> {
    if baked(path) {
        return direct(path);
    }
    if cfg!(target_arch = "wasm32") || std::env::var_os("LIVWERK_FMESH").is_some_and(|v| v == "0") { None } else { paired(path) }
}

pub fn origin(b: &[u8]) -> Option<PathBuf> {
    let end = b.len().checked_sub(16).filter(|_| is(b) && b.ends_with(&TAIL))?;
    let n = u64::from_le_bytes(b[end..end + 8].try_into().unwrap()) as usize;
    std::str::from_utf8(b.get(end.checked_sub(n)?..end)?).ok().map(PathBuf::from)
}

pub fn ident(b: &[u8]) -> Option<String> {
    let f = frame::Frame::open(b).ok()?;
    let fnv = doc::source(&f).ok()?.into_iter().find(|x| x.0 == "fnv")?.1;
    Some(format!("{fnv}.f"))
}

pub fn opened(h: &packed::Held) {
    if std::env::var_os("LIVWERK_SLOW").is_some() {
        eprintln!("FMESH 解开一份给处理器用:{} 个顶点", h.vertex_count());
    }
}

pub fn raw_model(b: &[u8]) -> Result<Model, String> {
    match origin(b).filter(|g| !baked(g) && g.is_file()) {
        Some(glb) => crate::load_glb(&std::fs::read(&glb).map_err(|e| format!("Cannot read {}: {e}", glb.display()))?),
        None => plain::plain(&still_model(b)?),
    }
}

pub fn still_model(b: &[u8]) -> Result<Model, String> {
    let from = origin(b);
    let dir = from.as_ref().and_then(|p| Some(if baked(p) { p.parent()?.to_path_buf() } else { p.parent()?.join("fmesh") }));
    match load::model(b, dir.as_deref()) {
        Ok(m) => Ok(m),
        Err(e) => {
            let Some(glb) = from.filter(|p| !baked(p)) else { return Err(e.to_string()) };
            say(&glb, &e.to_string());
            let raw = std::fs::read(&glb).map_err(|_| e.to_string())?;
            crate::load_glb(&raw)
        }
    }
}
