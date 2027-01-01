use super::*;

pub(super) const LIMIT: u64 = 8 << 20;
pub(super) const FILE_LIMIT: u64 = 1 << 20;

pub(super) fn index(bytes: &[u8]) -> Result<Vec<remote::Entry>> {
    let value: Value = serde_json::from_slice(bytes).map_err(|e| bad(format!("Invalid parts directory: {e}")))?;
    let list = value["parts"].as_array().filter(|_| value["format"] == INDEX).ok_or_else(|| bad("Expected livwerk.index/1. Update the Livwerk CLI"))?;
    let mut names = BTreeSet::new();
    let mut entries = Vec::new();
    for raw in list {
        let Some(cards) = raw["cards"].as_array().filter(|a| !a.is_empty() && a.iter().all(|c| valid(c) && complete(c))) else { continue };
        let Some(origin) = origin(raw) else { continue };
        let Some(scope) = remote::Address::parse(&origin.registry).map(|a| a.scope()) else { continue };
        let name = cards[0]["package"]["name"].as_str().unwrap();
        if !name.starts_with(&scope) || cards.iter().any(|c| c["package"]["name"] != name) || !names.insert(name) { continue; }
        entries.push(remote::Entry { name: name.into(), cards: cards.clone(), origin });
    }
    Ok(entries)
}

fn complete(card: &Value) -> bool {
    ["name", "version", "import", "declaredLicense"].iter().all(|&k| card["package"][k].is_string())
}

pub(super) fn origin(raw: &Value) -> Option<Origin> {
    let registry = raw["registry"].as_str().filter(|s| s.starts_with("github:") && remote::Address::parse(s).is_some_and(|a| a.pinned() && a.item.is_empty()))?;
    let digest = raw["digest"].as_str().filter(|s| s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))?;
    Some(Origin { registry: registry.into(), digest: digest.into() })
}

pub(super) fn parse(bytes: &[u8]) -> Result<Catalog> {
    if bytes.len() as u64 > LIMIT { return Err(bad("Registry exceeds 8 MiB")); }
    let value: Value = serde_json::from_slice(bytes).map_err(|e| bad(format!("Invalid registry JSON: {e}")))?;
    if value["format"] != FORMAT || !unique(bytes, &value) { return Err(bad("Expected livwerk.source/1 without duplicate keys")); }
    let list = value["packages"].as_array().filter(|a| (1..=128).contains(&a.len())).ok_or_else(|| bad("Expected 1–128 source packages"))?;
    let mut catalog = Catalog::new();
    for raw in list {
        let item = validate(raw)?;
        let name = item.manifest["name"].as_str().unwrap().to_owned();
        if catalog.insert(name, Rc::new(item)).is_some() { return Err(bad("Duplicate source package")); }
    }
    for (name, item) in &catalog {
        for (dep, v) in &item.requires {
            if !item.origins.contains_key(dep) && !catalog.get(dep).is_some_and(|p| resolve::fits(p.version(), v)) {
                return Err(bad(format!("{name} requires {dep}@{v}, which is neither in this registry nor linked to a GitHub commit")));
            }
        }
    }
    Ok(catalog)
}

fn segment(s: &str) -> bool {
    leaf(s) && s.len() <= 100 && s.as_bytes()[0].is_ascii_alphanumeric() && !s.eq_ignore_ascii_case("node_modules")
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

pub(super) fn allowed(path: &str) -> bool {
    let file = path.rsplit('/').next().unwrap_or_default();
    path.len() <= 240 && path.split('/').all(segment) && !file.eq_ignore_ascii_case("package.json")
        && !file.eq_ignore_ascii_case("livwerk.source.json") && (matches!(file, "LICENSE" | "NOTICE" | "COPYING")
            || [".js", ".mjs", ".json", ".md", ".txt"].iter().any(|ext| file.ends_with(ext)))
}

fn validate(raw: &Value) -> Result<Item> {
    let cards = raw["cards"].as_array().filter(|a| (1..=64).contains(&a.len())).ok_or_else(|| bad("Missing or too many capability cards"))?;
    let files: BTreeMap<String, String> = serde_json::from_value(raw["files"].clone()).map_err(|_| bad("Expected a map of source files to text"))?;
    let requires: BTreeMap<String, String> = serde_json::from_value(raw["requires"].clone()).map_err(|_| bad("Expected a map of required source packages to versions"))?;
    let mut seen = BTreeSet::new();
    if files.len() > 128 || files.iter().any(|(file, text)| !allowed(file) || text.len() as u64 > FILE_LIMIT || !seen.insert(file.to_ascii_lowercase())) {
        return Err(bad("Unsafe, conflicting or oversized source file"));
    }
    let mut origins = BTreeMap::new();
    for (name, link) in raw["origins"].as_object().into_iter().flatten() {
        let link = origin(link).filter(|_| requires.contains_key(name)).ok_or_else(|| bad(format!("Invalid origin of {name}")))?;
        origins.insert(name.clone(), link);
    }
    let identity = &cards[0]["package"];
    let name = identity["name"].as_str().ok_or_else(|| bad("Card needs a package name"))?;
    if name.len() > 160 || !name.trim_start_matches('@').split('/').all(segment) || matches!(name, "livwerk" | "forge") {
        return Err(bad("Reserved or invalid source package name"));
    }
    let mut exports = BTreeMap::new();
    for card in cards {
        let info = &card["package"];
        if !valid(card) || card.to_string().len() as u64 > SIZE || card["title"].as_str().is_some_and(|s| !clean(s))
            || ["name", "version", "declaredLicense"].iter().any(|&k| !info[k].is_string() || info[k] != identity[k]) {
            return Err(bad("Expected valid cards with matching package name, version and declaredLicense"));
        }
        let tail = info["import"].as_str().and_then(|s| s.strip_prefix(name)).ok_or_else(|| bad("Missing card import"))?;
        let entry = card["entry"].as_str().unwrap();
        if !entry.ends_with(".livwerk.js") || !files.contains_key(entry) || exports.insert(format!(".{tail}"), format!("./{entry}")).is_some() {
            return Err(bad(format!("Expected a unique export and matching .livwerk.js source in {name}")));
        }
    }
    let manifest = json!({"name":name,"version":identity["version"],"license":identity["declaredLicense"],"private":true,"exports":exports});
    Ok(Item { manifest, cards: cards.clone(), files, requires, origins, hash: crate::lock::hex(raw.to_string().as_bytes()) })
}
