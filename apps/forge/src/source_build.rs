use super::*;
use crate::pkgs::Pkg;
use registry::{FILE_LIMIT, LIMIT, allowed};

pub(crate) fn publish(argv: &[String], extra: &[&dyn engine_api::Plugin]) -> Option<Result<String>> {
    let args: Vec<_> = argv.iter().map(String::as_str).filter(|a| !matches!(*a, "--json" | "--quiet")).collect();
    let ["registry", rest @ ..] = args.as_slice() else { return None };
    Some(run(rest, extra))
}

fn run(args: &[&str], extra: &[&dyn engine_api::Plugin]) -> Result<String> {
    let mut args = args.iter().copied();
    let (mut out, mut against, mut paths) = (None, None, Vec::new());
    while let Some(arg) = args.next() {
        match arg {
            "--out" if out.is_none() => out = Some(value(&mut args)?),
            "--against" if against.is_none() => against = Some(value(&mut args)?),
            path if clean(path) && !path.starts_with('-') => paths.push(path),
            _ => return Err(bad(USAGE)),
        }
    }
    if paths.is_empty() { paths.push("."); }
    let mut groups = BTreeMap::<PathBuf, Vec<Value>>::new();
    for path in paths {
        let at = Path::new(path);
        if super::super::card_name(path) {
            let dir = at.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
            groups.entry(dir.to_owned()).or_default().push(detail::load(path)?);
            continue;
        }
        for pkg in packages(at)? {
            let cards = describe(&pkg, extra)?;
            groups.insert(pkg.dir, cards);
        }
    }
    write(groups, out.unwrap_or("registry.json"), against)
}

fn packages(dir: &Path) -> Result<Vec<Pkg>> {
    let root = crate::pkgs::read(dir).ok_or_else(|| bad(format!("No package.json in {}", dir.display())))?;
    let home = engine_jshost::tidy(&std::path::absolute(dir).map_err(io)?);
    let mut list: Vec<Pkg> = crate::pkgs::members(&home).into_iter().filter(|p| p.dir.starts_with(&home) && p.dir != home).collect();
    list.push(Pkg { dir: home, ..root });
    list.retain(|p| p.model() && p.json["private"] != true && !p.dir.join(workspace::RECORD).exists() && !p.json["exports"].is_null());
    if list.is_empty() {
        return Err(bad(format!("No publishable part in {}", dir.display())).hint("A part package needs package.json with name, version, license and exports that point to .livwerk.js files, without \"private\": true"));
    }
    Ok(list)
}

fn describe(pkg: &Pkg, extra: &[&dyn engine_api::Plugin]) -> Result<Vec<Value>> {
    let sheet = pkg.dir.join(workspace::PROJECT);
    let exports = &pkg.json["exports"];
    let targets: Vec<&str> = match exports {
        Value::String(s) => vec![s],
        Value::Object(m) => m.values().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    };
    if targets.is_empty() || exports.as_object().is_some_and(|m| m.len() != targets.len()) {
        return Err(bad(format!("{}: exports must map names to .livwerk.js files", sheet.display())));
    }
    targets.into_iter().map(|target| {
        let file = engine_jshost::tidy(&std::path::absolute(pkg.dir.join(target)).map_err(io)?);
        let (reg, ctx) = crate::boot_with(extra);
        let core = crate::script::Core::new(reg, ctx);
        let text = crate::describe::read(core, &[file.display().to_string(), "--describe".into(), "--contract".into()])?;
        let card = super::super::describe_card(&file, &text)?;
        match ["name", "version", "import", "declaredLicense"].iter().find(|&&k| !card["package"][k].is_string()) {
            Some(&"declaredLicense") => Err(bad(format!("{} needs a license with an SPDX identifier such as MIT", sheet.display()))),
            Some(&"import") => Err(bad(format!("{}: use a lowercase name such as @owner/lamp and one export per file", sheet.display()))),
            Some(key) => Err(bad(format!("{} needs a valid {key}", sheet.display()))),
            None => Ok(card),
        }
    }).collect()
}

fn text(root: &Path, file: &str) -> Result<String> {
    let mut text = String::new();
    let mut path = root.to_owned();
    for part in file.split('/') {
        path.push(part);
        if path != root.join(file) && !path.symlink_metadata().map_err(io)?.is_dir() { return Err(bad("Expected plain directories")); }
    }
    open_limited(&path, false, FILE_LIMIT)?.take(FILE_LIMIT + 1).read_to_string(&mut text).map_err(io)?;
    Ok(text.replace("\r\n", "\n"))
}

fn origins(dir: &Path, name: &str, requires: &BTreeMap<String, String>, own: &BTreeSet<String>) -> Result<BTreeMap<String, Value>> {
    let mut links = BTreeMap::new();
    for (dep, version) in requires.iter().filter(|(dep, _)| !own.contains(*dep)) {
        let wrong = |why: &str| bad(format!("{name} requires {dep}@{version}, but {why}"));
        let pkg = crate::pkgs::package(dep, dir).ok_or_else(|| wrong("it is not in this project. Run livwerk add first"))?;
        let record = fs::read(pkg.dir.join(workspace::RECORD)).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).ok_or_else(|| wrong("it was not added with livwerk add"))?;
        let link = registry::origin(&record).ok_or_else(|| wrong("its source is not a GitHub repository"))?;
        let files: BTreeMap<String, String> = serde_json::from_value(record["files"].clone()).unwrap_or_default();
        if let Some(file) = files.iter().find(|(f, sum)| !fs::read_to_string(pkg.dir.join(f)).is_ok_and(|s| workspace::digest(&s) == **sum)).map(|x| x.0) {
            return Err(wrong(&format!("you edited {file}. Publish that copy under your own name")));
        }
        if !resolve::fits(record["version"].as_str().unwrap_or_default(), version) { return Err(wrong("another version is installed")); }
        links.insert(dep.clone(), json!({"registry":link.registry,"digest":link.digest}));
    }
    Ok(links)
}

