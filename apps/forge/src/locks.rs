use crate::script::Core;
use crate::space::World;
use crate::stage::Stage;
use engine_api::{Value, json};
use std::collections::BTreeMap;

fn under(path: &str, top: &str) -> bool {
    path == top || path.strip_prefix(top).is_some_and(|r| r.starts_with('.'))
}

fn now(core: &Core) -> BTreeMap<String, Value> {
    let l = core.manifest["parts"].as_array().cloned().unwrap_or_default();
    let kept: Vec<&Value> = l.iter().filter(|p| p["lock"].is_array()).collect();
    if kept.is_empty() {
        return BTreeMap::new();
    }
    let shapes = crate::compare::shapes(&World::of(core.ctx.get::<Stage>()));
    let sum = |v: Vec<String>| format!("{:016x}", crate::fnv(v.join("|").as_bytes()));
    kept.into_iter().filter_map(|p| {
        let path = p["path"].as_str()?;
        let mine = || l.iter().filter(|q| q["path"].as_str().is_some_and(|x| under(x, path)));
        let out: serde_json::Map<String, Value> = p["lock"].as_array()?.iter().filter_map(Value::as_str).map(|w| (w.to_string(), json!(match w {
            "transform" => sum(vec![p["at"].to_string()]),
            "material" => sum(mine().map(|q| format!("{}{}{}", q["path"], q["mat"][1], q["params"])).collect()),
            _ => sum(mine().map(|q| format!("{}{}{}{}", q["path"], q["made"], q["steps"], q["params"])).chain(shapes.iter().filter(|(n, _)| under(n, path)).map(|(n, h)| format!("{n}{h}"))).collect()),
        }))).collect();
        Some((path.to_string(), Value::Object(out)))
    }).collect()
}

pub fn check(core: &Core, src: &str) -> Vec<String> {
    let l = now(core);
    let Some(file) = crate::steps::dir(src).map(|d| d.join("locks.json")) else { return Vec::new() };
    let old: BTreeMap<String, Value> = std::fs::read_to_string(&file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    if l.is_empty() && old.is_empty() {
        return Vec::new();
    }
    let say = |w: &str| match w { "transform" => "transform", "material" => "material", _ => "geometry" };
    let bad: Vec<String> = if core.accept { Vec::new() } else {
        l.iter().filter_map(|(p, v)| {
            let was = old.get(p)?;
            let what: Vec<&str> = v.as_object()?.iter().filter(|(k, h)| was[*k].is_string() && was[*k] != **h).map(|(k, _)| say(k)).collect();
            (!what.is_empty()).then(|| format!("{p}: locked {} changed", what.join(", ")))
        }).chain(old.keys().filter(|k| !l.contains_key(*k)).map(|k| format!("{k} was locked and is now missing (renamed, removed, or its lock was dropped)"))).collect()
    };
    if bad.is_empty() {
        let _ = std::fs::write(file, json!(l).to_string());
    }
    bad
}
