use engine_api::{Value, json};
use engine_jshost::tidy;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Clone, Default)]
pub struct Libs {
    pub parts: Vec<PathBuf>,
    pub assets: Vec<PathBuf>,
    pub names: String,
    pub missing: BTreeSet<String>,
    pub sources: BTreeMap<PathBuf, u64>,
    pub used: BTreeMap<String, PathBuf>,
    pub(crate) wrapper: Option<PathBuf>,
    pub overlay: BTreeMap<PathBuf, String>,
    pub taken: crate::jslib::Taken,
    pub trust: bool,
    pub foreign: bool,
    pub homes: Vec<PathBuf>,
    pub outs: Vec<PathBuf>,
    pub routes: BTreeMap<(String, PathBuf), PathBuf>,
}

type Got = Result<(PathBuf, String), String>;

pub const MAIN: [&str; 4] = ["main.livwerk.js", "main.livwerk.ts", "main.forge.js", "main.forge.ts"];
const EXT: [&str; 4] = [".livwerk.js", ".livwerk.ts", ".forge.js", ".forge.ts"];

pub fn script_name(name: &str) -> bool {
    EXT.iter().any(|e| name.ends_with(*e))
}

pub fn part_name(name: &std::ffi::OsStr) -> bool {
    name.to_str().and_then(|n| n.strip_prefix("part")).is_some_and(|e| EXT.contains(&e))
}

pub fn main_of(dir: &Path) -> Result<PathBuf, String> {
    MAIN.iter().map(|n| dir.join(n)).find(|p| p.is_file()).ok_or_else(|| format!("Missing main.livwerk.js in {}. Start the project there and import other files from it.", dir.display()))
}

pub(crate) fn project(rest: &mut [String], out_path: &mut Option<String>, fit: &mut crate::fit::Opts, libs: &mut Libs) -> Result<(), String> {
    if let [op, src, ..] = rest && ["run", "fit", "vary", "pack"].contains(&op.as_str()) && std::path::Path::new(&*src).is_dir() && !Path::new(&*src).join("package.json").is_file() {
        let full = |p: &str| std::path::absolute(p).map_or_else(|_| p.to_string(), |p| p.display().to_string());
        let home = std::path::PathBuf::from(full(src));
        *src = main_of(&home)?.display().to_string();
        *out_path = match (out_path.take(), op.as_str()) {
            (Some(p), _) => Some(full(&p)),
            (None, "run") => Some(home.join("out").display().to_string()),
            (None, "pack") => Some(format!("{}.livwerk.zip", home.display())),
            _ => None,
        };
        fit.shots.iter_mut().for_each(|s| s.photo = full(&s.photo));
        for p in libs.parts.iter_mut().chain(&mut libs.assets) {
            *p = std::path::absolute(&*p).unwrap_or_else(|_| p.clone());
        }
        let _ = std::env::set_current_dir(&home);
    }
    Ok(())
}

static PLAIN: Mutex<BTreeMap<PathBuf, (u64, String)>> = Mutex::new(BTreeMap::new());

#[derive(Default)]
struct Exports {
    part: bool,
    main: bool,
    derived: bool,
    whole: bool,
}

