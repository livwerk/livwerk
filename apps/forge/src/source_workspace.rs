use super::*;

pub(super) const PROJECT: &str = "package.json";
pub(super) const RECORD: &str = "livwerk.source.json";

fn exists(path: &Path) -> Result<bool> {
    match path.symlink_metadata() {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(io(e)),
    }
}

fn bytes(path: &Path, limit: u64) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    open_limited(path, false, limit)?.read_to_end(&mut bytes).map_err(io)?;
    Ok(bytes)
}

pub(super) fn read(path: &Path) -> Result<Vec<u8>> { bytes(path, 1 << 20) }

pub(super) fn maybe(path: &Path) -> Result<Option<Vec<u8>>> { maybe_large(path, 1 << 20) }

pub(super) fn maybe_large(path: &Path, limit: u64) -> Result<Option<Vec<u8>>> {
    exists(path)?.then(|| bytes(path, limit)).transpose()
}

pub(super) fn project(previous: Option<&[u8]>) -> Result<Value> {
    let Some(bytes) = previous else { return Ok(json!({"private":true})) };
    let manifest: Value = serde_json::from_slice(bytes).map_err(|e| bad(format!("Invalid package.json: {e}")))?;
    if !manifest.is_object() || !unique(bytes, &manifest) { return Err(bad("Expected package.json without duplicate keys")); }
    Ok(manifest)
}

fn register(project: &mut Value, paths: &[String]) -> Result<()> {
    if paths.is_empty() { return Ok(()); }
    if project.get("workspaces").is_none() { project["workspaces"] = json!([]); }
    let w = &mut project["workspaces"];
    let w = if w.is_object() { &mut w["packages"] } else { w };
    let list = w.as_array_mut().filter(|a| a.iter().all(Value::is_string)).ok_or_else(|| bad("Expected an array of workspace paths"))?;
    if list.is_empty() && !Path::new("packages").exists() { list.push(json!("packages/*")); }
    for path in paths {
        let covers = |v: &Value| {
            let s = v.as_str().unwrap().trim_start_matches("./").trim_end_matches('/');
            s == path || matches!(s, "packages/*" | "packages/**" | "**")
        };
        if !list.iter().any(covers) { list.push(json!(path)); }
    }
    Ok(())
}

pub(super) struct Local {
    pub name: String,
    pub dir: String,
    pub record: Value,
}

impl Local {
    fn at(dir: &Path) -> Option<Local> {
        let here = std::env::current_dir().ok()?.canonicalize().ok()?;
        let rel = dir.canonicalize().ok()?.strip_prefix(here).ok()?.iter().map(|x| x.to_str()).collect::<Option<Vec<_>>>()?.join("/");
        directory(&rel).ok()?;
        let root = Path::new(&rel);
        let record: Value = serde_json::from_slice(&read(&root.join(RECORD)).ok()?).ok()?;
        let name = project(Some(&read(&root.join(PROJECT)).ok()?)).ok()?["name"].as_str()?.to_owned();
        (record["name"] == *name && ["version", "sha256", "registry"].iter().all(|k| record[*k].is_string())).then_some(Local { name, dir: rel, record })
    }

    pub fn version(&self) -> &str { self.record["version"].as_str().unwrap() }
}

pub(super) fn locals() -> Vec<Local> {
    crate::pkgs::members(Path::new(".")).iter().filter_map(|p| Local::at(&p.dir)).collect()
}

pub(super) fn record(pick: &Pick) -> Value {
    let item = &pick.item;
    let files: BTreeMap<_, _> = item.files.iter().map(|(path, text)| (path, digest(text))).collect();
    let mut out = json!({"name":item.manifest["name"],"version":item.version(),"sha256":item.hash,"registry":pick.origin.registry,"digest":pick.origin.digest,
        "from":pick.from,"external":!pick.origin.official(),"requires":item.requires,"files":files});
    if remote::Address::parse(&pick.origin.registry).is_none_or(|a| !a.pinned()) { out["cards"] = json!(item.cards); }
    out
}

pub(super) fn digest(text: &str) -> String { crate::lock::hex(text.replace("\r\n", "\n").as_bytes()) }

#[derive(Default)]
pub(super) struct Changes {
    dirs: Vec<PathBuf>,
    files: Vec<PathBuf>,
    saved: Vec<(PathBuf, Vec<u8>)>,
}

impl Changes {
    fn mkdir(&mut self, path: &Path) -> Result<()> {
        fs::create_dir(path).map_err(|e| bad(format!("Cannot create {}: {e}", path.display())))?;
        self.dirs.push(path.to_owned());
        Ok(())
    }

