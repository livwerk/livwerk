use crate::lock::{Kept, Set, real};
use crate::pkg::Libs;
use crate::pkgs::{Pkg, read};
use engine_jshost::{Book, Form, Stuck, tidy};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

const DISK: &[&str] = &["fs", "fs/promises"];
const NET: &[&str] = &["http", "https", "http2", "net", "dgram", "dns", "tls"];
const PROC: &[&str] = &["child_process", "cluster", "worker_threads"];
const REST: &[&str] = &["assert", "async_hooks", "buffer", "console", "constants", "crypto", "diagnostics_channel", "events", "inspector", "module", "os", "path", "perf_hooks", "process", "punycode", "querystring", "readline", "repl", "stream", "string_decoder", "timers", "tty", "url", "util", "v8", "vm", "wasi", "zlib", "bun"];

#[derive(Clone, Debug)]
pub struct Lent {
    pub home: PathBuf,
    pub set: Set,
    fresh: bool,
}

#[derive(Clone, Default)]
pub struct Taken {
    pub lent: BTreeMap<PathBuf, Lent>,
    pub files: BTreeMap<PathBuf, (Arc<Kept>, BTreeSet<String>)>,
}

pub fn is(p: &Path) -> bool {
    p.components().any(|c| c == Component::Normal("node_modules".as_ref()))
}

pub fn owner(p: &Path) -> Option<(PathBuf, String)> {
    let l: Vec<Component> = p.components().collect();
    let at = l.iter().rposition(|c| *c == Component::Normal("node_modules".as_ref()))?;
    let first = l.get(at + 1)?.as_os_str().to_string_lossy().into_owned();
    let n = 1 + first.starts_with('@') as usize;
    let name: Vec<String> = l.get(at + 1..at + 1 + n)?.iter().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    Some((l[..at + 1 + n].iter().collect(), name.join("/")))
}

pub fn blame(path: &str) -> Option<String> {
    owner(Path::new(&path.replace('\\', "/"))).map(|x| x.1)
}

pub fn spots(text: &str) -> impl Iterator<Item = (Option<String>, String)> {
    let tmp = format!("livwerk-{}.mjs", crate::pid());
    text.lines().filter(move |l| !l.contains("engine:") && !l.replace('\\', "/").contains("/@livwerk/cli/") && !l.contains(&tmp) && [".js:", ".mjs:", ".cjs:", ".ts:"].iter().any(|e| l.contains(e)) && l.trim_start().starts_with("at ")).filter_map(|l| {
        let mut p = l.trim().trim_end_matches(')').rsplit(':');
        let (_, row, path) = (p.next()?, p.next()?, p.next()?);
        Some((blame(path), format!("{} line {row}", path.rsplit(['/', '\\']).next()?)))
    })
}

pub fn named(e: String) -> String {
    let first = spots(&e).next();
    let made = first.as_ref().is_some_and(|x| x.1.contains(".livwerk.") || x.1.contains(".forge."));
    let who = first.and_then(|x| x.0).filter(|n| !e.contains(&format!("Library {n}")));
    let host = e.split_once("ReferenceError: ").and_then(|x| x.1.split_once(" is not defined")).map(|x| x.0).filter(|w| w.len() < 40 && !made);
    who.map_or_else(|| e.clone(), |n| match host {
        Some(w) => format!("Library {n} needs {w}. Only JS built-ins are available, not browser or Node APIs. {e}"),
        None => format!("Library {n} failed: {e}"),
    })
}

pub fn near(name: &str, from: &Path) -> Option<Pkg> {
    from.ancestors().filter(|d| d.file_name().is_none_or(|n| n != "node_modules")).find_map(|d| read(&d.join("node_modules").join(name)))
}

fn builtin(spec: &str) -> Option<&'static str> {
    let s = spec.strip_prefix("node:").or(spec.strip_prefix("bun:")).unwrap_or(spec);
    let of = |l: &[&str]| l.contains(&s);
    if of(DISK) { Some("disk access") } else if of(NET) { Some("network access") } else if of(PROC) { Some("process creation") } else if of(REST) || spec.contains(':') { Some("Node-only APIs") } else { None }
}

