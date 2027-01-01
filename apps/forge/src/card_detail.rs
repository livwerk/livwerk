use super::{ApiError, Path, SIZE, Value, bad, clean, directory, json, leaf, read_card, unsafe_path};

pub(super) fn load(file: &str) -> Result<Value, ApiError> {
    if !clean(file) || file.len() > 4096 || file.starts_with('\\') || file.starts_with("//") {
        return Err(unsafe_path());
    }
    let path = Path::new(file);
    let name = path.file_name().and_then(|n| n.to_str()).filter(|s| leaf(s)).ok_or_else(unsafe_path)?;
    let dir = path.parent().and_then(|p| p.to_str()).ok_or_else(unsafe_path)?;
    let (root, _held) = directory(if dir.is_empty() { "." } else { dir })?;
    if crate::bale::is(file) { return super::bundle::read(&root.join(name)); }
    read_card(&root.join(name), &mut 0, true)
}

fn clipped(v: &Value) -> bool {
    match v {
        Value::String(s) => s.ends_with('…') || matches!(s.as_str(), "[object]" | "[function]")
            || s.strip_prefix('[').and_then(|n| n.strip_suffix(']')).and_then(|n| n.parse::<usize>().ok()).is_some_and(|n| n > 8),
        Value::Array(a) => a.iter().any(clipped),
        Value::Object(m) => m.values().any(clipped),
        _ => false,
    }
}

pub(super) fn read(file: &str, args: &[&str]) -> Result<String, ApiError> {
    let usage = || ApiError::bad_args("livwerk inspect card.livwerk.json --describe [--param name] [--slot name]");
    let ["--describe", options @ ..] = args else { return Err(usage()) };
    let (mut param, mut slot) = (None, None);
    for pair in options.chunks(2) {
        match pair {
            ["--param", name] if param.is_none() && clean(name) => param = Some(*name),
            ["--slot", name] if slot.is_none() && clean(name) => slot = Some(*name),
            _ => return Err(usage()),
        }
    }
    let card = load(file)?;
    let mut out = json!({});
    if crate::bale::is(file) { out["source"] = json!("Author card attached; source not verified"); }
    if let Some(pkg) = card.get("package") { out["package"] = pkg.clone(); }
    let mut incomplete = Vec::new();
    for key in ["name", "title", "provide", "preset"] {
        if let Some(v) = card.get(key) {
            if !v.is_string() { return Err(bad()); }
            if clipped(v) { incomplete.push(key); }
            out[key] = v.clone();
        }
    }
    for (key, count, names, limit, wanted) in [
        ("params", "paramCount", "paramNames", 48, param),
        ("slots", "slotCount", "slotNames", 32, slot),
    ] {
        let total = card[count].as_u64().ok_or_else(bad)?;
        let empty = json!({});
        let map = card.get(key).unwrap_or(&empty).as_object().ok_or_else(bad)?;
        if map.len() > limit || map.len() as u64 > total { return Err(bad()); }
        let partial = total != map.len() as u64;
        if partial { incomplete.push(key); }
        out[count] = json!(total);
        if let Some(name) = wanted {
            let Some(d) = map.get(name) else {
                let reason = if partial { "cannot be confirmed from an incomplete summary" } else { "is not declared" };
                return Err(ApiError::bad_args(format!("Card {key} entry {reason}: {name}")));
            };
            if !d["type"].is_string() { return Err(bad()); }
            if key == "params" && (d.get("default").is_none() || d.get("value").is_none()) {
                return Err(ApiError::bad_args("Incomplete parameter summary: default or value is missing"));
            }
            if clipped(d) || d.get("ofCount").is_some() { incomplete.push(if key == "params" { "paramDetail" } else { "slotDetail" }); }
            out[key] = json!({ (name): d });
        } else if options.is_empty() {
            out[names] = json!(map.keys().collect::<Vec<_>>());
        }
    }
    let total = card["presetCount"].as_u64().ok_or_else(bad)?;
    let presets = card["presets"].as_array().ok_or_else(bad)?;
    if presets.len() > 32 || presets.len() as u64 > total || !presets.iter().all(Value::is_string) { return Err(bad()); }
    if total != presets.len() as u64 || clipped(&card["presets"]) { incomplete.push("presets"); }
    out["presetCount"] = json!(total);
    if options.is_empty() { out["presets"] = card["presets"].clone(); }
    if !incomplete.is_empty() { out["incomplete"] = json!(incomplete); }
    let text = out.to_string();
    if text.len() > SIZE as usize { return Err(bad()); }
    Ok(text)
}
