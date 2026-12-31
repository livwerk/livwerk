use super::*;
use std::process::{Command, Stdio};

const LIMIT: u64 = 8 << 20;
const FILE_LIMIT: u64 = 1 << 20;

fn download(url: &str) -> Result<Vec<u8>> {
    let host = url[8..].split('/').next().unwrap_or_default();
    if host.is_empty() || host.contains('@') || url.contains(['?', '#', '\\']) || url.chars().any(char::is_whitespace) {
        return Err(bad("Expected a public HTTPS registry URL without credentials or query parameters"));
    }
    #[cfg(windows)]
    let curl = PathBuf::from(std::env::var_os("SystemRoot").ok_or_else(|| bad("Missing SystemRoot"))?).join("System32/curl.exe");
    #[cfg(not(windows))]
    let curl = "/usr/bin/curl";
    let mut child = Command::new(curl).args(["-q", "--proto", "=https", "-gfsS", "--max-time", "25", "--max-filesize", &LIMIT.to_string(), "--url", url])
        .stdin(Stdio::null()).stdout(Stdio::piped()).spawn().map_err(|e| bad(format!("Cannot launch system curl: {e}")))?;
    let mut bytes = Vec::new();
    let received = child.stdout.take().unwrap().take(LIMIT + 1).read_to_end(&mut bytes);
    let status = child.wait().map_err(io)?;
    received.map_err(io)?;
    if !status.success() || bytes.len() as u64 > LIMIT { return Err(bad("Cannot download registry (8 MiB maximum)")); }
    Ok(bytes)
}

pub(super) fn load(source: Option<&str>) -> Result<Catalog> {
    let bytes = match source {
        None => include_bytes!("source_registry.json").to_vec(),
        Some(url) if url.starts_with("https://") => download(url)?,
        Some(path) => {
            if path.contains("://") { return Err(bad("Use HTTPS or a local registry file")); }
            let mut bytes = Vec::new();
            open_limited(Path::new(path), false, LIMIT)?.take(LIMIT + 1).read_to_end(&mut bytes).map_err(io)?;
            bytes
        }
    };
    parse(&bytes)
}

fn parse(bytes: &[u8]) -> Result<Catalog> {
    if bytes.len() as u64 > LIMIT { return Err(bad("Registry exceeds 8 MiB")); }
    let value: Value = serde_json::from_slice(bytes).map_err(|e| bad(format!("Invalid registry JSON: {e}")))?;
    if value["format"] != FORMAT || !unique(bytes, &value) { return Err(bad("Expected livwerk.source/1 without duplicate keys")); }
    let list = value["packages"].as_array().filter(|a| (1..=128).contains(&a.len())).ok_or_else(|| bad("Expected 1–128 source packages"))?;
    let mut catalog = Catalog::new();
    for raw in list {
        let item = validate(raw)?;
        let name = item.manifest["name"].as_str().unwrap().to_owned();
        if catalog.insert(name, item).is_some() { return Err(bad("Duplicate source package")); }
    }
    for (name, item) in &catalog {
        for (dep, v) in &item.requires {
            if !catalog.get(dep).is_some_and(|p| p.manifest["version"] == *v) {
                return Err(bad(format!("{name} requires an exact version in this registry: {}", json!(dep))));
            }
        }
    }
    Ok(catalog)
}

