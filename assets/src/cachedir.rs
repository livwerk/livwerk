use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

pub fn read(path: &Path) -> Option<Vec<u8>> {
    let bytes = std::fs::read(path).ok()?;
    if let Ok(f) = std::fs::File::options().write(true).open(path) {
        let _ = f.set_modified(SystemTime::now());
    }
    Some(bytes)
}

pub fn write(dir: &Path, name: &str, bytes: &[u8], prefix: &str, cap: u64) {
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let tmp = dir.join(format!("tmp-{}-{name}", std::process::id()));
    if std::fs::write(&tmp, bytes).is_ok() && std::fs::rename(&tmp, dir.join(name)).is_ok() {
        trim(dir, prefix, cap);
    } else {
        let _ = std::fs::remove_file(&tmp);
    }
}

fn entries(dir: &Path, prefix: &str) -> Vec<(SystemTime, u64, PathBuf)> {
    let Ok(list) = std::fs::read_dir(dir) else { return Vec::new() };
    list.flatten()
        .filter(|e| {
            let name = e.file_name();
            let name = name.to_string_lossy();
            name.starts_with(prefix) || (name.starts_with("tmp-") && name.contains(prefix))
        })
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            Some((m.modified().ok()?, m.len(), e.path()))
        })
        .collect()
}

fn trim(dir: &Path, prefix: &str, cap: u64) {
    let mut all = entries(dir, prefix);
    let old = SystemTime::now() - Duration::from_secs(3600);
    all.retain(|(at, _, path)| {
        let left = *at < old && path.file_name().is_some_and(|n| n.to_string_lossy().starts_with("tmp-"));
        !(left && std::fs::remove_file(path).is_ok())
    });
    let mut total: u64 = all.iter().map(|e| e.1).sum();
    if total <= cap {
        return;
    }
    all.sort();
    for (_, len, path) in all {
        if total <= cap / 5 * 4 {
            break;
        }
        if std::fs::remove_file(&path).is_ok() {
            total -= len;
        }
    }
}
