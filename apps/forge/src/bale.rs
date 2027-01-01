use crate::pkg::Libs;
use engine_api::ApiError;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

pub fn is(p: &str) -> bool {
    p.ends_with(".livwerk.zip") || p.ends_with(".forge.zip")
}

fn under(home: &Path, p: &Path) -> Option<String> {
    let p = std::path::absolute(p).ok()?;
    let r = p.strip_prefix(home).ok()?;
    r.components().all(|c| matches!(c, Component::Normal(_))).then(|| r.to_string_lossy().replace('\\', "/"))
}

pub fn pack(script: &Path, libs: &Libs, inputs: &BTreeSet<PathBuf>, card: Option<&[u8]>) -> Result<(Vec<u8>, Vec<String>), String> {
    let script = std::path::absolute(script).map_err(|e| e.to_string())?;
    let own: BTreeSet<PathBuf> = libs.used.values().map(|p| std::path::absolute(p).unwrap_or_else(|_| p.clone())).collect();
    let all: Vec<PathBuf> = libs.sources.keys().chain(inputs).map(|p| std::path::absolute(p).unwrap_or_else(|_| p.clone())).filter(|p| !own.contains(p) && !own.iter().any(|d| d.is_dir() && p.starts_with(d)) && !crate::jslib::is(p)).collect();
    let near = script.parent().unwrap_or(Path::new("")).to_path_buf();
    let mut home = near.clone();
    while !all.iter().all(|p| p.starts_with(&home)) {
        if !home.pop() || home.parent().is_none() {
            return Err(format!("Cannot pack files outside the script folder: {}", all.iter().filter(|p| !p.starts_with(&near)).map(|p| p.display().to_string()).collect::<Vec<_>>().join(", ")));
        }
    }
    if home != near && let Some(p) = crate::pkgs::above(&home).last() {
        home = p.dir;
    }
    let from = under(&home, &near).filter(|p| !p.is_empty()).map_or(String::new(), |p| format!("{p}/"));
    let mut l: BTreeMap<String, PathBuf> = BTreeMap::new();
    for (id, p) in &libs.used {
        match id.split_once(':') {
            Some(("part", id)) => drop(l.insert(format!("{from}parts/{id}.livwerk.{}", if p.extension().is_some_and(|e| e == "ts") { "ts" } else { "js" }), p.clone())),
            Some(("asset", id)) => {
                for f in std::fs::read_dir(p).into_iter().flatten().flatten().filter(|f| f.path().is_file()) {
                    l.insert(format!("{from}assets/{id}/{}", f.file_name().to_string_lossy()), f.path());
                }
            }
            _ => {}
        }
    }
    for p in all {
        for d in p.ancestors().skip(1).take_while(|d| d.starts_with(&home)).map(|d| d.join("package.json")).filter(|f| f.is_file()).collect::<Vec<_>>() {
            under(&home, &d).into_iter().for_each(|n| drop(l.insert(n, d.clone())));
        }
        under(&home, &p).into_iter().for_each(|n| drop(l.insert(n, p.clone())));
    }
    let files = l.iter().map(|(n, p)| Ok((n.as_str(), std::fs::read(p).map_err(|e| format!("Cannot read {}: {e}", p.display()))?))).collect::<Result<Vec<_>, String>>()?;
    let more = libs.taken.pack(&home)?;
    let entry = format!("{from}{}", script.file_name().unwrap_or_default().to_string_lossy());
    let mark = [("entry.txt", entry.as_bytes())];
    let mut items = files.iter().map(|(n, b)| (*n, b.as_slice())).chain(more.iter().map(|(n, b)| (n.as_str(), b.as_slice()))).chain(mark).collect::<Vec<_>>();
    if let Some(bytes) = card {
        items.push((CARD, bytes));
        if !l.get(&entry).is_some_and(|p| p == &script) || items.len() > COUNT || items.iter().map(|(_, b)| b.len() as u64).sum::<u64>() > LIMIT {
            return Err("The package with a card lacks its factory or exceeds the limits".into());
        }
    }
    let zip = crate::print::zip(&items);
    if card.is_some() && embedded(&zip).as_deref() != card { return Err("The package with a card has a name conflict, a wrong format or exceeds the limits".into()); }
    let mut names: Vec<String> = l.into_keys().chain(more.into_iter().map(|x| x.0)).collect();
    if card.is_some() { names.push(CARD.into()); }
    names.sort();
    Ok((zip, names))
}

