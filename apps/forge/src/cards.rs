use engine_api::{ApiError, Value, json};
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

const SIZE: u64 = 64 * 1024;
fn card_name(s: &str) -> bool { s.ends_with(".livwerk.json") || s.ends_with(".forge.json") }
type Requirements<'a> = BTreeMap<&'a str, f64>;

fn usage() -> ApiError {
    ApiError::bad_args("Usage: livwerk inspect <file.livwerk.js> --describe --card <new.livwerk.json>, or livwerk inspect <card folder> --provide <type> [--match span=0.128]")
}

#[path = "card_detail.rs"]
mod detail;
#[path = "card_bundle.rs"] mod bundle;
pub(crate) use bundle::attachment;
#[cfg(not(target_arch = "wasm32"))]
#[path = "card_contract.rs"] mod contract;
#[path = "card_package.rs"]
mod package;
#[cfg(not(target_arch = "wasm32"))]
#[path = "source.rs"] mod source;
#[cfg(not(target_arch = "wasm32"))] pub(crate) use source::publish;

pub(crate) fn early(argv: &[String]) -> Option<Result<String, ApiError>> {
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(result) = source::early(argv) { return Some(result); }
    if argv.iter().any(|a| a == "--describe") {
        let args: Vec<_> = argv.iter().map(String::as_str).filter(|a| !matches!(*a, "--json" | "--quiet")).collect();
        if let ["inspect", file, rest @ ..] = args.as_slice() && (card_name(file) || crate::bale::is(file)) {
            return Some(detail::read(file, rest));
        }
        if args.contains(&"inspect") && args.iter().any(|s| crate::bale::is(s)) {
            return Some(Err(ApiError::bad_args("Usage: livwerk inspect package.livwerk.zip --describe [--param name] [--slot name]")));
        }
    }
    if argv.iter().any(|a| a == "--for" || a.starts_with("--for=")) {
        let args: Vec<_> = argv.iter().map(String::as_str).filter(|a| !matches!(*a, "--json" | "--quiet")).collect();
        if args.contains(&"inspect") {
            return Some(match args.as_slice() {
                ["inspect", dir, "--for", file, "--slot", slot] if clean(slot) => by_slot(dir, file, slot),
                _ => Err(ApiError::bad_args("Usage: livwerk inspect <card folder> --for <card.livwerk.json|package.livwerk.zip> --slot handle, without other filters")),
            });
        }
    }
    if !argv.iter().any(|a| a == "inspect") || !argv.iter().any(|a| matches!(a.split('=').next(), Some("--provide" | "--match" | "--card"))) {
        return None;
    }
    let args: Vec<_> = argv.iter().map(String::as_str).filter(|a| !matches!(*a, "--json" | "--quiet")).collect();
    match args.as_slice() {
        ["inspect", src, "--describe", "--card", out] if !src.starts_with("--") && crate::pkg::script_name(src) && !out.starts_with("--") && card_name(out) => None,
        ["inspect", dir, "--provide", kind, pairs @ ..] => Some(query(dir, kind, pairs)),
        _ => Some(Err(usage())),
    }
}

fn clean(s: &str) -> bool {
    !s.is_empty() && s.trim() == s && !s.chars().any(char::is_control) && !s.starts_with("--")
}

pub(crate) fn leaf(s: &str) -> bool {
    let base = s.split('.').next().unwrap_or_default().trim_end().to_ascii_uppercase();
    if matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$") { return false; }
    if let Some(port) = base.strip_prefix("COM").or_else(|| base.strip_prefix("LPT"))
        && matches!(port, "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³") { return false; }
    clean(s) && !s.contains(['/', '\\', ':']) && !s.ends_with('.') && s.len() <= 255
}

