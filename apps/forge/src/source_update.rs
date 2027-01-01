use super::*;
use resolve::{Set, fits, newer};
use workspace::{Changes, Local, PROJECT, Plan, RECORD};

#[derive(Clone, Copy, PartialEq)]
enum Clash { Stop, Local, Upstream }

struct Edit {
    path: PathBuf,
    old: Option<Vec<u8>>,
    new: Option<String>,
}

#[derive(Default)]
struct Upgrade {
    edits: Vec<Edit>,
    told: Vec<(&'static str, String)>,
    clashes: Vec<String>,
    breaking: Vec<String>,
    diffs: String,
}

pub(super) fn run(args: &[&str], json: bool) -> Result<String> {
    let (mut dry, mut diff, mut breaking, mut clash, mut words) = (false, false, false, Clash::Stop, Vec::new());
    for &arg in args {
        match arg {
            "--dry-run" => dry = true,
            "--diff" => (dry, diff) = (true, true),
            "--breaking" => breaking = true,
            "--keep-local" if clash == Clash::Stop => clash = Clash::Local,
            "--overwrite" if clash == Clash::Stop => clash = Clash::Upstream,
            word if clean(word) && !word.starts_with('-') => words.push(word),
            _ => return Err(bad(USAGE)),
        }
    }
    let locals = workspace::locals();
    for word in &words {
        if !locals.iter().any(|l| matches(l, word)) { return Err(bad(format!("{word} was not added with livwerk add in this project"))); }
    }
    let mut store = Store::default();
    let (set, notes) = select(&mut store, &locals, &words)?;
    let (mut plan, mut upgrades, mut rows, mut lines) = (Plan::default(), Vec::new(), Vec::new(), Vec::new());
    for local in locals.iter().filter(|l| !set.picks.contains_key(&l.name)) {
        let Some(note) = notes.get(&local.name) else { continue };
        rows.push(json!({"name":local.name,"directory":local.dir,"status":"skipped","version":local.version(),"reason":note}));
        lines.push(format!("skipped {}@{}: {note}", local.name, local.version()));
    }
    let mut external = false;
    for (name, pick) in &set.picks {
        let version = pick.item.version();
        let Some(local) = locals.iter().find(|l| l.name == *name) else {
            let dir = plan.add(name, pick)?;
            external |= !pick.origin.official();
            rows.push(json!({"name":name,"directory":dir,"status":if dry { "planned" } else { "added" },"version":version}));
            lines.push(format!("{} {name}@{version} → {dir}", if dry { "planned" } else { "added" }));
            continue;
        };
        let asked = notes.get(name).is_none() && (words.is_empty() || words.iter().any(|w| matches(local, w)));
        let have = local.version();
        let same = local.record["sha256"] == pick.item.hash.as_str();
        if same || newer(have, version) || (!asked && fits(have, version)) {
            let note = notes.get(name).map(|n| format!(": {n}")).unwrap_or_default();
            rows.push(json!({"name":name,"directory":local.dir,"status":"current","version":have,"reason":notes.get(name)}));
            lines.push(format!("current {name}@{have}{note}"));
            continue;
        }
        let change = upgrade(&mut store, local, pick, clash)?;
        external |= !pick.origin.official();
        rows.push(json!({"name":name,"directory":local.dir,"status":if dry { "available" } else { "updated" },"from":have,"version":version,
            "files":change.told.iter().map(|(how, path)| json!({"path":path,"status":how})).collect::<Vec<_>>(),"conflicts":change.clashes,"breaking":change.breaking}));
        lines.push(format!("{} {name} {have} → {version} ({})", if dry { "available" } else { "updated" }, local.dir));
        lines.extend(change.told.iter().map(|(how, path)| format!("  {how} {path}")));
        lines.extend(change.breaking.iter().map(|text| format!("  breaking: {text}")));
        upgrades.push(change);
    }
    let broken: Vec<_> = upgrades.iter().flat_map(|u| u.breaking.iter().cloned()).collect();
    if !broken.is_empty() && !breaking && !dry {
        return Err(bad(format!("This update breaks models that use these parts; nothing was updated:\n  {}", broken.join("\n  "))).hint("Adjust the models afterwards and repeat with --breaking, or stay on this version. livwerk update --dry-run lists everything"));
    }
    let clashes: Vec<_> = upgrades.iter().flat_map(|u| u.clashes.iter().cloned()).collect();
    if !clashes.is_empty() && !dry {
        return Err(bad(format!("Your edits overlap upstream changes; nothing was updated: {}", clashes.join(", "))).hint("See both with livwerk update --diff. Keep your version with --keep-local or take upstream with --overwrite"));
    }
    plan.check()?;
    if !dry {
        Changes::run(|changes| {
            for Edit { path, old, new } in upgrades.iter().flat_map(|u| &u.edits) {
                match (old, new) {
                    (Some(old), Some(new)) => changes.replace(path, new, old)?,
                    (Some(old), None) => changes.remove(path, old)?,
                    (None, Some(new)) => changes.create(path, new)?,
                    (None, None) => {}
                }
            }
            plan.apply(changes)
        })?;
    }
    if json {
        let diffs: Option<String> = diff.then(|| upgrades.iter().map(|u| u.diffs.as_str()).collect());
        return Ok(json!({"dryRun":dry,"packages":rows,"external":external,"diff":diffs}).to_string());
    }
    if rows.is_empty() { return Ok("No parts added with livwerk add in this project.".into()); }
    if diff { lines.extend(upgrades.iter().filter(|u| !u.diffs.is_empty()).map(|u| u.diffs.trim_end().to_owned())); }
    if dry { lines.push("Nothing was written.".into()); }
    if external && !dry { lines.push("Community source changed. Review it before running.".into()); }
    Ok(lines.join("\n"))
}

fn matches(local: &Local, word: &str) -> bool { local.name == word || local.name.rsplit('/').next() == Some(word) }

fn select(store: &mut Store, locals: &[Local], words: &[&str]) -> Result<(Set, BTreeMap<String, String>)> {
    let needed = |l: &Local| locals.iter().any(|x| x.record["requires"].get(&l.name).is_some());
    let mut order: Vec<&Local> = locals.iter().filter(|l| words.is_empty() || words.iter().any(|w| matches(l, w))).collect();
    order.sort_by_key(|l| needed(l));
    let mut set = Set::default();
    let mut notes = BTreeMap::new();
    for local in order {
        let registry = local.record["registry"].as_str().unwrap();
        if registry == "builtin" {
            notes.insert(local.name.clone(), "this sample has no upstream".into());
            continue;
        }
        let from = local.record["from"].as_str().unwrap_or(registry);
        store.open(from)?;
        let mut next = Set { picks: set.picks.clone() };
        let result = resolve::lookup(store, &local.name, from).and_then(|(pick, _)| next.put(store, pick)).and_then(|()| {
            for l in locals.iter().filter(|l| !next.picks.contains_key(&l.name)) {
                for (dep, need) in l.record["requires"].as_object().into_iter().flatten() {
                    let Some(pick) = next.picks.get(dep) else { continue };
                    if !fits(pick.item.version(), need.as_str().unwrap_or_default()) {
                        return Err(bad(format!("{} still needs {dep}@{}", l.name, need.as_str().unwrap_or_default())));
                    }
                }
            }
            Ok(())
        });
        match result {
            Ok(()) => set = next,
            Err(e) if words.is_empty() => { notes.insert(local.name.clone(), e.msg); }
            Err(e) => return Err(e),
        }
    }
    Ok((set, notes))
}

fn original(store: &mut Store, local: &Local) -> Option<Rc<Item>> {
    let registry = match registry::origin(&local.record) {
        Some(origin) => store.pinned(&origin).ok()?,
        None => match store.open(local.record["registry"].as_str()?).ok()? { Source::Registry(r) => r, Source::Index(_) => return None },
    };
    registry.catalog.get(&local.name).filter(|i| local.record["sha256"] == i.hash.as_str()).cloned()
}

fn upgrade(store: &mut Store, local: &Local, pick: &Pick, clash: Clash) -> Result<Upgrade> {
    let root = Path::new(&local.dir);
    let base = original(store, local);
    let mut before: BTreeMap<String, String> = serde_json::from_value(local.record["files"].clone()).unwrap_or_default();
    if before.is_empty() && let Some(base) = &base {
        before = base.files.iter().map(|(path, text)| (path.clone(), workspace::digest(text))).collect();
    }
    let mut out = Upgrade { breaking: base.as_ref().map(|b| &b.cards).or(local.record["cards"].as_array()).map_or(Vec::new(), |old| check::breaking(old, &pick.item.cards)), ..Upgrade::default() };
    let paths: BTreeSet<&String> = before.keys().chain(pick.item.files.keys()).collect();
    for path in paths {
        if !registry::allowed(path) { return Err(bad(format!("Invalid file in {}/{RECORD}", local.dir))); }
        let at = root.join(path);
        let label = format!("{}/{path}", local.dir);
        let bytes = workspace::maybe(&at)?;
        let next = pick.item.files.get(path).map(|s| s.replace("\r\n", "\n"));
        let Some(bytes) = bytes else {
            let Some(next) = next else { continue };
            if before.get(path) == Some(&workspace::digest(&next)) { continue; }
            out.diffs += &merge::diff(&label, "", &next);
            out.told.push(("added", path.clone()));
            out.edits.push(Edit { path: at, old: None, new: Some(next) });
            continue;
        };
        let raw = String::from_utf8(bytes.clone()).map_err(|_| bad(format!("{label} is not text")))?;
        let crlf = raw.contains("\r\n");
        let mine = raw.replace("\r\n", "\n");
        let edited = before.get(path) != Some(&workspace::digest(&mine));
        let Some(next) = next else {
            if edited { out.told.push(("kept", path.clone())); continue; }
            out.diffs += &merge::diff(&label, &mine, "");
            out.told.push(("removed", path.clone()));
            out.edits.push(Edit { path: at, old: Some(bytes), new: None });
            continue;
        };
        if mine == next { continue; }
        let (how, text) = if !edited { ("updated", next) } else if before.get(path) == Some(&workspace::digest(&next)) { ("kept", mine.clone()) } else {
            let old = base.as_ref().and_then(|b| b.files.get(path)).map(|s| s.replace("\r\n", "\n"));
            match old.map_or(Err(1), |old| merge::merge(&old, &mine, &next)) {
                Ok(text) => ("merged", text),
                Err(_) if clash == Clash::Upstream => ("overwritten", next),
                Err(_) if clash == Clash::Local => ("kept", mine.clone()),
                Err(line) => {
                    out.clashes.push(format!("{label}:{line}"));
                    ("conflict", next)
                }
            }
        };
        out.diffs += &if text == mine { String::new() } else { merge::diff(&label, &mine, &text) };
        out.told.push((how, path.clone()));
        if text != mine { out.edits.push(Edit { path: at, old: Some(bytes), new: Some(if crlf { text.replace('\n', "\r\n") } else { text }) }); }
    }
    let path = root.join(PROJECT);
    let old = workspace::read(&path)?;
    let mut manifest = workspace::project(Some(&old))?;
    for key in ["version", "license", "exports"] { manifest[key] = pick.item.manifest[key].clone(); }
    out.edits.push(Edit { path, old: Some(old), new: Some(pretty(&manifest)) });
    let path = root.join(RECORD);
    out.edits.push(Edit { old: Some(workspace::read(&path)?), path, new: Some(pretty(&workspace::record(pick))) });
    Ok(out)
}
