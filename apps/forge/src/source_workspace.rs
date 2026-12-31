use super::*;

const PROJECT: &str = "package.json";
const RECORD: &str = "livwerk.source.json";

fn exists(path: &Path) -> Result<bool> {
    match path.symlink_metadata() {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(io(e)),
    }
}

fn read(path: &Path) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    open_limited(path, false, 1 << 20)?.read_to_end(&mut bytes).map_err(io)?;
    Ok(bytes)
}

fn project(previous: Option<&[u8]>) -> Result<Value> {
    let Some(bytes) = previous else { return Ok(json!({"private":true})) };
    let manifest: Value = serde_json::from_slice(bytes).map_err(|e| bad(format!("Invalid package.json: {e}")))?;
    if !manifest.is_object() || !unique(bytes, &manifest) { return Err(bad("Expected package.json without duplicate keys")); }
    Ok(manifest)
}

fn register(project: &mut Value, paths: &[String]) -> Result<()> {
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

#[derive(Default)]
struct Changes {
    dirs: Vec<PathBuf>,
    files: Vec<PathBuf>,
}

impl Changes {
    fn mkdir(&mut self, path: &Path) -> Result<()> {
        fs::create_dir(path).map_err(|e| bad(format!("Cannot create {}: {e}", path.display())))?;
        self.dirs.push(path.to_owned());
        Ok(())
    }

    fn create(&mut self, path: &Path, text: &str) -> Result<()> {
        let mut file = File::create_new(path).map_err(|e| bad(format!("Cannot create {}: {e}", path.display())))?;
        self.files.push(path.to_owned());
        file.write_all(text.as_bytes()).map_err(io)
    }

    fn apply(&mut self, plan: BTreeMap<String, BTreeMap<String, String>>, manifest: &Value, previous: Option<&[u8]>) -> Result<()> {
        let packages = Path::new("packages");
        if !exists(packages)? { self.mkdir(packages)?; }
        let _guard = directory("packages")?;
        for (dir, files) in plan {
            let root = Path::new(&dir);
            self.mkdir(root)?;
            for (file, text) in files {
                let mut at = root.to_owned();
                let mut parts = file.split('/').peekable();
                while let Some(part) = parts.next() {
                    at.push(part);
                    if parts.peek().is_some() && !self.dirs.contains(&at) { self.mkdir(&at)?; }
                }
                self.create(&at, &text)?;
            }
        }
        let path = Path::new(PROJECT);
        let Some(bytes) = previous else { return self.create(path, &pretty(manifest)); };
        if project(Some(bytes))? == *manifest { return Ok(()); }
        let tmp = PathBuf::from(format!(".livwerk-add-{}.tmp", crate::pid()));
        self.create(&tmp, &pretty(manifest))?;
        if read(path)? != bytes { return Err(bad("package.json changed during add; retry")); }
        fs::set_permissions(&tmp, path.metadata().map_err(io)?.permissions()).map_err(io)?;
        fs::rename(tmp, path).map_err(io)
    }

    fn rollback(self) {
        for path in self.files.iter().rev() { let _ = fs::remove_file(path); }
        for path in self.dirs.iter().rev() { let _ = fs::remove_dir(path); }
    }
}

pub(super) fn install(catalog: &Catalog, names: &BTreeSet<&str>, imports: &BTreeSet<String>, source: Option<&str>, dry: bool, json: bool) -> Result<String> {
    let packages = Path::new("packages");
    if exists(packages)? { directory("packages")?; }
    let path = Path::new(PROJECT);
    let old = exists(path)?.then(|| read(path)).transpose()?;
    let mut manifest = project(old.as_deref())?;
    let mut plan = BTreeMap::new();
    let mut dirs = Vec::new();
    let mut summary = Vec::new();
    let mut lines = Vec::new();
    for &name in names {
        let item = &catalog[name];
        let dir = format!("packages/{}", name.rsplit('/').next().unwrap());
        if dirs.contains(&dir) { return Err(bad(format!("Multiple packages target {dir}"))); }
        dirs.push(dir.clone());
        let root = Path::new(&dir);
        let conflict = || bad(format!("{name}: {dir} or package name already in use; no files overwritten"));
        if manifest["name"] == name || ["dependencies", "devDependencies", "optionalDependencies", "peerDependencies"].iter().any(|k| manifest[*k].get(name).is_some()) {
            return Err(conflict());
        }
        let present = exists(root)?;
        if present { directory(&dir)?; }
        if let Some(pkg) = crate::pkgs::package(name, Path::new(".")) && (!present || pkg.dir.canonicalize().map_err(io)? != root.canonicalize().map_err(io)?) {
            return Err(conflict());
        }
        let version = item.manifest["version"].as_str().unwrap();
        let info = json!({"name":name,"version":version,"sha256":item.hash,"registry":source.unwrap_or("builtin"),"external":source.is_some(),"requires":item.requires});
        let mut files = item.files.clone();
        files.insert(PROJECT.into(), pretty(&item.manifest));
        files.insert(RECORD.into(), pretty(&info));
        let status = if present {
            let record = read(&root.join(RECORD)).map_err(|_| conflict())?;
            if serde_json::from_slice::<Value>(&record).ok().as_ref() != Some(&info) { return Err(conflict()); }
            let pkg = read(&root.join(PROJECT)).map_err(|_| conflict())?;
            let local = project(Some(&pkg))?;
            if local["name"] != name || local["exports"] != item.manifest["exports"] || local["version"] != version { return Err(conflict()); }
            "kept"
        } else if dry { "planned" } else { "added" };
        let paths: Vec<_> = files.keys().collect();
        summary.push(json!({"directory":dir,"status":status,"source":info,"license":item.manifest["license"],"files":paths}));
        lines.push(format!("{status} {name}@{version} → {dir} ({})", item.manifest["license"].as_str().unwrap()));
        if !present { plan.insert(dir, files); }
    }
    register(&mut manifest, &dirs)?;
    if !dry {
        let mut changes = Changes::default();
        if let Err(e) = changes.apply(plan, &manifest, old.as_deref()) {
            changes.rollback();
            return Err(e);
        }
    }
    if json { return Ok(json!({"dryRun":dry,"packages":summary,"imports":imports,"external":source.is_some()}).to_string()); }
    if source.is_some() { lines.push("External source. Review all files before running. Node requires --trust.".into()); }
    for (i, spec) in imports.iter().enumerate() { lines.push(format!("import Part{} from {spec:?}", i + 1)); }
    Ok(lines.join("\n"))
}