fn exports(mut text: &str, entry: bool) -> Exports {
    let mut result = Exports::default();
    if !text.contains("export") { return result; }
    let derived = entry && text.contains("default") && (text.contains("derive") || text.contains("theme"));
    let main = entry && text.contains("main");
    let whole = entry && text.contains("default");
    if !derived && !whole && !text.contains("part") { return result; }
    let mut top = Vec::new();
    let mut stack = Vec::new();
    let mut recent = [""; 5];
    while !text.is_empty() {
        if stack.last() == Some(&'`') {
            if let Some(rest) = text.strip_prefix("${") {
                stack.push('}');
                text = rest;
            } else {
                let mut chars = text.chars();
                match chars.next() {
                    Some('`') => { stack.pop(); }
                    Some('\\') => { chars.next(); }
                    _ => {}
                }
                text = chars.as_str();
            }
            continue;
        }
        text = text.trim_start();
        let Some(c) = text.chars().next() else { break };
        if text.starts_with("//") || text.starts_with("#!") {
            text = text.trim_start_matches(|ch| !matches!(ch, '\n' | '\r' | '\u{2028}' | '\u{2029}'));
            continue;
        }
        if let Some(rest) = text.strip_prefix("/*") {
            text = rest.split_once("*/").map_or("", |(_, tail)| tail);
            continue;
        }
        let start = text;
        text = &text[c.len_utf8()..];
        let ident = |ch: char| ch.is_alphanumeric() || matches!(ch, '_' | '$');
        if ident(c) {
            text = text.trim_start_matches(ident);
        } else if matches!(c, '\'' | '"') {
            let mut chars = text.chars();
            while let Some(ch) = chars.next() {
                if ch == c { break; }
                if ch == '\\' { chars.next(); }
            }
            text = chars.as_str();
        }
        let token = &start[..start.len() - text.len()];
        recent.rotate_left(1);
        recent[4] = token;
        if main && recent == ["import", ".", "meta", ".", "main"] {
            result.main = true;
            return result;
        }
        if stack.is_empty() {
            if recent.ends_with(&["export", "const", "part"]) {
                result.part = true;
                if !main { return result; }
            }
            if (derived || whole) && !result.part { top.push(token); }
        }
        match c {
            '(' => stack.push(')'),
            '[' => stack.push(']'),
            '{' => stack.push('}'),
            '`' => stack.push('`'),
            _ if stack.last() == Some(&c) => { stack.pop(); }
            _ => {}
        }
    }
    if stack.is_empty() && let Some(i) = top.windows(2).position(|w| w == ["export", "default"]) {
        result.whole = true;
        let tail = &top[i + 2..];
        if let [base, calls @ ..] = tail && top.windows(3).any(|w| w == ["import", *base, "from"]) {
            let mut rest = calls;
            while let [".", "derive" | "theme", "(", more @ ..] = rest {
                rest = more;
            }
            result.derived = rest.len() < calls.len() && matches!(rest, [] | [";", ..]);
        }
    }
    result
}

fn good(id: &str, most: usize, upper: bool) -> bool {
    !id.is_empty() && id.len() <= most && id.bytes().all(|b| b.is_ascii_digit() || b.is_ascii_lowercase() || b == b'-' || upper && (b.is_ascii_uppercase() || b == b'_')) && !id.starts_with('-')
}

fn plain(path: &Path, code: String) -> Result<String, String> {
    if cfg!(target_arch = "wasm32") {
        return Ok(code);
    }
    let mark = crate::fnv(code.as_bytes());
    let mut kept = PLAIN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((h, s)) = kept.get(path).filter(|x| x.0 == mark) {
        debug_assert_eq!(*h, mark);
        return Ok(s.clone());
    }
    let bun = crate::setting("BUN").unwrap_or_else(|| "bun".into());
    let o = std::process::Command::new(bun).args(["build", "--no-bundle", "--target=browser"]).arg(path).output().map_err(|e| format!("Bun is required to strip TypeScript types: {e}. Install Bun or use JavaScript."))?;
    if !o.status.success() {
        return Err(format!("Cannot strip TypeScript types in {}: {}", path.display(), String::from_utf8_lossy(&o.stderr)));
    }
    let s = String::from_utf8_lossy(&o.stdout).into_owned();
    kept.insert(path.to_path_buf(), (mark, s.clone()));
    Ok(s)
}

