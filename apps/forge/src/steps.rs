use engine_api::{ApiError, Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const MOST: usize = 300;

fn full(p: &Path) -> PathBuf {
    std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf())
}

pub fn dir(src: &str) -> Option<PathBuf> {
    let d = crate::keep::dir_default()?.join("steps").join(format!("{:016x}", crate::fnv(full(Path::new(src)).display().to_string().as_bytes())));
    std::fs::create_dir_all(&d).ok()?;
    Some(d)
}

pub fn list(src: &str) -> Vec<Value> {
    let Some(d) = dir(src) else { return Vec::new() };
    std::fs::read_to_string(d.join("steps.jsonl")).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
}

fn write(d: &Path, l: &[Value]) {
    let used: std::collections::BTreeSet<&str> = l.iter().filter_map(|s| s["files"].as_object()).flat_map(|m| m.values().filter_map(Value::as_str)).collect();
    if l.len() >= MOST && let Ok(all) = std::fs::read_dir(d) {
        all.flatten().filter(|e| e.file_name().to_str().is_some_and(|n| n.strip_suffix(".txt").is_some_and(|n| !used.contains(n)))).for_each(|e| drop(std::fs::remove_file(e.path())));
    }
    let text: String = l.iter().map(|s| format!("{s}\n")).collect();
    let tmp = d.join(format!("{}.tmp", crate::pid()));
    if std::fs::write(&tmp, text).is_ok() {
        let _ = std::fs::rename(tmp, d.join("steps.jsonl"));
    }
}

pub fn note(src: &str, sources: &BTreeMap<PathBuf, u64>, told: Value) -> Option<u64> {
    let d = dir(src)?;
    let mut l = list(src);
    let mut files: BTreeMap<String, String> = BTreeMap::new();
    let before = l.last().and_then(|s| s["files"].as_object()).cloned().unwrap_or_default();
    let known = before.keys().map(PathBuf::from).chain(sources.keys().map(|p| full(p))).chain([full(Path::new(src))]);
    for p in known.collect::<std::collections::BTreeSet<_>>() {
        if p.starts_with(crate::temp()) && !Path::new(src).starts_with(crate::temp()) {
            continue;
        }
        if let Ok(b) = std::fs::read(&p) {
            let h = format!("{:016x}", crate::fnv(&b));
            let to = d.join(format!("{h}.txt"));
            if !to.exists() {
                std::fs::write(to, &b).ok()?;
            }
            files.insert(p.display().to_string(), h);
        }
    }
    let changed: Vec<String> = files.iter().filter(|(p, h)| before.get(*p).and_then(Value::as_str) != Some(h)).map(|(p, _)| Path::new(p).file_name().unwrap_or_default().to_string_lossy().into_owned()).collect();
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |t| t.as_secs());
    let mut s = json!({"n": l.last().and_then(|s| s["n"].as_u64()).unwrap_or(0) + 1, "at": now, "files": files, "changed": changed});
    if let (Value::Object(s), Value::Object(t)) = (&mut s, told) {
        s.extend(t);
    }
    match l.last_mut().filter(|_| changed.is_empty()) {
        Some(old) => {
            if let (Value::Object(o), Value::Object(s)) = (old, s) {
                o.extend(s.into_iter().filter(|(k, v)| !["n", "changed", "at"].contains(&k.as_str()) && !v.is_null()));
            }
        }
        None => l.push(s),
    }
    let from = l.len().saturating_sub(MOST);
    write(&d, &l[from..]);
    l.last().and_then(|s| s["n"].as_u64())
}

pub fn rate(src: &str, bad: usize) {
    let mut l = list(src);
    if let (Some(d), Some(s)) = (dir(src), l.last_mut()) {
        s["bad"] = json!(bad);
        write(&d, &l);
    }
}

fn clean(s: &Value) -> bool {
    s["ok"] == true && s["bad"].as_u64().unwrap_or(0) == 0
}

pub fn last(src: &str, now: &Value) -> Option<Value> {
    let file = dir(src)?.join("last.json");
    let old = std::fs::read_to_string(&file).ok().and_then(|s| serde_json::from_str(&s).ok());
    let _ = std::fs::write(file, now.to_string());
    old
}

pub fn pick(src: &str, want: &str) -> Result<Value, ApiError> {
    let l = list(src);
    let n = l.len();
    let hit = match want {
        "" => n.checked_sub(2).map(|i| &l[i]),
        "good" => l.iter().rev().skip(1).find(|s| clean(s)).or_else(|| l.iter().rev().find(|s| clean(s))),
        x => x.trim_start_matches('#').parse::<u64>().ok().and_then(|k| l.iter().find(|s| s["n"].as_u64() == Some(k))),
    };
    hit.cloned().ok_or_else(|| ApiError::not_found(if n == 0 { "No steps saved for this script yet. Run it once".to_string() } else { if want.is_empty() { "Only one step is saved. Change the source and run again to compare".to_string() } else if want == "good" { "No step without issues is saved yet".to_string() } else { format!("No step {want}. Available: {} to {}", l[0]["n"], l[n - 1]["n"]) } }))
}

pub fn texts(src: &str, step: &Value) -> BTreeMap<PathBuf, String> {
    let Some(d) = dir(src) else { return BTreeMap::new() };
    step["files"].as_object().into_iter().flatten().filter_map(|(p, h)| Some((PathBuf::from(p), std::fs::read_to_string(d.join(format!("{}.txt", h.as_str()?))).ok()?))).collect()
}

pub fn back(src: &str, want: &str) -> Result<String, ApiError> {
    let step = pick(src, want)?;
    note(src, &BTreeMap::new(), json!({}));
    let mut done = Vec::new();
    for (p, t) in texts(src, &step) {
        if std::fs::read_to_string(&p).ok().as_deref() != Some(t.as_str()) {
            std::fs::write(&p, t).map_err(|e| ApiError::new("io", format!("Cannot write {}: {e}", p.display())))?;
            done.push(p.file_name().unwrap_or_default().to_string_lossy().into_owned());
        }
    }
    Ok(if done.is_empty() { format!("Already at step {}", step["n"]) } else { format!("Restored step {}: {}. The previous state is saved as a step too", step["n"], done.join(", ")) })
}

fn ago(at: u64) -> String {
    let s = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |t| t.as_secs()).saturating_sub(at);
    if s < 90 { format!("{s} s ago") } else if s < 5400 { format!("{} min ago", s / 60) } else if s < 129_600 { format!("{} h ago", s / 3600) } else { format!("{} d ago", s / 86400) }
}

pub fn shown(src: &str) -> String {
    let l = list(src);
    l.iter().rev().take(20).map(|s| {
        let state = if s["ok"] == true { "ok" } else if s["ok"] == false { "error" } else { "not run" };
        let size = s["tris"].as_u64().map_or(String::new(), |t| format!("  {t} triangles"));
        let bad = s["bad"].as_u64().map_or(String::new(), |b| format!("  {b} issue{}", if b == 1 { "" } else { "s" }));
        let what: Vec<&str> = s["changed"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        format!("Step {}  {}  {state}{size}{bad}  changed: {}", s["n"], ago(s["at"].as_u64().unwrap_or(0)), what.join(", "))
    }).collect::<Vec<_>>().join("\n")
}