    fn folders(&mut self, path: &Path) -> Result<()> {
        let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) else { return Ok(()) };
        if exists(dir)? { return directory(dir.to_str().unwrap_or_default()).map(|_| ()); }
        self.folders(dir)?;
        self.mkdir(dir)
    }

    pub fn create(&mut self, path: &Path, text: &str) -> Result<()> {
        self.folders(path)?;
        let mut file = File::create_new(path).map_err(|e| bad(format!("Cannot create {}: {e}", path.display())))?;
        self.files.push(path.to_owned());
        file.write_all(text.as_bytes()).map_err(io)
    }

    pub fn replace(&mut self, path: &Path, text: &str, previous: &[u8]) -> Result<()> {
        if text.as_bytes() == previous { return Ok(()); }
        let tmp = path.with_file_name(format!(".livwerk-{}-{}.tmp", crate::pid(), self.files.len()));
        self.create(&tmp, text)?;
        if read(path)? != previous { return Err(bad(format!("{} changed meanwhile; retry", path.display()))); }
        fs::set_permissions(&tmp, path.metadata().map_err(io)?.permissions()).map_err(io)?;
        fs::rename(tmp, path).map_err(io)?;
        self.saved.push((path.to_owned(), previous.to_vec()));
        Ok(())
    }

    pub fn remove(&mut self, path: &Path, previous: &[u8]) -> Result<()> {
        if read(path)? != previous { return Err(bad(format!("{} changed meanwhile; retry", path.display()))); }
        fs::remove_file(path).map_err(io)?;
        self.saved.push((path.to_owned(), previous.to_vec()));
        Ok(())
    }

    fn rollback(self) {
        for (path, bytes) in self.saved.iter().rev() { let _ = fs::write(path, bytes); }
        for path in self.files.iter().rev() { let _ = fs::remove_file(path); }
        for path in self.dirs.iter().rev() { let _ = fs::remove_dir(path); }
    }

    pub fn run(job: impl FnOnce(&mut Changes) -> Result<()>) -> Result<()> {
        let mut changes = Changes::default();
        let result = job(&mut changes);
        if result.is_err() { changes.rollback(); }
        result
    }
}

#[derive(Default)]
pub(super) struct Plan {
    dirs: Vec<String>,
    files: Vec<(PathBuf, String)>,
}

impl Plan {
    pub fn add(&mut self, name: &str, pick: &Pick) -> Result<String> {
        let root = project(maybe(Path::new(PROJECT))?.as_deref())?;
        let taken = root["name"] == name || ["dependencies", "devDependencies", "optionalDependencies", "peerDependencies"].iter().any(|k| root[*k].get(name).is_some());
        if taken || crate::pkgs::package(name, Path::new(".")).is_some() {
            return Err(bad(format!("{name} is already used in this project; nothing was overwritten")));
        }
        let (scope, leaf) = name.trim_start_matches('@').split_once('/').unwrap_or(("", name));
        let mut dir = None;
        for path in [format!("packages/{leaf}"), format!("packages/{scope}-{leaf}")] {
            if !self.dirs.contains(&path) && !exists(Path::new(&path))? { dir = Some(path); break; }
        }
        let dir = dir.ok_or_else(|| bad(format!("packages/{leaf} already exists; nothing was overwritten")))?;
        let at = Path::new(&dir);
        self.files.extend(pick.item.files.iter().map(|(file, text)| (at.join(file), text.clone())));
        self.files.push((at.join(PROJECT), pretty(&pick.item.manifest)));
        self.files.push((at.join(RECORD), pretty(&record(pick))));
        self.dirs.push(dir.clone());
        Ok(dir)
    }

    pub fn apply(&self, changes: &mut Changes) -> Result<()> {
        let path = Path::new(PROJECT);
        let old = maybe(path)?;
        let before = project(old.as_deref())?;
        let mut manifest = before.clone();
        register(&mut manifest, &self.dirs)?;
        for (file, text) in &self.files { changes.create(file, text)?; }
        match old {
            None => changes.create(path, &pretty(&manifest)),
            Some(_) if manifest == before => Ok(()),
            Some(bytes) => changes.replace(path, &pretty(&manifest), &bytes),
        }
    }

    pub fn check(&self) -> Result<()> {
        if exists(Path::new("packages"))? { directory("packages")?; }
        register(&mut project(maybe(Path::new(PROJECT))?.as_deref())?, &self.dirs)
    }
}

pub(super) fn install(picks: &Picks, imports: &BTreeSet<String>, dry: bool, json: bool) -> Result<String> {
    let locals = locals();
    let mut plan = Plan::default();
    let (mut summary, mut lines, mut external) = (Vec::new(), Vec::new(), false);
    for (name, pick) in picks {
        let item = &pick.item;
        let version = item.version();
        let (dir, status, have) = match locals.iter().find(|l| l.name == *name) {
            Some(local) => {
                let asked = imports.iter().any(|s| s == name || s.strip_prefix(name.as_str()).is_some_and(|r| r.starts_with('/')));
                if !asked && !resolve::fits(local.version(), version) {
                    return Err(bad(format!("{name}@{version} is required, but {} holds {}. Run livwerk update {name}", local.dir, local.version())));
                }
                (local.dir.clone(), "kept", local.version())
            }
            None => (plan.add(name, pick)?, if dry { "planned" } else { "added" }, version),
        };
        if status != "kept" { external |= !pick.origin.official(); }
        let files: Vec<_> = item.files.keys().collect();
        summary.push(json!({"directory":dir,"status":status,"version":have,"source":record(pick),"license":item.license(),"files":files}));
        let note = if have == version { String::new() } else { format!(". {version} is available: livwerk update {name}") };
        lines.push(format!("{status} {name}@{have} → {dir} ({}){note}", item.license()));
    }
    plan.check()?;
    if !dry && !plan.dirs.is_empty() { Changes::run(|changes| plan.apply(changes))?; }
    if json { return Ok(json!({"dryRun":dry,"packages":summary,"imports":imports,"external":external}).to_string()); }
    if external { lines.push("Community source. Review all files before running. Node requires --trust.".into()); }
    for (i, spec) in imports.iter().enumerate() { lines.push(format!("import Part{} from {spec:?}", i + 1)); }
    Ok(lines.join("\n"))
}
