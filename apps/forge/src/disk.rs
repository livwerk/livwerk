use std::path::Path;
#[cfg(not(target_arch = "wasm32"))]
pub use native::*;
#[cfg(target_arch = "wasm32")]
pub use web::*;

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use super::Path;
    use std::time::SystemTime;

    pub fn read(p: &Path) -> std::io::Result<Vec<u8>> {
        std::fs::read(p)
    }

    pub fn has(p: &Path) -> bool {
        p.is_file()
    }

    pub fn touch(p: &Path) {
        if let Ok(f) = std::fs::File::options().append(true).open(p) {
            let _ = f.set_modified(SystemTime::now());
        }
    }

    pub fn write(p: &Path, b: &[u8]) -> bool {
        let tmp = p.with_extension(format!("{}.tmp", crate::pid()));
        let done = std::fs::write(&tmp, b).is_ok() && std::fs::rename(&tmp, p).is_ok();
        if !done {
            let _ = std::fs::remove_file(&tmp);
        }
        done
    }
}

#[cfg(target_arch = "wasm32")]
mod web {
    use super::Path;
    use engine_jsweb::{cache_get, cache_has, cache_put};

    fn name(p: &Path) -> &str {
        p.file_name().and_then(|n| n.to_str()).unwrap_or_default()
    }

    pub fn read(p: &Path) -> std::io::Result<Vec<u8>> {
        cache_get(name(p)).ok_or_else(|| std::io::ErrorKind::NotFound.into())
    }

    pub fn has(p: &Path) -> bool {
        cache_has(name(p))
    }

    pub fn write(p: &Path, b: &[u8]) -> bool {
        cache_put(name(p), b)
    }

    pub fn touch(_: &Path) {}
}
