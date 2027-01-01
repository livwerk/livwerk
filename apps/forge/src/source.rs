use super::{ApiError, Value, json, clean, detail, directory, leaf, open_limited, unique, valid, SIZE};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

#[path = "source_registry.rs"] mod registry;
#[path = "source_workspace.rs"] mod workspace;

type Result<T> = std::result::Result<T, ApiError>;
type Catalog = BTreeMap<String, Item>;
const FORMAT: &str = "livwerk.source/1";
const USAGE: &str = "livwerk search [words] [--provide interface] [--match key=value] [--registry file-or-https-url] [--json]
livwerk add <name-or-import>... [--registry file-or-https-url] [--dry-run] [--json]
livwerk registry <card.livwerk.json>... --out registry.json
Run add at the project root. Review copied code before use. Existing files are never replaced.";

struct Item {
    manifest: Value,
    files: BTreeMap<String, String>,
    cards: Vec<Value>,
    requires: BTreeMap<String, String>,
    hash: String,
}

fn bad(msg: impl Into<String>) -> ApiError { ApiError::bad_args(msg.into()) }
fn io(e: std::io::Error) -> ApiError { ApiError::new("io", e.to_string()) }
fn pretty(v: &Value) -> String { serde_json::to_string_pretty(v).expect("JSON value") + "\n" }

pub(super) fn early(argv: &[String]) -> Option<Result<String>> {
    let args: Vec<_> = argv.iter().map(String::as_str).filter(|a| !matches!(*a, "--json" | "--quiet")).collect();
    let json = argv.iter().any(|x| x == "--json");
    match args.as_slice() {
        ["help", "add" | "search" | "registry"] | ["add" | "search" | "registry", "--help" | "-h"] => Some(Ok(USAGE.into())),
        ["registry", cards @ .., "--out", out] if !cards.is_empty() => Some(registry::build(cards, out)),
        ["registry", ..] => Some(Err(bad(USAGE))),
        [cmd @ ("add" | "search"), rest @ ..] => Some(run(cmd, rest, json)),
        _ => None,
    }
}

fn run(cmd: &str, args: &[&str], json: bool) -> Result<String> {
    let mut args = args.iter().copied();
    let (mut source, mut provide, mut dry) = (None, None, false);
    let mut required = super::Requirements::new();
    let mut words = Vec::new();
    while let Some(arg) = args.next() {
        match arg {
            "--registry" if source.is_none() => source = Some(args.next().filter(|x| clean(x)).ok_or_else(|| bad(USAGE))?),
            "--dry-run" if cmd == "add" => dry = true,
            "--provide" if cmd == "search" && provide.is_none() => provide = Some(args.next().filter(|x| super::interface(x)).ok_or_else(|| bad(USAGE))?),
            "--match" if cmd == "search" && required.len() < 16 => {
                let (key, number) = args.next().and_then(|s| s.split_once('=')).ok_or_else(|| bad(USAGE))?;
                let value = number.parse::<f64>().ok().filter(|v| v.is_finite()).ok_or_else(|| bad(USAGE))?;
                if !super::parameter(key) || required.insert(key, value).is_some() { return Err(bad(USAGE)); }
            }
            word if clean(word) && !word.starts_with('-') => words.push(word),
            _ => return Err(bad(USAGE)),
        }
    }
    if cmd == "add" && words.is_empty() { return Err(bad(USAGE)); }
    let catalog = registry::load(source)?;
    if cmd == "search" {
        let query = words.join(" ").to_lowercase();
        let mut hits = Vec::new();
        let mut lines = Vec::new();
        for item in catalog.values() {
            for card in &item.cards {
                let spec = card["package"]["import"].as_str().unwrap();
                let title = card["title"].as_str().unwrap_or(spec);
                let kind = card["provide"].as_str().unwrap_or("");
                let text = format!("{spec} {title} {kind} {} {}", card["params"], card["slots"]).to_lowercase();
                if provide.is_some_and(|p| p != kind) || !query.split_whitespace().all(|w| text.contains(w)) { continue; }
                if required.iter().any(|(k, v)| super::fits(card, k, *v).0 != "compatible") { continue; }
                lines.push(format!("{spec}  {title}  {kind}  {}", item.manifest["version"].as_str().unwrap()));
                hits.push(card);
            }
        }
        if json { return Ok(json!({"cards": hits}).to_string()); }
        if lines.is_empty() { return Ok("No matching parts.".into()); }
        return Ok(lines.join("\n"));
    }
    let mut imports = BTreeSet::new();
    let mut names = BTreeSet::new();
    for word in words {
        let mut found = catalog.iter().filter(|(name, item)| {
            name.as_str() == word || name.rsplit('/').next() == Some(word) || item.cards.iter().any(|c| c["package"]["import"] == word)
        });
        let (name, item) = found.next().ok_or_else(|| bad(format!("Unknown part {word}. Try livwerk search")))?;
        if found.next().is_some() { return Err(bad(format!("Ambiguous name {word}. Use the full package name"))); }
        let spec = if word.contains('/') { word } else { name };
        if !item.cards.iter().any(|c| c["package"]["import"] == spec) { return Err(bad(format!("No default export in {name}"))); }
        imports.insert(spec.to_string());
        include(&catalog, name, &mut names);
    }
    workspace::install(&catalog, &names, &imports, source, dry, json)
}

fn include<'a>(catalog: &'a Catalog, name: &'a str, names: &mut BTreeSet<&'a str>) {
    if names.insert(name) {
        for dep in catalog[name].requires.keys() { include(catalog, dep, names); }
    }
}