fn segment(s: &str) -> bool {
    leaf(s) && s.len() <= 100 && s.as_bytes()[0].is_ascii_alphanumeric() && !s.eq_ignore_ascii_case("node_modules")
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

fn allowed(path: &str) -> bool {
    let file = path.rsplit('/').next().unwrap_or_default();
    path.len() <= 240 && path.split('/').all(segment) && !file.eq_ignore_ascii_case("package.json")
        && !file.eq_ignore_ascii_case("livwerk.source.json") && (matches!(file, "LICENSE" | "NOTICE" | "COPYING")
            || [".js", ".mjs", ".json", ".md", ".txt"].iter().any(|ext| file.ends_with(ext)))
}

fn validate(raw: &Value) -> Result<Item> {
    let cards = raw["cards"].as_array().filter(|a| (1..=64).contains(&a.len())).ok_or_else(|| bad("Missing or too many capability cards"))?;
    let files: BTreeMap<String, String> = serde_json::from_value(raw["files"].clone()).map_err(|_| bad("Expected a map of source files to text"))?;
    let requires = serde_json::from_value(raw["requires"].clone()).map_err(|_| bad("Expected a map of required source packages to exact versions"))?;
    let mut seen = BTreeSet::new();
    if files.len() > 128 || files.iter().any(|(file, text)| !allowed(file) || text.len() as u64 > FILE_LIMIT || !seen.insert(file.to_ascii_lowercase())) {
        return Err(bad("Unsafe, conflicting or oversized source file"));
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
    Ok(Item { manifest, cards: cards.clone(), files, requires, hash: crate::lock::hex(raw.to_string().as_bytes()) })
}

fn text(root: &Path, file: &str) -> Result<String> {
    let mut text = String::new();
    let mut path = root.to_owned();
    for part in file.split('/') {
        path.push(part);
        if path != root.join(file) && !path.symlink_metadata().map_err(io)?.is_dir() { return Err(bad("Expected plain directories")); }
    }
    open_limited(&path, false, FILE_LIMIT)?.take(FILE_LIMIT + 1).read_to_string(&mut text).map_err(io)?;
    Ok(text)
}

pub(super) fn build(paths: &[&str], out: &str) -> Result<String> {
    let mut groups = BTreeMap::<PathBuf, Vec<Value>>::new();
    for path in paths {
        if !path.ends_with(".livwerk.json") { return Err(bad(USAGE)); }
        let dir = Path::new(path).parent().unwrap_or(Path::new("."));
        groups.entry(dir.to_owned()).or_default().push(detail::load(path)?);
    }
    let mut packages = Vec::new();
    let mut total = 0;
    for (dir, cards) in groups {
        let (root, _held) = directory(dir.to_str().filter(|s| !s.is_empty()).unwrap_or("."))?;
        let pkg = text(&root, "package.json")?;
        let pkg: Value = serde_json::from_str(&pkg).map_err(|e| bad(e.to_string()))?;
        let mut paths = BTreeSet::new();
        for card in &cards {
            if pkg["name"] != card["package"]["name"] || pkg["version"] != card["package"]["version"] || pkg["license"] != card["package"]["declaredLicense"] {
                return Err(bad("Card metadata differs from package.json. Regenerate it with inspect --describe --card"));
            }
            paths.insert(card["entry"].as_str().unwrap());
        }
        for file in pkg["files"].as_array().into_iter().flatten() {
            let path = file.as_str().ok_or_else(|| bad("Expected file names in package.json files"))?;
            if path != "*.livwerk.js" { paths.insert(path); }
        }
        for paper in ["LICENSE", "NOTICE", "COPYING"] {
            if root.join(paper).try_exists().map_err(io)? { paths.insert(paper); }
        }
        let mut files = BTreeMap::new();
        for path in paths {
            if !allowed(path) { return Err(bad("Use explicit relative source filenames in package.json files")); }
            let data = text(&root, path)?;
            total += data.len() as u64;
            if total > LIMIT { return Err(bad("Registry exceeds 8 MiB")); }
            files.insert(path, data);
        }
        let requires = pkg.get("dependencies").cloned().unwrap_or_else(|| json!({}));
        packages.push(json!({"cards":cards,"files":files,"requires":requires}));
    }
    let body = pretty(&json!({"format":FORMAT,"packages":packages}));
    parse(body.as_bytes())?;
    File::create_new(out).map_err(io)?.write_all(body.as_bytes()).map_err(io)?;
    Ok(json!({"registry":out,"packages":packages.len()}).to_string())
}