fn whole(p: &Path) -> Option<PathBuf> {
    let with = |e: &str| { let mut s = p.as_os_str().to_owned(); s.push(e); PathBuf::from(s) };
    if p.is_file() {
        return Some(p.to_path_buf());
    }
    if let Some(f) = [".js", ".mjs", ".cjs", ".json"].iter().map(|e| with(e)).find(|f| f.is_file()) {
        return Some(f);
    }
    if p.is_dir() {
        let main = read(p).and_then(|k| ["module", "main"].iter().find_map(|m| k.json[*m].as_str().map(|m| tidy(&p.join(m)))));
        return main.filter(|m| m != p).and_then(|m| whole(&m)).or_else(|| ["index.js", "index.mjs", "index.cjs", "index.json"].iter().map(|n| p.join(n)).find(|f| f.is_file()));
    }
    None
}

fn form(p: &Path, home: &Path) -> Result<Form, String> {
    Ok(match p.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "mjs" => Form::Module,
        "cjs" => Form::Common,
        "json" => Form::Json,
        "js" | "" => match p.ancestors().skip(1).take_while(|d| d.starts_with(home)).find_map(read) {
            Some(k) if k.json["type"] == "module" => Form::Module,
            _ => Form::Guess,
        },
        e => return Err(format!("Cannot load .{e} files. Libraries must be compiled to JS")),
    })
}

fn sub(spec: &str) -> (&str, String) {
    crate::pkgs::cut(spec)
}

impl Taken {
    fn enter(&mut self, p: &Pkg) -> Result<(), String> {
        let Some((dir, _)) = owner(&p.dir) else { return Ok(()) };
        let home = dir.ancestors().find(|d| d.file_name().is_some_and(|n| n == "node_modules")).and_then(Path::parent).unwrap_or(Path::new("")).to_path_buf();
        if self.lent.contains_key(&dir) {
            return Ok(());
        }
        let set = crate::lock::set(&dir)?;
        let fresh = !crate::lock::agree(&home, &set)?;
        for k in set.iter() {
            self.files.entry(k.dir.clone()).or_insert_with(|| (k.clone(), BTreeSet::new()));
        }
        self.lent.insert(dir, Lent { home, set, fresh });
        Ok(())
    }

    fn page(&mut self, at: &Path) -> Result<(PathBuf, PathBuf, String), String> {
        let at = real(at);
        let (dir, name) = owner(&at).ok_or_else(|| format!("Cannot import {} from outside the package", at.display()))?;
        let rel = at.strip_prefix(&dir).unwrap_or(&at).to_string_lossy().replace('\\', "/");
        let (kept, used) = self.files.get_mut(&dir).ok_or_else(|| format!("Uses {name} without declaring it in package.json"))?;
        if !kept.has(&rel) {
            return Err(format!("{name} does not contain {rel}"));
        }
        used.insert(rel);
        Ok((at, dir, name))
    }

    fn book(&mut self, at: &Path) -> Result<Book, String> {
        let (at, dir, name) = self.page(at)?;
        let form = form(&at, &dir)?;
        let text = std::fs::read_to_string(&at).map_err(|e| format!("Cannot read {}: {e}", at.display()))?;
        Ok(Book { name, path: at, text, form })
    }

    fn seek(&self, spec: &str, from: &Path, common: bool) -> Result<PathBuf, String> {
        let (dir, name) = owner(from).unwrap_or_default();
        let bad = |e: String| format!("Library {name} {e}");
        let to = if spec.starts_with('.') {
            tidy(&from.parent().unwrap_or(Path::new("")).join(spec))
        } else if spec.starts_with('#') {
            let p = read(&dir).ok_or_else(|| bad("cannot read package.json".into()))?;
            let to = Pkg::look(&p.json["imports"], spec, common).ok_or_else(|| bad(format!("has no imports entry for {spec} in package.json")))?;
            if !to.starts_with('.') {
                return self.seek(&to, &dir.join("package.json"), common);
            }
            tidy(&dir.join(to))
        } else {
            let (other, rest) = sub(spec);
            let own = read(&dir).filter(|p| p.name() == other && !p.json["exports"].is_null());
            match own.or_else(|| (!spec.contains(':')).then(|| near(other, from)).flatten()) {
                Some(p) => p.export(&rest, common).map_err(bad)?,
                None => return Err(bad(match builtin(spec) {
                    Some(why) => format!("requires {spec} ({why}); only computation-only libraries are supported"),
                    None if spec.starts_with('/') => format!("imports an absolute path {spec}"),
                    None => format!("requires {other}, missing from node_modules. Run bun install"),
                })),
            }
        };
        whole(&to).ok_or_else(|| bad(format!("cannot resolve {spec} (expected {})", to.display())))
    }

