use crate::pkgs::Pkg;
use crate::sha256::sha256;
use engine_api::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub const FILE: &str = "livwerk.lock";
pub const LIST: &str = "livwerk.files";

#[derive(Debug)]
pub struct Kept {
    pub name: String,
    pub version: String,
    pub license: String,
    pub dir: PathBuf,
    pub list: String,
    pub sha: String,
    pub papers: Vec<String>,
}

impl Kept {
    fn key(&self) -> String {
        format!("{}@{}", self.name, self.version)
    }

    pub fn told(&self) -> String {
        format!("{} {}", self.name, self.version)
    }

    pub fn has(&self, rel: &str) -> bool {
        self.list.lines().any(|l| l.split_once("  ").is_some_and(|x| x.1 == rel))
    }
}

pub type Set = Arc<Vec<Arc<Kept>>>;

pub(crate) fn hex(b: &[u8]) -> String {
    sha256(b).iter().map(|x| format!("{x:02x}")).collect()
}

static SEEN: Mutex<BTreeMap<PathBuf, (u64, Arc<Kept>)>> = Mutex::new(BTreeMap::new());

pub fn real(p: &Path) -> PathBuf {
    let Ok(r) = std::fs::canonicalize(p) else { return p.to_path_buf() };
    let s = r.to_string_lossy();
    let r = s.strip_prefix(r"\\?\").filter(|x| !x.starts_with("UNC")).map(PathBuf::from).unwrap_or(r.clone());
    if crate::jslib::is(&r) { r } else { p.to_path_buf() }
}

fn walk(dir: &Path, rel: &str, out: &mut Vec<(String, PathBuf, u64)>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let Ok(t) = e.file_type() else { continue };
        if t.is_symlink() || name == "node_modules" || name == ".DS_Store" || name == "Thumbs.db" || name.starts_with(".bun") {
            continue;
        }
        let at = if rel.is_empty() { name } else { format!("{rel}/{name}") };
        if t.is_dir() {
            walk(&e.path(), &at, out);
        } else {
            let m = e.metadata().ok();
            let when = m.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos() as u64);
            out.push((at, e.path(), when ^ m.map_or(0, |m| m.len()).rotate_left(40)));
        }
    }
}

fn paper(rel: &str) -> bool {
    let n = rel.to_ascii_lowercase();
    !rel.contains('/') && ["license", "licence", "copying", "notice", "unlicense"].iter().any(|w| n.starts_with(w))
}

fn weigh(p: &Pkg, dir: &Path) -> Result<Arc<Kept>, String> {
    let mut files = Vec::new();
    walk(dir, "", &mut files);
    files.sort();
    let mark = crate::fnv(files.iter().map(|f| format!("{}:{:x};", f.0, f.2)).collect::<String>().as_bytes());
    if let Some((_, k)) = SEEN.lock().unwrap_or_else(|e| e.into_inner()).get(dir).filter(|x| x.0 == mark) {
        return Ok(k.clone());
    }
    let manifest = if !dir.join(LIST).exists() && dir.join("forge.files").is_file() { "forge.files" } else { LIST };
    let given = std::fs::read_to_string(dir.join(manifest)).ok();
    files.retain(|f| f.0 != manifest);
    let lines = crate::par::rows(files.len() as u32, &|i| {
        let (rel, at, _) = &files[i as usize];
        std::fs::read(at).map(|b| format!("{}  {rel}\n", hex(&b))).map_err(|e| format!("Cannot read {}: {e}", at.display()))
    }).into_iter().collect::<Result<Vec<_>, String>>()?;
    let list = match given {
        Some(l) => {
            let known: BTreeSet<&str> = l.lines().collect();
            if let Some(x) = lines.iter().find(|x| !known.contains(x.trim_end())) {
                return Err(format!("In package {}, file {} has changed since bundling.", p.name(), x.trim_end().split_once("  ").map_or("", |x| x.1)));
            }
            l
        }
        None => lines.concat(),
    };
    let text = |k: &str| p.json[k].as_str().unwrap_or_default().to_string();
    let k = Arc::new(Kept { name: p.name().to_string(), version: text("version"), license: text("license"), dir: dir.to_path_buf(), sha: hex(list.as_bytes()), papers: files.iter().map(|f| f.0.clone()).filter(|f| paper(f)).collect(), list });
    SEEN.lock().unwrap_or_else(|e| e.into_inner()).insert(dir.to_path_buf(), (mark, k.clone()));
    Ok(k)
}

pub fn needs(p: &Pkg, dir: &Path) -> Vec<(String, PathBuf)> {
    let l = ["dependencies", "optionalDependencies", "peerDependencies"].iter().flat_map(|k| p.json[*k].as_object().into_iter().flatten());
    l.filter_map(|(n, _)| Some((n.clone(), real(&crate::jslib::near(n, dir)?.dir)))).collect()
}

pub fn set(top: &Path) -> Result<Set, String> {
    let (mut out, mut seen, mut next): (Vec<Arc<Kept>>, BTreeSet<PathBuf>, Vec<PathBuf>) = (Vec::new(), BTreeSet::new(), vec![real(top)]);
    while let Some(dir) = next.pop() {
        if !seen.insert(dir.clone()) {
            continue;
        }
        let p = crate::pkgs::read(&dir).ok_or_else(|| format!("Missing package.json in {}", dir.display()))?;
        out.push(weigh(&p, &dir)?);
        next.extend(needs(&p, &dir).into_iter().map(|x| x.1));
    }
    out[1..].sort_by_key(|k| k.key());
    Ok(Arc::new(out))
}