fn portable(v: &Value) -> bool {
    let safe = |s: &str| !s.contains(['/', '\\']);
    match v {
        Value::String(s) => safe(s),
        Value::Object(m) => m.iter().all(|(k, v)| {
            let unit = k == "unit" && v.as_str().is_some_and(|s| s.split('/').all(|part| {
                !part.is_empty() && part.chars().all(|c| c.is_alphanumeric() || "·°%^-".contains(c))
            }));
            safe(k) && (unit || portable(v))
        }),
        Value::Array(a) => a.iter().all(portable),
        _ => true,
    }
}

fn bad() -> ApiError {
    ApiError::bad_args("Invalid card, or it contains paths or is too large. Only local factory cards of format 1 up to 64 KiB are accepted")
}

fn valid(v: &Value) -> bool {
    v["format"] == 1 && v["kind"] == "factory" && v["entry"].as_str().is_some_and(|s| {
        s.len() <= 512 && crate::pkg::script_name(s) && s.split('/').all(leaf)
    }) && v.as_object().is_some_and(|m| m.iter().all(|(k, x)| match k.as_str() {
            "entry" => true,
            "package" => package::valid(x),
            _ => !k.contains(['/', '\\']) && portable(x),
        }))
        && v.get("provide").is_none_or(|p| p.as_str().is_some_and(clean))
        && v.get("title").is_none_or(|p| p.as_str().is_some_and(|s| s.len() <= 384))
}

pub(super) fn save(file: &Path, out: &str, description: &str) -> Result<String, ApiError> {
    let target = Path::new(out);
    if !card_name(out) || !target.file_name().and_then(|n| n.to_str()).is_some_and(leaf) {
        return Err(usage());
    }
    let v = describe_card(file, description)?;
    let text = v.to_string();
    if text.len() > SIZE as usize { return Err(bad()); }
    let mut f = File::create_new(target).map_err(|e| ApiError::bad_args(format!("Cards are only written to new files: {e}")))?;
    f.write_all(text.as_bytes()).map_err(|e| ApiError::bad_args(format!("Cannot write the card: {e}")))?;
    Ok(text)
}

fn describe_card(file: &Path, description: &str) -> Result<Value, ApiError> {
    let mut v: Value = serde_json::from_str(description).map_err(|_| bad())?;
    v.as_object_mut().ok_or_else(bad)?.remove("package");
    if let Some(pkg) = package::identity(file) { v["package"] = pkg; }
    let mut entry = vec![file.file_name().and_then(|n| n.to_str()).ok_or_else(bad)?];
    let mut parent = file.parent();
    if crate::pkg::part_name(entry[0].as_ref()) {
        entry.push(parent.and_then(Path::file_name).and_then(|n| n.to_str()).ok_or_else(bad)?);
        parent = parent.and_then(Path::parent);
    }
    if parent.and_then(Path::file_name).is_some_and(|n| n == "parts") { entry.push("parts"); }
    entry.reverse();
    v["entry"] = json!(entry.join("/"));
    v["format"] = json!(1);
    if !valid(&v) { return Err(bad()); }
    Ok(v)
}

fn unknown() -> (&'static str, &'static str) { ("unknown", "incomplete") }

fn fits(card: &Value, key: &str, value: f64) -> (&'static str, &'static str) {
    let no = |why: &'static str| ("incompatible", why);
    let Some(params) = card["params"].as_object() else { return unknown() };
    let Some(count) = card["paramCount"].as_u64() else { return unknown() };
    if count < params.len() as u64 || params.len() > 48 { return unknown(); }
    let Some(d) = params.get(key) else {
        return if count == params.len() as u64 { no("missing") } else { unknown() };
    };
    let result = constraints(d, value);
    if result.0 != "compatible" { return result; }
    match (card["derived"].as_bool(), d.get("locked")) {
        (Some(false), None) => result,
        (Some(_), Some(Value::Bool(false))) => result,
        (Some(true), Some(Value::Bool(true))) => {
            let Some(current) = d["value"].as_f64().filter(|v| v.is_finite()) else { return unknown() };
            if current == value { return result; }
            if constraints(d, current).0 != "compatible" { return unknown(); }
            no("locked")
        }
        _ => ("unknown", "locks"),
    }
}