    pub fn inner(&mut self, spec: &str, from: &Path, common: bool) -> Result<Book, String> {
        let to = self.seek(spec, from, common)?;
        self.book(&to).map_err(|e| format!("Library {} {e}", owner(from).unwrap_or_default().1))
    }
}

fn model(p: &Path) -> bool {
    owner(&real(p)).and_then(|x| read(&x.0)).is_some_and(|k| k.model())
}

impl Libs {
    fn deliver(&mut self, at: &Path, spec: &str, from: &Path) -> Option<Result<Book, String>> {
        if !model(at) {
            return Some(self.taken.book(at));
        }
        let at = match self.taken.page(at) {
            Ok(x) => x.0,
            Err(e) => return Some(Err(e)),
        };
        if !self.trust && at.extension().is_some_and(|e| e == "ts" || e == "mts") {
            return Some(Err(format!("Compile {} to .js first or {}", at.display(), crate::fence::HOW)));
        }
        self.foreign = true;
        self.routes.insert((spec.to_string(), from.to_path_buf()), at);
        None
    }

    pub fn admit(&mut self, script: &Path) -> Result<PathBuf, String> {
        let at = real(script);
        let p = owner(&at).and_then(|x| read(&x.0)).ok_or_else(|| format!("{} is not in an installed package", script.display()))?;
        self.taken.enter(&p)?;
        self.foreign = true;
        Ok(self.taken.page(&at)?.0)
    }

    pub fn library(&mut self, spec: &str, from: &Path, common: bool) -> Option<Result<Book, String>> {
        if spec == "livwerk:bindings" || ["part-raw:", "part-at:", "part-file:"].iter().any(|k| spec.starts_with(k)) {
            return None;
        }
        if is(from) && !model(from) {
            return Some(self.taken.inner(spec, from, common));
        }
        if is(from) {
            if matches!(spec, "livwerk" | "forge") || spec.contains(':') && !spec.starts_with("node:") && !spec.starts_with("bun:") {
                return None;
            }
            return match self.taken.seek(spec, from, common) {
                Ok(at) => self.deliver(&at, spec, from),
                Err(e) => Some(Err(e)),
            };
        }
        let home = from.parent().unwrap_or(Path::new(""));
        let to = if spec.starts_with('.') {
            tidy(&home.join(spec))
        } else if matches!(spec, "livwerk" | "forge") || spec.contains(':') && !spec.starts_with("node:") && !spec.starts_with("bun:") {
            return None;
        } else {
            let bare = !spec.starts_with('#');
            if bare && (spec.contains(':') || crate::pkgs::package(sub(spec).0, home).is_none()) {
                return builtin(spec).map(|why| Err(format!("Scripts cannot use {spec} ({why})")));
            }
            match crate::pkgs::resolve(spec, from) {
                Ok(p) => p,
                Err(e) => return if bare && crate::pkgs::package(sub(spec).0, home).is_some_and(|p| is(&p.dir)) { Some(Err(e)) } else { None },
            }
        };
        if !is(&to) {
            return None;
        }
        let name = owner(&to).map_or(String::new(), |x| x.1);
        let at = (|| {
            let p = owner(&to).and_then(|x| read(&x.0)).ok_or_else(|| format!("Missing {name} in node_modules"))?;
            self.taken.enter(&p)?;
            whole(&to).ok_or_else(|| format!("Library {name} does not contain {}", to.display()))
        })();
        match at {
            Ok(at) => self.deliver(&at, spec, from).map(|r| r.map_err(|e| format!("Library {name}: {e}"))),
            Err(e) => Some(Err(e)),
        }
    }

    pub fn settle(&mut self) -> Result<Option<String>, String> {
        let mut by: BTreeMap<PathBuf, Vec<Set>> = BTreeMap::new();
        for l in self.taken.lent.values_mut().filter(|l| l.fresh) {
            l.fresh = false;
            by.entry(l.home.clone()).or_default().push(l.set.clone());
        }
        let l = by.iter().map(|(h, l)| crate::lock::write(h, l)).collect::<Result<Vec<_>, _>>()?;
        Ok((!l.is_empty()).then(|| l.join("\n")))
    }
}

pub fn stamp(p: &Path) -> u64 {
    let l = owner(p).and_then(|x| crate::lock::set(&x.0).ok());
    crate::fnv(l.iter().flat_map(|l| l.iter()).map(|k| k.sha.as_str()).collect::<String>().as_bytes())
}