fn versions(pkg: &Value, name: &str) -> Result<BTreeMap<String, String>> {
    let Some(map) = pkg["dependencies"].as_object() else { return Ok(BTreeMap::new()) };
    map.iter().filter(|(dep, _)| !matches!(dep.as_str(), "livwerk" | "forge")).map(|(dep, v)| {
        let v = v.as_str().unwrap_or_default().trim_start_matches("workspace:").trim_start_matches(['^', '~']);
        if !resolve::fits(v, v) || v.split('.').count() < 3 { return Err(bad(format!("{name}: depend on a version such as {dep}@^1.0.0"))); }
        Ok((dep.clone(), v.to_owned()))
    }).collect()
}

fn published(against: Option<&str>, file: &Path) -> Result<Option<Catalog>> {
    match against {
        Some("none") => Ok(None),
        Some(source) => match Store::default().open(source)? {
            Source::Registry(r) => Ok(Some(r.catalog.clone())),
            Source::Index(_) => Err(bad("--against expects a registry file, an owner/repository or none")),
        },
        None => Ok(workspace::maybe_large(file, LIMIT)?.and_then(|old| registry::parse(&old).ok())),
    }
}

fn write(groups: BTreeMap<PathBuf, Vec<Value>>, out: &str, against: Option<&str>) -> Result<String> {
    let own: BTreeSet<String> = groups.values().flatten().filter_map(|c| c["package"]["name"].as_str().map(Into::into)).collect();
    let mut packages = Vec::new();
    let mut total = 0;
    for (dir, cards) in groups {
        let (root, _held) = directory(dir.to_str().ok_or_else(|| bad("Expected a UTF-8 folder name"))?)?;
        let pkg: Value = serde_json::from_str(&text(&root, workspace::PROJECT)?).map_err(|e| bad(e.to_string()))?;
        let mut paths = BTreeSet::new();
        for card in &cards {
            if pkg["name"] != card["package"]["name"] || pkg["version"] != card["package"]["version"] || pkg["license"] != card["package"]["declaredLicense"] {
                return Err(bad("Card metadata differs from package.json. Regenerate it with inspect --describe --card"));
            }
            paths.insert(card["entry"].as_str().unwrap().to_owned());
        }
        let name = pkg["name"].as_str().unwrap_or_default();
        for file in pkg["files"].as_array().into_iter().flatten() {
            let path = file.as_str().ok_or_else(|| bad("Expected file names in package.json files"))?;
            let Some(tail) = path.strip_prefix('*') else { paths.insert(path.trim_start_matches("./").to_owned()); continue };
            for found in fs::read_dir(&root).map_err(io)? {
                let found = found.map_err(io)?.file_name();
                if let Some(s) = found.to_str().filter(|s| s.ends_with(tail) && allowed(s)) { paths.insert(s.to_owned()); }
            }
        }
        for paper in ["LICENSE", "NOTICE", "COPYING"] {
            if root.join(paper).try_exists().map_err(io)? { paths.insert(paper.into()); }
        }
        let mut files = BTreeMap::new();
        for path in paths {
            if !allowed(&path) { return Err(bad(format!("{name}: cannot include {path}. Only .js, .mjs, .json, .md and .txt source files can be shared"))); }
            let data = text(&root, &path)?;
            total += data.len() as u64;
            if total > LIMIT { return Err(bad("Registry exceeds 8 MiB")); }
            files.insert(path, data);
        }
        let requires = versions(&pkg, name)?;
        for near in crate::pkgs::members(&dir).iter().map(Pkg::name).filter(|n| !n.is_empty() && *n != name && !requires.contains_key(*n)) {
            let quotes = [format!("\"{near}\""), format!("'{near}'"), format!("\"{near}/"), format!("'{near}/")];
            if let Some(file) = files.iter().find(|(f, s)| f.ends_with("js") && quotes.iter().any(|q| s.contains(q))) {
                return Err(bad(format!("{name}: {} imports {near}. List it in package.json dependencies", file.0)));
            }
        }
        let links = origins(&dir, name, &requires, &own)?;
        let mut item = json!({"cards":cards,"files":files,"requires":requires});
        if !links.is_empty() { item["origins"] = json!(links); }
        packages.push(item);
    }
    let body = pretty(&json!({"format":FORMAT,"packages":packages}));
    let now = registry::parse(body.as_bytes())?;
    let path = Path::new(out);
    let changes = match published(against, path)? { Some(before) => check::release(&before, &now)?, None => Vec::new() };
    match workspace::maybe_large(path, LIMIT)? {
        None => File::create_new(path).map_err(io)?.write_all(body.as_bytes()).map_err(io)?,
        Some(old) if serde_json::from_slice::<Value>(&old).is_ok_and(|v| v["format"] == FORMAT) => fs::write(path, body).map_err(io)?,
        Some(_) => return Err(bad(format!("{out} exists and is not a Livwerk registry"))),
    }
    Ok(json!({"registry":out,"packages":own.len(),"names":own,"changes":changes}).to_string())
}