fn constraints(d: &Value, value: f64) -> (&'static str, &'static str) {
    let no = |why: &'static str| ("incompatible", why);
    let Some(ty) = d["type"].as_str() else { return unknown() };
    match ty {
        "number" | "int" | "enum" => (),
        "color" | "text" | "bool" | "look" | "any" => return no("type"),
        _ => return unknown(),
    }
    let bound = |k: &str, fallback| d.get(k).map_or(Some(fallback), Value::as_f64);
    let (Some(lo), Some(hi)) = (bound("min", f64::NEG_INFINITY), bound("max", f64::INFINITY)) else { return unknown() };
    if lo >= hi { return unknown(); }
    if value < lo { return no("min"); }
    if value > hi { return no("max"); }
    if ty == "int" {
        let Some(step) = d["step"].as_f64() else { return unknown() };
        let start = if lo.is_finite() { lo } else { 0.0 };
        if step < 1.0 || step.fract() != 0.0 || start.fract() != 0.0 || (hi.is_finite() && hi.fract() != 0.0) { return unknown(); }
        if value.fract() != 0.0 || (value - start) % step != 0.0 { return no("step"); }
    }
    if ty == "enum" {
        let Some(items) = d["of"].as_array() else { return unknown() };
        if items.is_empty() || items.len() > 16 { return unknown(); }
        if !items.iter().any(|v| v.as_f64() == Some(value)) {
            if d.get("ofCount").is_some_and(|n| n.as_u64() != Some(items.len() as u64)) { return unknown(); }
            return no("enum");
        }
    }
    ("compatible", "")
}

fn candidate(card: &Value, name: &str, required: &Requirements) -> Value {
    let mut result = json!({"card":name,"entry":card["entry"],"title":card["title"],"status":"compatible"});
    if let Some(pkg) = card.get("package") { result["package"] = pkg.clone(); }
    for (&key, &v) in required {
        let (status, reason) = fits(card, key, v);
        if status == "compatible" { continue; }
        result["status"] = json!(status);
        result["param"] = json!(key);
        result["reason"] = json!(reason);
        if status == "incompatible" { break; }
    }
    result
}

fn io(e: std::io::Error) -> ApiError { ApiError::bad_args(format!("Cannot read the card: {e}")) }

fn unsafe_path() -> ApiError { ApiError::bad_args("Only plain local folders and files are accepted, without links, parent segments or device paths") }

fn open(path: &Path, dir: bool) -> Result<File, ApiError> { open_limited(path, dir, SIZE) }

fn open_limited(path: &Path, dir: bool, limit: u64) -> Result<File, ApiError> {
    let mut opts = OpenOptions::new();
    opts.read(true);
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::OpenOptionsExt;
        let (no_follow, directory) = if cfg!(any(target_arch = "arm", target_arch = "aarch64")) { (0o100000, 0o40000) } else { (0o400000, 0o200000) };
        let nonblock = 0o4000;
        opts.custom_flags(no_follow | nonblock | if dir { directory } else { 0 });
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        let open_reparse_point = 0x00200000;
        let backup_semantics = 0x02000000;
        opts.share_mode(1).custom_flags(open_reparse_point | backup_semantics);
    }
    let check = |m: fs::Metadata| {
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if m.file_attributes() & 0x400 != 0 { return Err(unsafe_path()); }
        }
        if !(if dir { m.is_dir() } else { m.is_file() }) { return Err(unsafe_path()); }
        if !dir && m.len() > limit { return Err(bad()); }
        Ok(())
    };
    check(fs::symlink_metadata(path).map_err(io)?)?;
    let f = opts.open(path).map_err(io)?;
    check(f.metadata().map_err(io)?)?;
    Ok(f)
}