pub fn stuck(s: &Stuck) -> String {
    let own = |f: &str| f.starts_with("engine:") || !f.contains(['/', '\\']);
    let spot = |(f, n): &(String, usize)| format!("{} line {n}", f.rsplit(['/', '\\']).next().unwrap_or(f));
    let l: Vec<&(String, usize)> = s.stack.iter().filter(|x| !own(&x.0)).collect();
    let script = l.iter().find(|x| blame(&x.0).is_none()).map(|x| spot(x));
    let at = match (l.first().and_then(|x| Some((blame(&x.0)?, spot(x)))), script) {
        (Some((name, at)), Some(by)) => format!("stopped in library {name} ({at}), called by {by}"),
        (Some((name, at)), None) => format!("stopped in library {name} ({at})"),
        (None, Some(by)) => format!("stopped at {by}"),
        _ => String::from("source line unavailable"),
    };
    if s.memory { format!("Out of memory: {at}") } else { format!("Stopped after {} seconds of uninterrupted execution (possible infinite loop): {at}. Set LIVWERK_JS_SECONDS to allow longer runs", seconds()) }
}

pub fn seconds() -> u64 {
    crate::setting("JS_SECONDS").and_then(|v| v.into_string().ok()).and_then(|s| s.parse().ok()).filter(|n| *n > 0).unwrap_or(60)
}

type Placed = BTreeMap<String, PathBuf>;

fn found(at: &Placed, place: &str, name: &str) -> Option<(String, PathBuf)> {
    let mut d = Some(place);
    while let Some(x) = d {
        let key = if x.is_empty() { format!("node_modules/{name}") } else { format!("{x}/node_modules/{name}") };
        if let Some(p) = at.get(&key) {
            return Some((key, p.clone()));
        }
        d = if x.is_empty() { None } else { Some(x.rsplit_once('/').map_or("", |y| y.0)) };
    }
    None
}

impl Taken {
    pub fn pack(&self, home: &Path) -> Result<Vec<(String, Vec<u8>)>, String> {
        let (mut at, mut out): (Placed, BTreeMap<String, Vec<u8>>) = Default::default();
        let load = |p: &Path| std::fs::read(p).map_err(|e| format!("Cannot read {}: {e}", p.display()));
        for l in self.lent.values() {
            let base = l.home.strip_prefix(home).map_or(String::new(), |p| p.to_string_lossy().replace('\\', "/"));
            let root = if base.is_empty() { "node_modules".to_string() } else { format!("{base}/node_modules") };
            out.insert(if base.is_empty() { crate::lock::FILE.into() } else { format!("{base}/{}", crate::lock::FILE) }, load(&crate::lock::input(&l.home))?);
            let mut next = vec![(format!("{root}/{}", l.set[0].name), l.set[0].dir.clone())];
            while let Some((place, dir)) = next.pop() {
                if at.insert(place.clone(), dir.clone()).is_some() {
                    continue;
                }
                let Some(p) = read(&dir) else { continue };
                for (n, q) in crate::lock::needs(&p, &dir) {
                    match found(&at, &place, &n) {
                        Some((_, d)) if d == q => {}
                        None => next.push((format!("{root}/{n}"), q)),
                        Some(_) => next.push((format!("{place}/node_modules/{n}"), q)),
                    }
                }
            }
        }
        for (place, dir) in &at {
            let Some((kept, used)) = self.files.get(dir) else { continue };
            let mut l: BTreeSet<String> = used.iter().chain(&kept.papers).cloned().collect();
            for u in used {
                l.extend(Path::new(u).ancestors().skip(1).map(|d| d.join("package.json").to_string_lossy().replace('\\', "/")).filter(|f| kept.has(f)));
            }
            l.insert("package.json".into());
            for f in l {
                out.insert(format!("{place}/{f}"), load(&dir.join(&f))?);
            }
            out.insert(format!("{place}/{}", crate::lock::LIST), kept.list.clone().into_bytes());
        }
        Ok(out.into_iter().collect())
    }

    pub fn unlicensed(&self) -> Option<String> {
        let l: Vec<String> = self.files.values().filter(|x| x.0.papers.is_empty()).map(|x| format!("{}({})", x.0.told(), if x.0.license.is_empty() { "not declared in package.json either".to_string() } else { format!("package.json specifies {}", x.0.license) })).collect();
        (!l.is_empty()).then(|| format!("Libraries missing license files: {}", l.join(", ")))
    }
}
