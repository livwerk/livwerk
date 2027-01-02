use engine_api::{ApiError, Value, json};
use engine_jshost::tidy;
use std::path::{Path, PathBuf};

pub struct Pkg {
    pub dir: PathBuf,
    pub json: Value,
}

const OWN: [&str; 4] = ["entry", "out", "budget", "render"];

pub fn read(dir: &Path) -> Option<Pkg> {
    let json = serde_json::from_str(&std::fs::read_to_string(dir.join("package.json")).ok()?).ok()?;
    Some(Pkg { dir: dir.to_path_buf(), json })
}

fn full(p: &Path) -> PathBuf {
    tidy(&std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf()))
}

pub fn above(from: &Path) -> impl Iterator<Item = Pkg> {
    full(from).ancestors().map(Path::to_path_buf).collect::<Vec<_>>().into_iter().filter_map(|d| read(&d))
}

fn globbed(root: &Path, glob: &str, out: &mut Vec<PathBuf>) {
    let (head, rest) = glob.trim_start_matches("./").split_once('/').map_or((glob.trim_start_matches("./"), None), |(a, b)| (a, Some(b)));
    let next = |d: PathBuf, out: &mut Vec<PathBuf>| match rest {
        Some(r) => globbed(&d, r, out),
        None => out.push(d),
    };
    if !head.contains('*') {
        return next(root.join(head), out);
    }
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(root).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir() && p.file_name().and_then(|n| n.to_str()).is_some_and(|n| !n.starts_with('.') && n != "node_modules")).collect();
    dirs.sort();
    let (a, b) = head.split_once('*').unwrap_or((head, ""));
    for d in dirs {
        if head == "**" {
            next(d.clone(), out);
            globbed(&d, glob, out);
        } else if d.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.len() + 1 >= head.len() && n.starts_with(a) && n.ends_with(b)) {
            next(d, out);
        }
    }
}

impl Pkg {
    pub fn name(&self) -> &str {
        self.json["name"].as_str().unwrap_or_default()
    }

    pub fn model(&self) -> bool {
        fn named(v: &Value) -> bool {
            match v {
                Value::String(s) => crate::pkg::script_name(s),
                Value::Array(l) => l.iter().any(named),
                Value::Object(m) => m.values().any(named),
                _ => false,
            }
        }
        self.json["livwerk"].is_object() || self.json["forge"].is_object() || ["exports", "module", "main"].iter().any(|k| named(&self.json[*k]))
    }

    fn members(&self) -> Option<Vec<Pkg>> {
        let w = &self.json["workspaces"];
        let l = w.as_array().or_else(|| w["packages"].as_array())?;
        let mut dirs = Vec::new();
        l.iter().filter_map(Value::as_str).for_each(|g| globbed(&self.dir, g, &mut dirs));
        Some(dirs.iter().filter_map(|d| read(d)).collect())
    }

    fn pick(v: &Value, common: bool) -> Option<String> {
        match v {
            Value::String(s) => Some(s.clone()),
            Value::Array(l) => l.iter().find_map(|x| Pkg::pick(x, common)),
            Value::Object(m) => ["livwerk", "forge", if common { "require" } else { "import" }, "browser", "default", if common { "import" } else { "require" }].iter().find_map(|k| Pkg::pick(m.get(*k)?, common)),
            _ => None,
        }
    }

    pub fn look(table: &Value, key: &str, common: bool) -> Option<String> {
        if let Some(v) = table.get(key) {
            return Pkg::pick(v, common);
        }
        table.as_object()?.iter().filter_map(|(k, v)| {
            let (a, b) = k.split_once('*')?;
            let mid = key.strip_prefix(a)?.strip_suffix(b)?;
            Some((a.len(), Pkg::pick(v, common)?.replace('*', mid)))
        }).max_by_key(|x| x.0).map(|x| x.1)
    }

