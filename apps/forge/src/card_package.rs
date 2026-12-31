use super::{Path, SIZE, Value, fs, json, leaf, open, unique};
use crate::pkgs::Pkg;
use std::io::{ErrorKind, Read};

fn segment(s: &str) -> bool {
    leaf(s) && s.as_bytes()[0].is_ascii_alphanumeric()
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

fn name(s: &str) -> bool {
    if s.len() > 214 || s.bytes().any(|b| b.is_ascii_uppercase()) { return false; }
    match s.strip_prefix('@') {
        Some(rest) => rest.split_once('/').is_some_and(|(scope, part)| segment(scope) && segment(part)),
        None => segment(s) && !matches!(s, "node_modules" | "favicon.ico"),
    }
}

fn version(s: &str) -> bool {
    fn number(n: &str) -> bool {
        !n.is_empty() && (n == "0" || !n.starts_with('0')) && n.bytes().all(|b| b.is_ascii_digit())
    }
    fn ids(s: &str, pre: bool) -> bool {
        s.split('.').all(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            && (!pre || !id.bytes().all(|b| b.is_ascii_digit()) || number(id)))
    }
    if s.len() > 128 { return false; }
    let (s, build) = s.split_once('+').map_or((s, None), |(a, b)| (a, Some(b)));
    let (core, pre) = s.split_once('-').map_or((s, None), |(a, b)| (a, Some(b)));
    core.split('.').count() == 3 && core.split('.').all(number)
        && pre.is_none_or(|x| ids(x, true)) && build.is_none_or(|x| ids(x, false))
}

fn license(s: &str) -> bool {
    matches!(s, "MIT" | "MIT-0" | "ISC" | "Apache-2.0" | "BSD-2-Clause" | "BSD-3-Clause"
        | "0BSD" | "Zlib" | "Unlicense" | "MPL-2.0" | "BSL-1.0" | "EPL-2.0"
        | "CC0-1.0" | "CC-BY-4.0" | "CC-BY-SA-4.0" | "CC-BY-ND-4.0" | "CC-BY-NC-4.0"
        | "CC-BY-NC-SA-4.0" | "CC-BY-NC-ND-4.0" | "OFL-1.1"
        | "GPL-2.0-only" | "GPL-2.0-or-later" | "GPL-3.0-only" | "GPL-3.0-or-later"
        | "LGPL-2.1-only" | "LGPL-2.1-or-later" | "LGPL-3.0-only" | "LGPL-3.0-or-later"
        | "AGPL-3.0-only" | "AGPL-3.0-or-later")
}

fn spec(s: &str, base: &str) -> bool {
    s.len() <= 512 && (s == base || s.strip_prefix(base).and_then(|r| r.strip_prefix('/'))
        .is_some_and(|tail| tail.split('/').all(segment)))
}

pub(super) fn valid(v: &Value) -> bool {
    let Some(m) = v.as_object() else { return false };
    !m.is_empty() && m.iter().all(|(k, x)| x.as_str().is_some_and(|s| match k.as_str() {
        "name" => name(s),
        "version" => version(s),
        "declaredLicense" => license(s),
        "import" => v["name"].as_str().is_some_and(|base| spec(s, base)),
        _ => false,
    }))
}

fn nearest(file: &Path) -> Option<Pkg> {
    if !fs::symlink_metadata(file).ok()?.is_file() { return None; }
    for dir in file.parent()?.ancestors().take(64) {
        if !fs::symlink_metadata(dir).ok()?.is_dir() { return None; }
        let path = dir.join("package.json");
        match fs::symlink_metadata(&path) {
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            Ok(_) => (),
            Err(_) => return None,
        }
        let mut bytes = Vec::new();
        open(&path, false).ok()?.take(SIZE + 1).read_to_end(&mut bytes).ok()?;
        if bytes.len() as u64 > SIZE { return None; }
        let json: Value = serde_json::from_slice(&bytes).ok()?;
        if !json.is_object() || !unique(&bytes, &json) { return None; }
        return Some(Pkg { dir: dir.to_owned(), json });
    }
    None
}

fn import(pkg: &Pkg, file: &Path) -> Option<String> {
    let relative = file.strip_prefix(&pkg.dir).ok()?.iter().map(|x| x.to_str()).collect::<Option<Vec<_>>>()?.join("/");
    if !relative.split('/').all(segment) { return None; }
    let target = format!("./{relative}");
    let exports = &pkg.json["exports"];
    let key = if exports.as_str() == Some(target.as_str()) {
        "."
    } else {
        let map = exports.as_object()?;
        if !map.keys().all(|k| k.starts_with('.')) { return None; }
        if map.get(".").and_then(Value::as_str) == Some(target.as_str()) {
            "."
        } else {
            let mut hits = map.iter().filter(|(k, v)| k.starts_with("./") && !k.contains('*') && v.as_str() == Some(target.as_str()));
            let key = hits.next()?.0.as_str();
            if hits.next().is_some() { return None; }
            key
        }
    };
    let specifier = format!("{}{}", pkg.name(), key.strip_prefix('.')?);
    if !spec(&specifier, pkg.name()) || pkg.export(key, false).ok()? != file { return None; }
    Some(specifier)
}

pub(super) fn identity(file: &Path) -> Option<Value> {
    let pkg = nearest(file)?;
    let mut out = json!({});
    if name(pkg.name()) {
        out["name"] = json!(pkg.name());
        if let Some(s) = import(&pkg, file) { out["import"] = json!(s); }
    }
    if let Some(s) = pkg.json["version"].as_str().filter(|s| version(s)) { out["version"] = json!(s); }
    if let Some(s) = pkg.json["license"].as_str().filter(|s| license(s)) { out["declaredLicense"] = json!(s); }
    valid(&out).then_some(out)
}
