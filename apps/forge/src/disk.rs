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

    pub fn drop_file(p: &Path) {
        let _ = std::fs::remove_file(p);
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
    use std::collections::HashMap;
    use std::path::PathBuf;
    use std::sync::{LazyLock, Mutex, MutexGuard};

    #[derive(Default)]
    struct Disk {
        files: HashMap<PathBuf, (u64, Vec<u8>)>,
        clock: u64,
    }

    static DISK: LazyLock<Mutex<Disk>> = LazyLock::new(Default::default);

    fn disk() -> MutexGuard<'static, Disk> {
        let mut d = DISK.lock().unwrap_or_else(|e| e.into_inner());
        d.clock += 1;
        d
    }

    pub fn read(p: &Path) -> std::io::Result<Vec<u8>> {
        disk().files.get(p).map(|f| f.1.clone()).ok_or_else(|| std::io::ErrorKind::NotFound.into())
    }

    pub fn has(p: &Path) -> bool {
        disk().files.contains_key(p)
    }

    pub fn drop_file(p: &Path) {
        disk().files.remove(p);
    }

    pub fn touch(p: &Path) {
        let mut d = disk();
        let now = d.clock;
        if let Some(f) = d.files.get_mut(p) {
            f.0 = now;
        }
    }

    pub fn write(p: &Path, b: &[u8]) -> bool {
        let mut d = disk();
        let now = d.clock;
        d.files.insert(p.to_path_buf(), (now, b.to_vec()));
        true
    }

    pub fn tidy(limit: usize) {
        let mut d = disk();
        let mut sum: usize = d.files.values().map(|f| f.1.len()).sum();
        if sum <= limit {
            return;
        }
        let mut all: Vec<(u64, usize, PathBuf)> = d.files.iter().map(|(p, f)| (f.0, f.1.len(), p.clone())).collect();
        all.sort();
        for (_, n, p) in all {
            if sum <= limit / 4 * 3 {
                break;
            }
            d.files.remove(&p);
            sum -= n;
        }
    }
}
