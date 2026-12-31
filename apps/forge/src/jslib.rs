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
    text.lines().filter(move |l| !l.contains("engine:") && !l.contains(&tmp) && [".js:", ".mjs:", ".cjs:", ".ts:"].iter().any(|e| l.contains(e)) && l.trim_start().starts_with("at ")).filter_map(|l| {
        let mut p = l.trim().trim_end_matches(')').rsplit(':');
        let (_, row, path) = (p.next()?, p.next()?, p.next()?);
        Some((blame(path), format!("{} 第 {row} 行", path.rsplit(['/', '\\']).next()?)))
    })
}

pub fn named(e: String) -> String {
    let first = spots(&e).next();
    let made = first.as_ref().is_some_and(|x| x.1.contains(".livwerk.") || x.1.contains(".forge."));
    let who = first.and_then(|x| x.0).filter(|n| !e.contains(&format!("库 {n}")));
    let host = e.split_once("ReferenceError: ").and_then(|x| x.1.split_once(" is not defined")).map(|x| x.0).filter(|w| w.len() < 40 && !made);
    who.map_or_else(|| e.clone(), |n| match host {
        Some(w) => format!("库 {n} 要用 {w},这里没有:只有 JS 语言自带的东西,浏览器和 Node 的都没有。{e}"),
        None => format!("库 {n} 里出错:{e}"),
    })
}

pub fn near(name: &str, from: &Path) -> Option<Pkg> {
    from.ancestors().filter(|d| d.file_name().is_none_or(|n| n != "node_modules")).find_map(|d| read(&d.join("node_modules").join(name)))
}

fn builtin(spec: &str) -> Option<&'static str> {
    let s = spec.strip_prefix("node:").or(spec.strip_prefix("bun:")).unwrap_or(spec);
    let of = |l: &[&str]| l.contains(&s);
    if of(DISK) { Some("读写磁盘") } else if of(NET) { Some("联网") } else if of(PROC) { Some("起进程") } else if of(REST) || spec.contains(':') { Some("Node 才有的东西") } else { None }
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
        e => return Err(format!(".{e} 文件这里载不了:只能用编成 js 的库")),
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
        let (dir, name) = owner(&at).ok_or_else(|| format!("{} 在包外面,不能引用", at.display()))?;
        let rel = at.strip_prefix(&dir).unwrap_or(&at).to_string_lossy().replace('\\', "/");
        let (kept, used) = self.files.get_mut(&dir).ok_or_else(|| format!("用了 {name},但没在自己的 package.json 里写它"))?;
        if !kept.has(&rel) {
            return Err(format!("{name} 里没有 {rel}"));
        }
        used.insert(rel);
        Ok((at, dir, name))
    }

    fn book(&mut self, at: &Path) -> Result<Book, String> {
        let (at, dir, name) = self.page(at)?;
        let form = form(&at, &dir)?;
        let text = std::fs::read_to_string(&at).map_err(|e| format!("读 {} 失败:{e}", at.display()))?;
        Ok(Book { name, path: at, text, form })
    }

    fn seek(&self, spec: &str, from: &Path, common: bool) -> Result<PathBuf, String> {
        let (dir, name) = owner(from).unwrap_or_default();
        let bad = |e: String| format!("库 {name} {e}");
        let to = if spec.starts_with('.') {
            tidy(&from.parent().unwrap_or(Path::new("")).join(spec))
        } else if spec.starts_with('#') {
            let p = read(&dir).ok_or_else(|| bad("的 package.json 读不了".into()))?;
            let to = Pkg::look(&p.json["imports"], spec, common).ok_or_else(|| bad(format!("的 package.json 里 imports 没有写 {spec}")))?;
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
                    Some(why) => format!("要用 {spec}({why}):这里只能用纯计算的库"),
                    None if spec.starts_with('/') => format!("引用了绝对路径 {spec}"),
                    None => format!("要用 {other},node_modules 里没有:bun install"),
                })),
            }
        };
        whole(&to).ok_or_else(|| bad(format!("引用的 {spec} 不在(要找 {})", to.display())))
    }

    pub fn inner(&mut self, spec: &str, from: &Path, common: bool) -> Result<Book, String> {
        let to = self.seek(spec, from, common)?;
        self.book(&to).map_err(|e| format!("库 {} {e}", owner(from).unwrap_or_default().1))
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
            return Some(Err(format!("{} 要先编成 .js,或者{}", at.display(), crate::fence::HOW)));
        }
        self.foreign = true;
        self.routes.insert((spec.to_string(), from.to_path_buf()), at);
        None
    }

    pub fn admit(&mut self, script: &Path) -> Result<PathBuf, String> {
        let at = real(script);
        let p = owner(&at).and_then(|x| read(&x.0)).ok_or_else(|| format!("{} 不在装好的包里", script.display()))?;
        self.taken.enter(&p)?;
        self.foreign = true;
        Ok(self.taken.page(&at)?.0)
    }

    pub fn library(&mut self, spec: &str, from: &Path, common: bool) -> Option<Result<Book, String>> {
        if ["part-raw:", "part-at:", "part-file:"].iter().any(|k| spec.starts_with(k)) {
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
                return builtin(spec).map(|why| Err(format!("脚本里不能用 {spec}({why})")));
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
            let p = owner(&to).and_then(|x| read(&x.0)).ok_or_else(|| format!("node_modules 里没有 {name}"))?;
            self.taken.enter(&p)?;
            whole(&to).ok_or_else(|| format!("库 {name} 里没有 {}", to.display()))
        })();
        match at {
            Ok(at) => self.deliver(&at, spec, from).map(|r| r.map_err(|e| format!("库 {name}:{e}"))),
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
    let spot = |(f, n): &(String, usize)| format!("{} 第 {n} 行", f.rsplit(['/', '\\']).next().unwrap_or(f));
    let l: Vec<&(String, usize)> = s.stack.iter().filter(|x| !own(&x.0)).collect();
    let script = l.iter().find(|x| blame(&x.0).is_none()).map(|x| spot(x));
    let at = match (l.first().and_then(|x| Some((blame(&x.0)?, spot(x)))), script) {
        (Some((name, at)), Some(by)) => format!("停在库 {name} 里({at}),是 {by} 调的"),
        (Some((name, at)), None) => format!("停在库 {name} 里({at})"),
        (None, Some(by)) => format!("停在 {by}"),
        _ => String::from("停在哪一行没查到"),
    };
    if s.memory { format!("内存用光了,停下了:{at}") } else { format!("连着算了 {} 秒没停,当死循环停下了:{at}。真要算这么久:设环境变量 LIVWERK_JS_SECONDS", seconds()) }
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
        let load = |p: &Path| std::fs::read(p).map_err(|e| format!("读 {} 失败:{e}", p.display()));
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
        let l: Vec<String> = self.files.values().filter(|x| x.0.papers.is_empty()).map(|x| format!("{}({})", x.0.told(), if x.0.license.is_empty() { "package.json 里也没写".to_string() } else { format!("package.json 写的是 {}", x.0.license) })).collect();
        (!l.is_empty()).then(|| format!("没带许可证文件的库:{}", l.join("、")))
    }
}
