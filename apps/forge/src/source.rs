use super::{ApiError, Value, json, clean, contract, detail, directory, leaf, open_limited, unique, valid, SIZE};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;

#[path = "source_build.rs"] mod build;
#[path = "source_check.rs"] mod check;
#[path = "source_merge.rs"] mod merge;
#[path = "source_registry.rs"] mod registry;
#[path = "source_remote.rs"] mod remote;
#[path = "source_resolve.rs"] mod resolve;
#[path = "source_update.rs"] mod update;
#[path = "source_workspace.rs"] mod workspace;
pub(crate) use build::publish;
use remote::{DIRECTORY, Source, Store};

type Result<T> = std::result::Result<T, ApiError>;
type Catalog = BTreeMap<String, Rc<Item>>;
type Picks = BTreeMap<String, Pick>;
const FORMAT: &str = "livwerk.source/1";
const INDEX: &str = "livwerk.index/1";
const OFFICIAL: &str = "livwerk/parts";
const USAGE: &str = "livwerk search [words] [--provide interface] [--match key=value] [--registry source] [--json]
livwerk add <part>... [--registry source] [--dry-run] [--json]
  @ada/lamp               a part listed at livwerk.org/parts
  ada/my-parts/lamp       a part in any public GitHub repository; append #tag or #commit to choose a version
livwerk update [part]... [--dry-run] [--diff] [--keep-local | --overwrite] [--breaking] [--json]
  Merges upstream changes into copied parts. Your edits stay; overlapping edits stop the update.
  A new version that removes parameters, slots, sockets, joints, goals or pieces needs --breaking.
livwerk registry [package folder | card.livwerk.json]... [--out registry.json] [--against source | none]
  Writes the file that makes a GitHub repository installable. Commit it at the repository root.
  Compares every part with the last registry and refuses a breaking change without a new major version.
source: a GitHub owner/repository, an HTTPS URL or a local JSON file.
Run add and update at the project root. Review copied code before use.";

#[derive(Clone, PartialEq)]
struct Origin {
    registry: String,
    digest: String,
}

impl Origin {
    fn official(&self) -> bool {
        remote::Address::parse(&self.registry).is_some_and(|a| a.repo == OFFICIAL && a.pinned())
    }
}

struct Item {
    manifest: Value,
    files: BTreeMap<String, String>,
    cards: Vec<Value>,
    requires: BTreeMap<String, String>,
    origins: BTreeMap<String, Origin>,
    hash: String,
}

impl Item {
    fn version(&self) -> &str { self.manifest["version"].as_str().unwrap() }
    fn license(&self) -> &str { self.manifest["license"].as_str().unwrap() }
}

#[derive(Clone)]
struct Pick {
    item: Rc<Item>,
    origin: Origin,
    from: String,
}

fn bad(msg: impl Into<String>) -> ApiError { ApiError::bad_args(msg.into()) }
fn io(e: std::io::Error) -> ApiError { ApiError::new("io", e.to_string()) }
fn pretty(v: &Value) -> String { serde_json::to_string_pretty(v).expect("JSON value") + "\n" }

pub(super) fn early(argv: &[String]) -> Option<Result<String>> {
    let args: Vec<_> = argv.iter().map(String::as_str).filter(|a| !matches!(*a, "--json" | "--quiet")).collect();
    let json = argv.iter().any(|x| x == "--json");
    match args.as_slice() {
        ["help", "add" | "search" | "registry" | "update"] | ["add" | "search" | "registry" | "update", "--help" | "-h"] => Some(Ok(USAGE.into())),
        ["search", rest @ ..] => Some(search(rest, json)),
        ["add", rest @ ..] => Some(add(rest, json)),
        ["update", rest @ ..] => Some(update::run(rest, json)),
        _ => None,
    }
}

fn value<'a>(args: &mut impl Iterator<Item = &'a str>) -> Result<&'a str> {
    args.next().filter(|x| clean(x)).ok_or_else(|| bad(USAGE))
}