fn entry(l: &Set) -> Value {
    let mut v = json!({"version": l[0].version, "sha256": l[0].sha});
    if l.len() > 1 {
        v["needs"] = l[1..].iter().map(|k| (k.key(), json!(k.sha))).collect::<serde_json::Map<_, _>>().into();
    }
    v
}

pub fn input(home: &Path) -> PathBuf {
    let path = home.join(FILE);
    if !path.exists() && home.join("forge.lock").is_file() { home.join("forge.lock") } else { path }
}

fn load(home: &Path) -> Result<serde_json::Map<String, Value>, String> {
    let at = input(home);
    match std::fs::read_to_string(&at) {
        Ok(t) => serde_json::from_str(&t).map_err(|e| format!("Invalid lockfile {}: {e}", at.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Default::default()),
        Err(e) => Err(format!("Cannot read {}: {e}", at.display())),
    }
}

fn save(home: &Path, add: &BTreeMap<String, Value>) -> Result<(), String> {
    let mut all: BTreeMap<String, Value> = load(home)?.into_iter().collect();
    all.extend(add.iter().map(|(k, v)| (k.clone(), v.clone())));
    let (at, tmp) = (home.join(FILE), home.join(format!("{FILE}.{}", crate::pid())));
    std::fs::write(&tmp, serde_json::to_string_pretty(&all).unwrap_or_default() + "\n").and_then(|_| std::fs::rename(&tmp, &at)).map_err(|e| format!("Cannot write {}: {e}", at.display()))
}

pub fn agree(home: &Path, l: &Set) -> Result<bool, String> {
    let all = load(home)?;
    let k = &l[0];
    let Some(v) = all.get(&k.name) else { return Ok(false) };
    let (was, n) = (v["version"].as_str().unwrap_or_default(), &k.name);
    let fix = format!("After reviewing the update, accept it with livwerk lock {n}.");
    if was != k.version {
        return Err(format!("{FILE} pins {n} to {was}, but {} is installed. To restore it, run bun add {n}@{was}. {fix}", k.version));
    }
    if v["sha256"] != json!(k.sha) {
        return Err(format!("The contents of {n}@{was} differ from {FILE}. Remove node_modules/{n} and run bun install. {fix}"));
    }
    let none = serde_json::Map::new();
    let needs = v["needs"].as_object().unwrap_or(&none);
    let now: HashMap<String, &Arc<Kept>> = l[1..].iter().map(|k| (k.key(), k)).collect();
    for (key, sha) in needs {
        let (name, ver) = key.rsplit_once('@').unwrap_or((key, ""));
        match now.get(key) {
            Some(x) if json!(x.sha) == *sha => {}
            Some(_) => return Err(format!("Dependency {name}@{ver} of {n} differs from {FILE}. Remove node_modules/{name} and run bun install. {fix}")),
            None => {
                let have: Vec<&str> = l[1..].iter().filter(|x| x.name == name).map(|x| x.version.as_str()).collect();
                return Err(format!("Dependency {name} of {n} is pinned to {ver} in {FILE}, but {}. Restore it with bun install --frozen-lockfile. {fix}", if have.is_empty() { "it is not installed".to_string() } else { format!("{} is installed", have.join(", ")) }));
            }
        }
    }
    if let Some(x) = l[1..].iter().find(|x| !needs.contains_key(&x.key())) {
        return Err(format!("{n} includes an additional dependency not in {FILE}: {}. {fix}", x.told()));
    }
    Ok(true)
}

fn said(l: &Set) -> String {
    let more: Vec<String> = l[1..].iter().map(|k| k.told()).collect();
    if more.is_empty() { l[0].told() } else { format!("{} (including {})", l[0].told(), more.join(", ")) }
}

pub fn write(home: &Path, l: &[Set]) -> Result<String, String> {
    save(home, &l.iter().map(|s| (s[0].name.clone(), entry(s))).collect())?;
    Ok(format!("{} now records {}", home.join(FILE).display(), l.iter().map(said).collect::<Vec<_>>().join(";")))
}

pub fn redo(names: &[String]) -> Result<String, String> {
    let here = std::env::current_dir().unwrap_or_default();
    let mut by: BTreeMap<PathBuf, Vec<Set>> = BTreeMap::new();
    let names = if names.is_empty() {
        let home = here.ancestors().find(|d| input(d).is_file()).ok_or_else(|| format!("No {FILE} in this directory or its parents. Use livwerk lock <package>."))?;
        load(home)?.keys().cloned().collect()
    } else {
        names.to_vec()
    };
    for n in &names {
        let home = here.ancestors().find(|d| d.join("node_modules").join(n).join("package.json").is_file()).ok_or_else(|| format!("Cannot find {n} in node_modules. Run bun add {n} first."))?;
        by.entry(home.to_path_buf()).or_default().push(set(&home.join("node_modules").join(n))?);
    }
    Ok(by.iter().map(|(h, l)| write(h, l)).collect::<Result<Vec<_>, _>>()?.join("\n"))
}