#[path = "bale_card.rs"]
mod embedded_card;
use embedded_card::{CARD, COUNT};
pub(crate) use embedded_card::{LIMIT, embedded};

pub fn source(libs: &mut Libs, src: String, what: &str, out: &mut Option<String>) -> Result<String, ApiError> {
    let file = Path::new(&src);
    if is(&src) {
        let (home, p) = open(file).map_err(|e| ApiError::new("pack", e))?;
        if what == "inspect" {
            out.get_or_insert_with(|| "inspect.png".into());
        }
        if let Some(d) = out {
            *d = std::path::absolute(&*d).map_or(d.clone(), |p| p.display().to_string());
        }
        let _ = p.parent().map(std::env::set_current_dir);
        libs.homes.push(home);
        libs.foreign = true;
        return Ok(p.display().to_string());
    }
    if crate::jslib::is(file) {
        return libs.admit(file).map(|p| p.display().to_string()).map_err(|e| ApiError::new("lock", e));
    }
    Ok(src)
}

pub fn open(file: &Path) -> Result<(PathBuf, PathBuf), String> {
    let b = std::fs::read(file).map_err(|e| format!("Cannot read {}: {e}", file.display()))?;
    let bad = || format!("{} was not made by livwerk pack, or is damaged", file.display());
    let u16_at = |i: usize| b.get(i..i + 2).map(|x| u16::from_le_bytes([x[0], x[1]]) as usize);
    let u32_at = |i: usize| b.get(i..i + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]) as usize);
    let end = (0..=b.len().saturating_sub(22)).rev().find(|i| b[*i..].starts_with(b"PK\x05\x06")).ok_or_else(bad)?;
    let (n, mut at) = (u16_at(end + 10).ok_or_else(bad)?, u32_at(end + 16).ok_or_else(bad)?);
    let home = crate::temp().join(format!("livwerk-pack-{:016x}", crate::fnv(&b)));
    let mut entry = None;
    for _ in 0..n {
        let (method, small, big, len, more, note, from) = (|| Some((u16_at(at + 10)?, u32_at(at + 20)?, u32_at(at + 24)?, u16_at(at + 28)?, u16_at(at + 30)?, u16_at(at + 32)?, u32_at(at + 42)?)))().ok_or_else(bad)?;
        let name = std::str::from_utf8(b.get(at + 46..at + 46 + len).ok_or_else(bad)?).map_err(|_| bad())?.to_string();
        at += 46 + len + more + note;
        let to = Path::new(&name);
        if !to.components().all(|c| matches!(c, Component::Normal(_))) || big > 1 << 30 {
            return Err(bad());
        }
        let data = from + 30 + u16_at(from + 26).ok_or_else(bad)? + u16_at(from + 28).ok_or_else(bad)?;
        let raw = b.get(data..data + small).ok_or_else(bad)?;
        let text = if method == 0 { raw.to_vec() } else { miniz_oxide::inflate::decompress_to_vec_with_limit(raw, big).map_err(|_| bad())? };
        let to = home.join(to);
        if name == "entry.txt" {
            entry = Some(home.join(String::from_utf8_lossy(&text).as_ref()));
        }
        std::fs::create_dir_all(to.parent().unwrap_or(&home)).and_then(|_| std::fs::write(&to, text)).map_err(|e| format!("Cannot unpack {name}: {e}"))?;
        if entry.is_none() && !name.contains('/') && crate::pkg::script_name(&name) && (crate::pkg::MAIN.contains(&name.as_str()) || name.split('.').next() == file.file_name().and_then(|f| f.to_str()).and_then(|f| f.split('.').next())) {
            entry = Some(to);
        }
    }
    entry.map(|e| (home, e)).ok_or_else(bad)
}
