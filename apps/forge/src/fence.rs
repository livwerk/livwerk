use engine_api::{ApiError, Registry, Value};
use std::path::{Component, Path, PathBuf, Prefix};
use std::sync::{PoisonError, RwLock};

struct Fence {
    read: Vec<PathBuf>,
    write: Vec<PathBuf>,
}

static UP: RwLock<Option<Fence>> = RwLock::new(None);

const SPAWNS: &[&str] = &["film.shot", "film.cut", "film.video"];

pub const HOW: &str = "verify the source before running again with --trust";

fn spot(p: &Path) -> Option<PathBuf> {
    if matches!(p.components().next(), Some(Component::Prefix(x)) if !matches!(x.kind(), Prefix::Disk(_))) {
        return None;
    }
    let full = std::path::absolute(p).ok()?;
    if let Ok(r) = full.canonicalize() {
        return Some(r);
    }
    if full.symlink_metadata().is_ok() || full.components().any(|c| c == Component::ParentDir) {
        return None;
    }
    full.ancestors().skip(1).find_map(|a| Some(a.canonicalize().ok()?.join(full.strip_prefix(a).ok()?)))
}

pub fn raise(read: &[PathBuf], write: &[PathBuf]) {
    let real = |l: &[PathBuf]| l.iter().filter_map(|p| spot(p)).collect();
    *UP.write().unwrap_or_else(PoisonError::into_inner) = Some(Fence { read: real(read), write: real(write) });
}

pub fn lower() {
    *UP.write().unwrap_or_else(PoisonError::into_inner) = None;
}

pub fn on() -> bool {
    UP.read().unwrap_or_else(PoisonError::into_inner).is_some()
}

fn within(p: &Path, reading: bool) -> bool {
    let up = UP.read().unwrap_or_else(PoisonError::into_inner);
    let Some(f) = up.as_ref() else { return true };
    let Some(at) = spot(p) else { return false };
    f.write.iter().chain(f.read.iter().filter(|_| reading)).any(|d| at.starts_with(d))
}

pub fn read(p: &Path) -> Result<(), ApiError> {
    if within(p, true) { Ok(()) } else { Err(ApiError::new("fenced", format!("Third-party code can only read project files. Cannot read {}.", p.display())).hint(HOW)) }
}

pub fn write(p: &Path) -> Result<(), ApiError> {
    if within(p, false) { Ok(()) } else { Err(ApiError::new("fenced", format!("Third-party code can only write to --out. Cannot write {}.", p.display())).hint(HOW)) }
}

fn strings(v: &Value, f: &mut dyn FnMut(&str) -> Result<(), ApiError>) -> Result<(), ApiError> {
    match v {
        Value::String(s) => f(s),
        Value::Array(l) => l.iter().try_for_each(|x| strings(x, f)),
        Value::Object(m) => m.values().try_for_each(|x| strings(x, f)),
        _ => Ok(()),
    }
}

pub fn check(reg: &Registry, name: &str, args: &Value) -> Result<(), ApiError> {
    if !on() {
        return Ok(());
    }
    if SPAWNS.contains(&name) || reg.command_info(name).is_some_and(|c| !crate::studio::modelling(c)) {
        return Err(ApiError::new("fenced", format!("Third-party code cannot use {name}.")).hint(HOW));
    }
    strings(args, &mut |s| {
        let p = Path::new(s);
        let far = p.components().any(|c| matches!(c, Component::Prefix(_) | Component::RootDir | Component::ParentDir));
        if far || !s.is_empty() && s.len() < 4096 && p.exists() { read(p) } else { Ok(()) }
    })
}