fn directory(dir: &str) -> Result<(PathBuf, Vec<File>), ApiError> {
    if !cfg!(any(windows, target_os = "linux")) { return Err(unsafe_path()); }
    if !clean(dir) || dir.starts_with('\\') || dir.starts_with("//") || dir.len() > 4096 { return Err(unsafe_path()); }
    let mut root = PathBuf::new();
    let mut held = Vec::new();
    let path = Path::new(dir);
    for c in path.components() {
        match c {
            Component::CurDir => continue,
            Component::Prefix(p) if matches!(p.kind(), std::path::Prefix::Disk(_)) && path.is_absolute() => { root.push(c); continue; }
            Component::RootDir => root.push(c),
            Component::Normal(n) if n.to_str().is_some_and(leaf) && held.len() < 64 => root.push(c),
            _ => return Err(unsafe_path()),
        }
        held.push(open(&root, true)?);
        #[cfg(target_os = "linux")]
        {
            use std::os::fd::AsRawFd;
            root = PathBuf::from(format!("/proc/self/fd/{}", held.last().unwrap().as_raw_fd()));
        }
    }
    if root.as_os_str().is_empty() { root.push("."); }
    Ok((root, held))
}

fn interface(kind: &str) -> bool {
    clean(kind) && kind.encode_utf16().count() <= 96 && !kind.ends_with('…')
}

fn parameter(k: &str) -> bool {
    clean(k) && k != "preset" && k.len() <= 128 && !k.contains('=')
}

fn query(dir: &str, kind: &str, pairs: &[&str]) -> Result<String, ApiError> {
    if !interface(kind) || pairs.len() > 32 { return Err(usage()); }
    let mut required = Requirements::new();
    for pair in pairs.chunks(2) {
        let ["--match", kv] = pair else { return Err(usage()) };
        let Some((k, s)) = kv.split_once('=') else { return Err(usage()) };
        let Some(v) = s.parse::<f64>().ok().filter(|x| x.is_finite()) else { return Err(usage()) };
        if !parameter(k) || required.insert(k, v).is_some() { return Err(usage()); }
    }
    let (root, _held) = directory(dir)?;
    search(&root, &list(&root, None)?, kind, &required, None)
}

fn list(root: &Path, demand: Option<&str>) -> Result<Vec<String>, ApiError> {
    let mut names = Vec::new();
    let mut hits = 0;
    for (i, item) in fs::read_dir(root).map_err(io)?.enumerate() {
        if i >= 1024 { return Err(ApiError::bad_args("A folder may hold at most 1024 entries")); }
        let name = item.map_err(io)?.file_name();
        let Some(name) = name.to_str() else { continue };
        if demand == Some(name) { hits += 1; }
        if !card_name(name) { continue; }
        if !leaf(name) { return Err(unsafe_path()); }
        if names.len() >= 128 { return Err(ApiError::bad_args("At most 128 cards")); }
        names.push(name.to_owned());
    }
    if demand.is_some() && hits != 1 {
        return Err(ApiError::bad_args("Give the exact, case-sensitive name of the one requirement card or package in the same folder"));
    }
    names.sort();
    Ok(names)
}

fn fields(v: &Value) -> usize {
    match v {
        Value::Object(m) => m.len() + m.values().map(fields).sum::<usize>(),
        Value::Array(a) => a.iter().map(fields).sum(),
        _ => 0,
    }
}

fn unique(bytes: &[u8], card: &Value) -> bool {
    let (mut quoted, mut escape, mut count) = (false, false, 0usize);
    for &b in bytes {
        match b {
            _ if escape => escape = false,
            b'\\' if quoted => escape = true,
            b'"' => quoted = !quoted,
            b':' if !quoted => count += 1,
            _ => (),
        }
    }
    count == fields(card)
}