fn add(args: &[&str], json: bool) -> Result<String> {
    let mut args = args.iter().copied();
    let (mut source, mut dry, mut words) = (None, false, Vec::new());
    while let Some(arg) = args.next() {
        match arg {
            "--registry" if source.is_none() => source = Some(value(&mut args)?),
            "--dry-run" => dry = true,
            word if clean(word) && !word.starts_with('-') => words.push(word),
            _ => return Err(bad(USAGE)),
        }
    }
    if words.is_empty() { return Err(bad(USAGE)); }
    let mut store = Store::default();
    let mut imports = BTreeSet::new();
    let mut set = resolve::Set::default();
    for word in words {
        let (pick, spec) = resolve::target(&mut store, word, source)?;
        imports.insert(spec);
        set.put(&mut store, pick)?;
    }
    workspace::install(&set.picks, &imports, dry, json)
}

struct Row<'a> {
    cards: &'a [Value],
    origin: &'a Origin,
}

fn search(args: &[&str], json: bool) -> Result<String> {
    let mut args = args.iter().copied();
    let (mut source, mut provide, mut words) = (None, None, Vec::new());
    let mut required = super::Requirements::new();
    while let Some(arg) = args.next() {
        match arg {
            "--registry" if source.is_none() => source = Some(value(&mut args)?),
            "--provide" if provide.is_none() => provide = Some(args.next().filter(|x| super::interface(x)).ok_or_else(|| bad(USAGE))?),
            "--match" if required.len() < 16 => {
                let (key, number) = args.next().and_then(|s| s.split_once('=')).ok_or_else(|| bad(USAGE))?;
                let value = number.parse::<f64>().ok().filter(|v| v.is_finite()).ok_or_else(|| bad(USAGE))?;
                if !super::parameter(key) || required.insert(key, value).is_some() { return Err(bad(USAGE)); }
            }
            word if clean(word) && !word.starts_with('-') => words.push(word),
            _ => return Err(bad(USAGE)),
        }
    }
    let source = Store::default().open(source.unwrap_or(DIRECTORY))?;
    let rows: Vec<Row> = match &source {
        Source::Registry(r) => r.catalog.values().map(|i| Row { cards: &i.cards, origin: &r.origin }).collect(),
        Source::Index(list) => list.iter().map(|e| Row { cards: &e.cards, origin: &e.origin }).collect(),
    };
    let query = words.join(" ").to_lowercase();
    let (mut hits, mut lines, mut sources) = (Vec::new(), Vec::new(), json!({}));
    for row in rows {
        for card in row.cards {
            let spec = card["package"]["import"].as_str().unwrap();
            let title = card["title"].as_str().unwrap_or(spec);
            let kind = card["provide"].as_str().unwrap_or("");
            let text = format!("{spec} {title} {kind} {} {}", card["params"], card["slots"]).to_lowercase();
            if provide.is_some_and(|p| p != kind) || !query.split_whitespace().all(|w| text.contains(w)) { continue; }
            if required.iter().any(|(k, v)| super::fits(card, k, *v).0 != "compatible") { continue; }
            let place = match remote::Address::parse(&row.origin.registry) {
                _ if row.origin.official() => "official".into(),
                Some(a) => format!("github.com/{}", a.repo),
                None => row.origin.registry.clone(),
            };
            let kind = if kind.is_empty() { String::new() } else { format!("  {kind}") };
            lines.push(format!("{spec}  {title}{kind}  {}  {place}", card["package"]["version"].as_str().unwrap()));
            sources[card["package"]["name"].as_str().unwrap()] = json!({"registry":row.origin.registry,"digest":row.origin.digest,"official":row.origin.official()});
            hits.push(card);
        }
    }
    if json { return Ok(json!({"cards": hits, "sources": sources}).to_string()); }
    if lines.is_empty() { return Ok("No matching parts.".into()); }
    Ok(lines.join("\n"))
}
