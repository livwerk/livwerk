use crate::env::env;
use crate::keep::Keep;
use crate::runout::Opts;
use crate::script::Core;
use engine_api::{ApiError, Value, json};
use engine_jshost::{Bridge, Form, Js};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Instant;

pub struct Run {
    core: Rc<RefCell<Core>>,
    js: Js,
    opts: Opts,
    src: String,
    dir: PathBuf,
    from: Instant,
}

fn plain(e: ApiError) -> String {
    if e.hint.is_empty() { e.msg } else { format!("{}\n改法:{}", e.msg, e.hint) }
}

fn missing(core: &Core, path: &str) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    text.trim().is_empty().then(|| format!("{} 是空的", core.libs.homes.first().map_or(path.to_string(), |h| Path::new(path).strip_prefix(h).unwrap_or(Path::new(path)).display().to_string())))
}

impl Run {
    pub fn boot(ask: &Value) -> Result<Run, String> {
        let from = Instant::now();
        let on = |k: &str| ask[k].as_bool() == Some(true);
        let text = |k: &str, d: &str| ask[k].as_str().unwrap_or(d).to_string();
        crate::fence::lower();
        crate::studio::set(false);
        crate::surface::QUICK.store(if on("draft") { 512 } else { 0 }, Relaxed);
        crate::solid::next_turn();
        let (reg, ctx) = crate::boot();
        let mut core = Core::new(reg, ctx);
        core.draft = on("draft");
        core.quiet = false;
        core.asked["render"] = json!(false);
        core.asked["plain"] = json!(false);
        if !ask["detail"].is_null() {
            core.asked["detail"] = ask["detail"].clone();
        }
        core.vars = ask["vars"].as_object().cloned().unwrap_or_default();
        let dir = PathBuf::from(text("out", "/out"));
        core.out = Some(dir.display().to_string());
        core.libs.outs.push(dir.clone());
        core.keep = Keep::open(PathBuf::from(text("cache", "/cache")));
        crate::keep::share(core.keep.is_some());
        let core = Rc::new(RefCell::new(core));
        let js = env(core.clone())?;
        let opts = Opts { sheet: false, check: on("check"), ..Opts::default() };
        Ok(Run { core, js, opts, src: String::new(), dir, from })
    }

    pub fn start(&mut self, ask: &Value) -> Result<Value, String> {
        self.from = Instant::now();
        let mut core = self.core.borrow_mut();
        core.started = std::time::SystemTime::now();
        core.vars = ask["vars"].as_object().cloned().unwrap_or_default();
        self.opts.check = ask["check"].as_bool() == Some(true);
        core.asked["plain"] = json!(ask["sketch"].as_bool() == Some(true));
        self.src = ask["entry"].as_str().map(str::to_owned).unwrap_or_else(|| crate::pkg::main_of(Path::new("/model")).unwrap_or_else(|_| PathBuf::from("/model/main.livwerk.js")).display().to_string());
        core.libs.around(Path::new(&self.src));
        let _ = std::env::set_current_dir(ask["home"].as_str().unwrap_or("/model"));
        if let Some(e) = missing(&core, &self.src) {
            return Err(e);
        }
        let start = crate::pkgs::start(Some(&self.src)).map_err(plain)?;
        core.project = crate::pkgs::told(&start.forge);
        core.libs.wrapper = None;
        Ok(match core.libs.solo(&self.src) {
            Some(code) => {
                let at = PathBuf::from("/tmp/livwerk-1.mjs");
                core.libs.wrapper = Some(at.clone());
                core.libs.overlay.insert(at.clone(), code.clone());
                json!({"key": at, "text": code})
            }
            None => json!({"key": self.src, "text": core.libs.read(Path::new(&self.src))?}),
        })
    }

    pub fn finish(mut self, failed: Option<String>) -> i32 {
        let res = match failed {
            Some(e) => Err(crate::jslib::named(e)),
            None => self.js.action("end", "").map(drop).map_err(crate::jslib::named),
        };
        if res.is_ok() && self.opts.check {
            let _ = self.js.action("lined", "");
        }
        let code = crate::runout::finish(&mut self.core.borrow_mut(), res, &self.dir, &self.opts, self.from, &self.src);
        crate::book::trim();
        code
    }
}

pub fn link(b: &mut dyn Bridge, spec: &str, from: &Path) -> Result<Value, String> {
    let (key, text) = match b.library(spec, from, false) {
        Some(Ok(book)) if book.form == Form::Module => (book.path, book.text),
        Some(Ok(book)) => return Err(format!("{} is CommonJS. The web host supports ESM only.", book.name)),
        Some(Err(e)) => return Err(e),
        None => b.module(spec, from).unwrap_or_else(|| Err(format!("Unsupported import: {spec}")))?,
    };
    Ok(json!({"key": key, "text": text}))
}

pub fn types() -> String {
    let (reg, _) = crate::boot();
    crate::types::dts(&reg)
}

pub fn version() -> Value {
    serde_json::from_str(&crate::version::line(true)).unwrap_or_default()
}

pub fn help(words: &str) -> Result<String, String> {
    let (reg, _) = crate::boot();
    crate::help::help(&reg, &words.split_whitespace().collect::<Vec<_>>()).map_err(plain)
}
