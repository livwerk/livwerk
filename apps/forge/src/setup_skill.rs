use super::{Change, read};
use engine_api::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;

const FILES: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/skill.rs"));
const LIST: &str = ".livwerk.json";

fn mark(s: &str) -> String {
    format!("{:016x}", crate::fnv(s.replace("\r\n", "\n").as_bytes()))
}

pub fn plan(dir: &Path, remove: bool, notes: &mut Vec<String>) -> Result<Vec<Change>, String> {
    if FILES.is_empty() && !remove {
        return Err("This build of Livwerk was made without the skill files".into());
    }
    let list = read(&dir.join(LIST))?;
    let was: BTreeMap<String, String> = list.as_deref().and_then(|t| serde_json::from_str::<Value>(t).ok()).and_then(|v| serde_json::from_value(v["files"].clone()).ok()).unwrap_or_default();
    let fresh: BTreeMap<&str, &str> = FILES.iter().copied().collect();
    let mut all = Vec::new();
    let mut kept = BTreeMap::new();
    let names: std::collections::BTreeSet<&str> = was.keys().map(String::as_str).filter(|n| !n.split(['/', '\\']).any(|p| p == ".." || p.contains(':') || p.is_empty())).chain(fresh.keys().copied()).collect();
    for name in names {
        let path = dir.join(name);
        let before = read(&path)?;
        let mine = before.as_deref().is_none_or(|t| was.get(name) == Some(&mark(t)) || fresh.get(name).is_some_and(|f| mark(f) == mark(t)));
        if !mine {
            notes.push(format!("kept {}: it was edited. Delete it and run setup again for the current version", super::slashed(&path)));
            was.get(name).into_iter().for_each(|m| drop(kept.insert(name.to_string(), m.clone())));
            continue;
        }
        let want = if remove { None } else { fresh.get(name) };
        let same = want.zip(before.as_deref()).is_some_and(|(f, t)| mark(f) == mark(t));
        if let Some(f) = want {
            kept.insert(name.to_string(), mark(f));
        }
        let after = if same { before.clone() } else { want.map(|f| f.to_string()) };
        all.push(Change { path, before, after });
    }
    let after = (!remove).then(|| json!({"version": env!("CARGO_PKG_VERSION"), "files": kept}).to_string() + "\n");
    all.push(Change { path: dir.join(LIST), before: list, after });
    Ok(all)
}