fn part_origin(path: &Path) -> Option<Value> {
    let path = std::path::absolute(path).ok()?;
    let actual = path.canonicalize().ok()?;
    for dir in path.parent()?.ancestors() {
        if dir.ends_with("node_modules") || dir.parent().is_none() { return None; }
        match dir.join("package.json").symlink_metadata() {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Ok(m) if m.is_file() => {}
            _ => return None,
        }
        let pkg = crate::pkgs::read(dir)?;
        let name = pkg.name();
        let valid = |s: &str| !s.is_empty() && !s.starts_with('.') && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b));
        let named = match name.strip_prefix('@') {
            Some(pair) => pair.split_once('/').is_some_and(|(scope, id)| valid(scope) && valid(id)),
            None => valid(name),
        };
        let rel = actual.strip_prefix(dir.canonicalize().ok()?).ok()?;
        if !named || rel != path.strip_prefix(dir).ok()? { return None; }
        let file = rel.to_str()?.replace(std::path::MAIN_SEPARATOR, "/");
        if file.is_empty() || file.contains(['\\', ':']) || file.chars().any(char::is_control) { return None; }
        return Some(json!({ "package": name, "file": file }));
    }
    None
}

impl Libs {
    pub fn around(&mut self, script: &Path) {
        let home = script.parent().unwrap_or(Path::new(""));
        self.homes.push(home.to_path_buf());
        let more = |k: &str| crate::setting(k).map(|v| std::env::split_paths(&v).collect::<Vec<_>>()).unwrap_or_default();
        self.parts.extend([home.join(".parts"), home.join("parts")]);
        self.parts.extend(more("PARTS"));
        self.assets.push(home.join("assets"));
        self.assets.extend(more("ASSETS"));
    }

    pub fn fence(&self) {
        if !self.foreign || self.trust {
            return;
        }
        let read: Vec<PathBuf> = self.homes.iter().chain(self.taken.lent.values().map(|l| &l.home)).chain(&self.parts).chain(&self.assets).cloned().collect();
        crate::fence::raise(&read, &self.outs);
    }

    pub fn solo(&mut self, src: &str) -> Option<String> {
        let mut guard = "";
        let from = if src.starts_with("part:") { src.to_string() } else {
            let p = Path::new(src);
            let text = self.over(p).or_else(|| std::fs::read_to_string(p).ok())?;
            let entry = exports(&text, true);
            if entry.main { return None; }
            if entry.part {
                let home = p.parent()?;
                self.parts.insert(0, if part_name(p.file_name()?) { home.parent()? } else { home }.to_path_buf());
            } else if entry.derived {
                guard = "if (runtime.factoryModel(namespace.default)?.derived) ";
            } else if entry.whole {
                return Some(format!("import runtime from 'livwerk:bindings'; import * as namespace from {};\nruntime.entry(namespace.default);\n", json!(format!("part-at:{}", tidy(&std::path::absolute(p).ok()?).display()))));
            } else {
                return None;
            }
            format!("part-at:{}", tidy(&std::path::absolute(p).ok()?).display())
        };
        Some(format!("import runtime from 'livwerk:bindings'; import * as namespace from {};\n{guard}runtime.solo(namespace.default, namespace.part);\n", json!(from)))
    }

    fn part(&self, id: &str) -> Option<PathBuf> {
        self.parts.iter().flat_map(|d| EXT.into_iter().flat_map(move |e| [d.join(format!("{id}{e}")), d.join(id).join(format!("part{e}"))])).find(|p| p.is_file())
    }

    fn over(&self, p: &Path) -> Option<String> {
        if self.overlay.is_empty() { None } else { self.overlay.get(&std::path::absolute(p).ok()?).cloned() }
    }

    fn relative(&self, spec: &str, from: &Path) -> PathBuf {
        let p = tidy(&from.parent().unwrap_or(Path::new("")).join(spec));
        let exists = |q: &Path| q.is_file() || !self.overlay.is_empty() && std::path::absolute(q).is_ok_and(|a| self.overlay.contains_key(&a));
        if exists(&p) { return p; }
        ["ts", "js"].iter().map(|e| PathBuf::from(format!("{}.{e}", p.display()))).find(|q| exists(q)).unwrap_or(p)
    }