    pub fn export(&self, sub: &str, common: bool) -> Result<PathBuf, String> {
        let e = &self.json["exports"];
        let to = match e {
            Value::Null if sub == "." => (if common { ["main", "module"] } else { ["module", "main"] }).iter().find_map(|k| self.json[*k].as_str().map(String::from)).or_else(|| crate::jslib::is(&self.dir).then(|| "index.js".into())),
            Value::Null if crate::jslib::is(&self.dir) => Some(sub.to_string()),
            Value::Object(m) if m.keys().any(|k| k.starts_with('.')) => Pkg::look(e, sub, common),
            _ if sub == "." => Pkg::pick(e, common),
            _ => None,
        };
        let have = || e.as_object().map_or(".".to_string(), |m| m.keys().filter(|k| k.starts_with('.')).cloned().collect::<Vec<_>>().join(", "));
        let to = to.ok_or_else(|| format!("Package {} does not export {}. Available package.json exports: {}", self.name(), if sub == "." { "entry point".into() } else { sub.replacen('.', self.name(), 1) }, have()))?;
        Ok(tidy(&self.dir.join(to)))
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn external_source(file: &Path) -> Result<bool, String> {
    let Ok(full) = file.canonicalize() else { return Ok(false) };
    for dir in full.ancestors().skip(1) {
        let record = dir.join("livwerk.source.json");
        let meta = match record.symlink_metadata() {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(format!("Cannot check source record: {e}")),
            Ok(m) => m,
        };
        if !meta.is_file() || meta.len() > 65536 { return Ok(true); }
        let data = std::fs::read(record).map_err(|e| e.to_string())?;
        let Ok(info) = serde_json::from_slice::<Value>(&data) else { return Ok(true) };
        let official = info["registry"].as_str().is_some_and(|s| s == "builtin" || s.starts_with("github:livwerk/parts#"));
        if info["external"] != false || !official { return Ok(true); }
    }
    Ok(false)
}

pub fn members(from: &Path) -> Vec<Pkg> {
    above(from).find_map(|p| p.members()).unwrap_or_default()
}

pub fn cut(spec: &str) -> (&str, String) {
    let at = spec.match_indices('/').nth(spec.starts_with('@') as usize).map_or(spec.len(), |x| x.0);
    (&spec[..at], format!(".{}", &spec[at..]))
}

pub fn package(name: &str, from: &Path) -> Option<Pkg> {
    if let Some(p) = above(from).next().filter(|p| p.name() == name) {
        return Some(p);
    }
    members(from).into_iter().find(|p| p.name() == name).or_else(|| full(from).ancestors().find_map(|d| read(&d.join("node_modules").join(name))))
}

pub fn resolve(spec: &str, from: &Path) -> Result<PathBuf, String> {
    let home = from.parent().unwrap_or(Path::new(""));
    if spec.starts_with('#') {
        let p = above(home).next().ok_or_else(|| format!("{spec} is a package alias but no package.json was found above {}", from.display()))?;
        let to = Pkg::look(&p.json["imports"], spec, false).ok_or_else(|| format!("{} has no package.json imports entry for {spec}", p.dir.display()))?;
        if !to.starts_with('.') {
            return resolve(&to, &p.dir.join("package.json"));
        }
        let at = tidy(&p.dir.join(to));
        return if at.is_dir() { read(&at).ok_or_else(|| format!("{spec} points to directory {} without a package.json. Specify a file", at.display())).and_then(|p| p.export(".", false)) } else { Ok(at) };
    }
    let (name, sub) = cut(spec);
    match package(name, home) {
        Some(p) => p.export(&sub, false),
        None => {
            let have: Vec<String> = members(home).iter().map(|p| p.name().to_string()).filter(|n| !n.is_empty()).collect();
            let file = from.file_name().unwrap_or_default().to_string_lossy();
            Err(if have.is_empty() {
                format!("Cannot find package {name}, which {file} imports. If {file} was copied out of a larger folder, copy that whole folder (the one with package.json and its packages), or run livwerk pack {file} there and use the zip. A published package: npm install {name}")
            } else {
                format!("Cannot find package {name} in {file}. Packages in this folder: {}. A published package: npm install {name}", have.join(", "))
            })
        }
    }
}

#[derive(Default)]
pub struct Start {
    pub script: String,
    pub out: Option<String>,
    pub forge: Value,
}

fn section(p: &Pkg) -> Result<Value, ApiError> {
    let key = if p.json.get("livwerk").is_none() && p.json.get("forge").is_some() { "forge" } else { "livwerk" };
    let f = &p.json[key];
    if let Some(k) = f.as_object().and_then(|m| m.keys().find(|k| !OWN.contains(&k.as_str()))) {
        return Err(ApiError::bad_args(format!("{}: unknown {key} entry {k}. Options: {}", p.dir.join("package.json").display(), OWN.join(", "))));
    }
    Ok(f.clone())
}

fn begin(p: &Pkg) -> Result<Start, ApiError> {
    let f = section(p)?;
    let at = match f["entry"].as_str() {
        Some(e) => p.dir.join(e),
        None => crate::pkg::main_of(&p.dir).or_else(|_| p.export(".", false)).map_err(|_| {
            let l: Vec<String> = p.members().unwrap_or_default().iter().map(|p| p.name().to_string()).collect();
            ApiError::bad_args(format!("{} has no entry point", p.dir.join("package.json").display())).hint(if l.is_empty() { "Add \"livwerk\": { \"entry\": \"./main.livwerk.js\" }".to_string() } else { format!("Specify a package: livwerk run {}", l.join(", ")) })
        })?,
    };
    if !at.is_file() {
        return Err(ApiError::not_found(format!("{} specifies missing entry {}", p.dir.join("package.json").display(), at.display())));
    }
    Ok(Start { script: tidy(&at).display().to_string(), out: f["out"].as_str().map(|o| tidy(&p.dir.join(o)).display().to_string()), forge: f })
}

pub fn start(arg: Option<&str>) -> Result<Start, ApiError> {
    let here = std::env::current_dir().unwrap_or_default();
    let Some(a) = arg else {
        return above(&here).next().map_or_else(|| Err(ApiError::bad_args("Expected a script file or - for stdin").hint("livwerk help script")), |p| begin(&p));
    };
    let at = Path::new(a);
    if at.is_dir() {
        return read(at).map_or_else(|| Ok(Start { script: crate::pkg::main_of(at).unwrap_or_else(|_| at.join("main.livwerk.js")).display().to_string(), ..Default::default() }), |p| begin(&Pkg { dir: full(&p.dir), ..p }));
    }
    let plain = at.is_file() || a == "-" || a.contains(':') || a.contains('\\') || a.ends_with(".js") || a.ends_with(".ts") || a.ends_with(".json") || a.ends_with(".zip") || a.starts_with('.');
    if plain {
        let forge = above(at.parent().unwrap_or(Path::new(""))).next().filter(|_| at.is_file()).map_or(Ok(Value::Null), |p| section(&p))?;
        return Ok(Start { script: a.to_string(), out: None, forge });
    }
    let all = members(&here);
    let hit = package(a, &here).or_else(|| {
        let mut l: Vec<Pkg> = all.into_iter().filter(|p| p.name().rsplit('/').next() == Some(a)).collect();
        (l.len() == 1).then(|| l.remove(0))
    });
    match hit {
        Some(p) => begin(&p),
        None => {
            let l: Vec<String> = members(&here).iter().map(|p| p.name().to_string()).collect();
            Err(ApiError::not_found(format!("No file or package named {a}")).hint(if l.is_empty() { "Use livwerk run with a script file or workspace package name".to_string() } else { format!("workspace packages: {}", l.join(", ")) }))
        }
    }
}

pub fn told(v: &Value) -> Value {
    json!({"budget": v["budget"], "render": v["render"]})
}