fn read_card(path: &Path, total: &mut usize, strict: bool) -> Result<Value, ApiError> {
    let mut bytes = Vec::new();
    open(path, false)?.take(SIZE + 1).read_to_end(&mut bytes).map_err(io)?;
    *total += bytes.len();
    if bytes.len() > SIZE as usize || *total > 2 * 1024 * 1024 { return Err(bad()); }
    parse_card(&bytes, strict)
}

fn parse_card(bytes: &[u8], strict: bool) -> Result<Value, ApiError> {
    let card: Value = serde_json::from_slice(bytes).map_err(|_| bad())?;
    if (strict || card.get("package").is_some()) && !unique(bytes, &card) { return Err(ApiError::bad_args("The card has duplicate JSON fields")); }
    if !valid(&card) { return Err(bad()); }
    Ok(card)
}

fn by_slot(dir: &str, file: &str, slot: &str) -> Result<String, ApiError> {
    let zip = crate::bale::is(file);
    if !leaf(file) || !(zip || card_name(file)) { return Err(unsafe_path()); }
    let (root, _held) = directory(dir)?;
    let names = list(&root, Some(file))?;
    let mut total = 0;
    let path = root.join(file);
    let card = if zip { bundle::read_counted(&path, &mut total)? }
        else { read_card(&path, &mut total, true)? };
    let incomplete = || ApiError::bad_args("The slot summary of the requirement card is missing, truncated or inconsistent");
    let missing = || ApiError::bad_args(format!("The requirement card declares no slot {slot}"));
    let count = card["slotCount"].as_u64().ok_or_else(incomplete)?;
    if count == 0 && card.get("slots").is_none() { return Err(missing()); }
    let slots = card["slots"].as_object().ok_or_else(incomplete)?;
    if count > 32 || count != slots.len() as u64 { return Err(incomplete()); }
    let d = slots.get(slot).ok_or_else(missing)?;
    let kind = d["type"].as_str().filter(|s| interface(s)).ok_or_else(|| {
        ApiError::bad_args("The slot type is missing, truncated or cannot be used as --provide")
    })?;
    let unsupported = || ApiError::bad_args("The slot constraints cannot be expressed as --match. Up to 16 public parameters with finite numbers are supported");
    if d.as_object().unwrap().keys().any(|k| !matches!(k.as_str(), "type" | "note" | "match" | "replacement" | "derived")) {
        return Err(unsupported());
    }
    let mut required = Requirements::new();
    if let Some(m) = d.get("match") {
        let pairs = m.as_object().ok_or_else(unsupported)?;
        if pairs.len() > 16 { return Err(unsupported()); }
        for (k, v) in pairs {
            let value = v.as_f64().filter(|x| x.is_finite()).ok_or_else(unsupported)?;
            if !parameter(k) || v.as_i64().is_some_and(|n| value as i128 != n as i128)
                || v.as_u64().is_some_and(|n| value as i128 != n as i128) {
                return Err(unsupported());
            }
            required.insert(k.as_str(), value);
        }
    }
    search(&root, &names, kind, &required, Some((file, &card, total)))
}

fn search(root: &Path, names: &[String], kind: &str, required: &Requirements, source: Option<(&str, &Value, usize)>) -> Result<String, ApiError> {
    let mut candidates = Vec::new();
    let mut total = source.map_or(0, |(_, _, size)| size);
    for name in names {
        let loaded;
        let card = match source {
            Some((file, card, _)) if file == name.as_str() => card,
            _ => {
                loaded = read_card(&root.join(name), &mut total, false)?;
                &loaded
            }
        };
        if card["provide"] == kind { candidates.push(candidate(card, name, required)); }
    }
    let out = json!({"provide":kind,"match":required,"scanned":names.len(),"candidates":candidates}).to_string();
    if out.len() > SIZE as usize { return Err(ApiError::bad_args("The result exceeds 64 KiB. Split the folder")); }
    Ok(out)
}