    fn to(&self, spec: &str, from: &Path) -> Option<PathBuf> {
        match spec.split_once(':') {
            Some(("part", id)) => self.part(id),
            Some(("asset", id)) => self.assets.iter().map(|d| d.join(id).join("asset.json")).find(|p| p.is_file()),
            Some(_) => None,
            None if spec.starts_with("./") || spec.starts_with("../") => Some(self.relative(spec, from)),
            None if spec.starts_with('.') => Some(tidy(&from.parent()?.join(spec))),
            None if matches!(spec, "livwerk" | "forge") => None,
            None => crate::pkgs::resolve(spec, from).ok(),
        }
    }

    fn whole(&self, p: &Path, seen: &mut BTreeSet<PathBuf>) -> u64 {
        if !seen.insert(p.to_path_buf()) {
            return 0;
        }
        let text = self.over(p).or_else(|| std::fs::read_to_string(p).ok()).unwrap_or_default();
        let mut mark = crate::fnv(text.as_bytes());
        for part in text.split("import").skip(1).chain(text.split("export").skip(1).filter(|x| x.trim_start().starts_with(['*', '{']))) {
            let Some(q) = part.find(['"', '\'']) else { continue };
            let rest = &part[q + 1..];
            let Some(spec) = rest.find(&part[q..q + 1]).map(|e| &rest[..e]) else { continue };
            if let Some(to) = self.to(spec, p) {
                let own = if crate::jslib::is(&to) { crate::jslib::stamp(&to) } else { self.whole(&to, seen) };
                mark = crate::fnv(format!("{mark:x}{spec}{own:x}").as_bytes());
            }
        }
        mark
    }

    fn file(&mut self, p: PathBuf) -> Got {
        let text = self.read(&p)?;
        if !exports(&text, false).part {
            return Ok((p, text));
        }
        let (id, src) = self.own(&p);
        let origin = json!(part_origin(&p));
        let raw = json!(format!("part-raw:{}", p.display()));
        Ok((PathBuf::from(format!("part-of:{}", p.display())), format!("import runtime from 'livwerk:bindings'; import make, {{ part }} from {raw};\nexport * from {raw};\nexport default runtime.part({}, part, make, \"{src}\", {origin});\n", json!(id))))
    }

    pub fn own(&self, p: &Path) -> (String, String) {
        let (stem, dir) = (p.file_name().unwrap_or_default().to_string_lossy().split('.').next().unwrap_or("").to_string(), p.parent().and_then(|d| d.file_name()).map_or(String::new(), |n| n.to_string_lossy().into_owned()));
        let id = if ["part", "main", "index"].contains(&stem.as_str()) { dir } else { stem };
        (id, format!("{:x}", self.whole(p, &mut BTreeSet::new())))
    }

    pub fn module(&mut self, spec: &str, from: &Path) -> Option<Got> {
        let key = || PathBuf::from(spec);
        if let Some(p) = self.routes.get(&(spec.to_string(), from.to_path_buf())).cloned() {
            return Some(self.file(p));
        }
        if spec.starts_with("./") || spec.starts_with("../") {
            return Some(self.file(self.relative(spec, from)));
        }
        if let Some(p) = spec.strip_prefix("part-at:").filter(|_| self.over(from).is_some() && !crate::jslib::is(from)) {
            return Some(self.file(PathBuf::from(p)));
        }
        if let Some(p) = spec.strip_prefix("part-raw:").filter(|p| from.to_str().and_then(|f| f.strip_prefix("part-of:")) == Some(p)) {
            return Some(self.read(Path::new(p)).map(|t| (PathBuf::from(p), t)));
        }
        if spec.starts_with('#') || !spec.contains(':') && !matches!(spec, "livwerk" | "forge") {
            return Some(crate::pkgs::resolve(spec, from).and_then(|p| self.file(p)));
        }
        if spec == "livwerk:bindings" && (self.wrapper.as_deref() == Some(from) || from.to_str().is_some_and(|s| matches!(s, "livwerk" | "forge") || s.starts_with("part-of:") || s.starts_with("asset:") || s.starts_with("part:"))) {
            return Some(Ok((key(), "export default import.meta.bindings;".into())));
        }
        if matches!(spec, "livwerk" | "forge") {
            return Some(Ok((key(), format!("import runtime from 'livwerk:bindings'; export const {{ {} }} = runtime.api;\n", self.names))));
        }
        let (kind, id) = spec.split_once(':').unwrap_or(("", spec));
        Some(match kind {
            "part" | "part-file" if !good(id, 41, false) => Err(format!("Invalid part name {spec}. Example: part:turned-leg.")),
            "part" => match self.part(id) {
                Some(p) => {
                    let src = self.whole(&p, &mut BTreeSet::new());
                    let origin = json!(part_origin(&p));
                    self.used.insert(spec.to_string(), p);
                    Ok((key(), format!("import runtime from 'livwerk:bindings'; import * as namespace from \"part-file:{id}\";\nexport const part = namespace.part;\nexport default runtime.part({}, part, namespace.default, \"{src:x}\", {origin});\n", json!(id))))
                }
                None => {
                    self.missing.insert(spec.to_string());
                    Ok((key(), "export const part = {}; export default () => {};\n".into()))
                }
            },
            "part-file" => self.part(id).ok_or_else(|| format!("Part not found: {id}")).and_then(|p| Ok((p.clone(), self.read(&p)?))),
            "asset" if !good(id, 81, true) => Err(format!("Invalid asset name {spec}. Example: asset:brown_planks_03.")),
            "asset" => match self.assets.iter().map(|d| d.join(id)).find(|d| d.join("asset.json").is_file()) {
                Some(d) => {
                    self.used.insert(spec.to_string(), d.clone());
                    std::fs::read_to_string(d.join("asset.json")).map_err(|e| format!("Cannot read asset {id}: {e}")).and_then(|s| serde_json::from_str::<Value>(&s).map_err(|e| format!("Invalid asset.json for {id}: {e}"))).map(|mut v| {
                    v["dir"] = json!(d.display().to_string().replace('\\', "/"));
                    (key(), format!("import runtime from 'livwerk:bindings'; export default runtime.asset({v});\n"))
                })
                }
                None => {
                    self.missing.insert(spec.to_string());
                    Ok((key(), "export default () => {};\n".into()))
                }
            },
            _ => Err(format!("Cannot import {spec} from {}. Use a relative path starting with ./, a package name, a #alias, part:name, asset:name, or the built-in livwerk module.", from.display())),
        })
    }

    pub fn read(&mut self, path: &Path) -> Result<String, String> {
        #[cfg(not(target_arch = "wasm32"))]
        if !self.trust && !self.foreign && self.over(path).is_none() && crate::pkgs::external_source(path)? {
            self.foreign = true;
        }
        let code = match self.over(path) {
            Some(t) => t,
            None => crate::fence::read(path).map_err(|e| e.msg).and_then(|_| std::fs::read_to_string(path).map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { format!("No file {}, which the script imports. If the script was copied out of a larger folder, copy that whole folder", path.display()) } else { format!("Cannot read module {}: {e}", path.display()) }))?,
        };
        self.sources.insert(path.to_path_buf(), crate::fnv(code.as_bytes()));
        match path.extension().and_then(|e| e.to_str()) {
            Some("ts" | "mts") if crate::fence::on() => Err(format!("Compile third-party module {} to JavaScript first, or {}", path.display(), crate::fence::HOW)),
            Some("ts" | "mts") => plain(path, code),
            Some("json") => Ok(format!("export default {code};\n")),
            _ => Ok(code),
        }
    }

    pub fn linked(&self) -> Result<(), String> {
        if self.missing.is_empty() { Ok(()) } else { Err(format!("Missing: {}", self.lacking())) }
    }

    pub fn lacking(&self) -> String {
        self.missing.iter().map(|m| m.replacen("part:", "part ", 1).replacen("asset:", "asset ", 1)).collect::<Vec<_>>().join(", ")
    }

    pub fn mark(&self) -> u64 {
        let lent = self.taken.files.values().flat_map(|x| x.0.sha.bytes());
        crate::fnv(self.sources.values().flat_map(|h| h.to_le_bytes()).chain(lent).collect::<Vec<u8>>().as_slice())
    }
}
