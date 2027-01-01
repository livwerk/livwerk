use engine_api::{ApiError, Ctx, Registry, Value, json};
use crate::mathop::{math, rand};
use engine_jshost::{Book, Bridge, Js, MATH};
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Instant;

pub struct Core {
    pub reg: Registry,
    pub ctx: Ctx,
    pub json: bool,
    pub quiet: bool,
    pub loud: bool,
    pub trace: crate::talk::Trace,
    pub checks: Vec<Value>,
    pub vars: serde_json::Map<String, Value>,
    pub failed_checks: usize,
    pub count: usize,
    pub capture: Option<Vec<String>>,
    pub terse: bool,
    pub last_err: Option<ApiError>,
    pub files: BTreeSet<PathBuf>,
    pub warnings: Vec<String>,
    pub keep: Option<crate::keep::Keep>,
    pub draft: bool,
    pub only: Option<Vec<usize>>,
    pub out: Option<String>,
    pub film: Option<Value>,
    pub bare: bool,
    pub libs: crate::pkg::Libs,
    pub inputs: Option<BTreeSet<PathBuf>>,
    pub tunes: Vec<Tune>,
    pub tuned: std::collections::BTreeMap<String, f64>,
    pub units: crate::unit::Units,
    pub params: Vec<Value>,
    pub asked: Value,
    pub lines: std::collections::BTreeMap<String, String>,
    pub placed: Option<Value>,
    pub manifest: Value,
    pub pics: Vec<(PathBuf, Value)>,
    pub preview: bool,
    pub accept: bool,
    pub project: Value,
    held: Vec<crate::stage::Stage>,
    pub started: std::time::SystemTime,
    pub src: String,
}

#[derive(Clone, Debug)]
pub struct Tune {
    pub name: String,
    pub value: f64,
    pub lo: f64,
    pub hi: f64,
    pub step: Option<f64>,
}

fn files_in(v: &Value, l: &mut BTreeSet<PathBuf>) {
    match v {
        Value::Object(m) => m.values().for_each(|x| files_in(x, l)),
        Value::Array(a) => a.iter().for_each(|x| files_in(x, l)),
        Value::String(s) if s.len() < 1000 && s.contains('.') && Path::new(s).is_file() => drop(l.insert(std::path::absolute(s).unwrap_or_else(|_| s.into()))),
        _ => {}
    }
}

pub fn inline(v: &Value, max: usize) -> String {
    let s = v.to_string();
    if s.chars().count() <= max { s } else { format!("{} …({} characters total)", s.chars().take(max).collect::<String>(), s.chars().count()) }
}

impl Core {
    pub fn new(reg: Registry, ctx: Ctx) -> Core {
        Core { reg, ctx, json: false, quiet: false, loud: true, trace: Default::default(), checks: Vec::new(), vars: serde_json::Map::new(), failed_checks: 0, count: 0, capture: None, terse: false, last_err: None, files: BTreeSet::new(), warnings: Vec::new(), keep: None, draft: false, only: None, out: None, film: None, bare: false, libs: Default::default(), inputs: None, tunes: Vec::new(), tuned: Default::default(), units: Default::default(), params: Vec::new(), asked: json!({}), lines: Default::default(), placed: None, manifest: Value::Null, pics: Vec::new(), preview: false, accept: false, project: Value::Null, held: Vec::new(), started: std::time::SystemTime::now(), src: String::new() }
    }

    pub fn say(&mut self, line: String) {
        match &mut self.capture {
            Some(buf) => buf.push(line),
            None if self.json && self.trace != crate::talk::Trace::Own => crate::voice::err(line),
            None => crate::voice::out(line),
        }
    }

    pub fn call(&mut self, name: &str, args: &Value) -> Result<Value, ApiError> {
        let t0 = Instant::now();
        if let Err(e) = crate::fence::check(&self.reg, name, args) {
            self.last_err = Some(e.clone());
            return Err(e.with("command", name));
        }
        if let Some(l) = &mut self.inputs {
            files_in(args, l);
        }
        if self.bare && let Some(x) = crate::draft::skip(name, args) {
            return match x {
                Some((n, a)) => self.reg.call(&mut self.ctx, n, &a),
                None => Ok(json!({"id": args["id"], "path": args["path"], "tris": 0})),
            };
        }
        let light = if self.draft { crate::draft::lighten(name, args) } else { None };
        let args = light.as_ref().unwrap_or(args);
        let res = crate::studio::check(&self.reg, name).and_then(|_| self.reach(name, args));
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        self.count += 1;
        crate::voice::slow(name, ms);
        match res {
            Ok(v) => {
                self.traced(name, ms, true, &v);
                self.note(name, args, &v);
                Ok(v)
            }
            Err(e) if e.code == "check_failed" => {
                self.failed_checks += 1;
                let mut j = e.to_json();
                self.traced(name, ms, false, &j);
                self.checks.push(json!({"command": name, "code": e.code, "msg": e.msg, "hint": e.hint}));
                j["failed"] = json!(true);
                Ok(j)
            }
            Err(e) => {
                if self.terse {
                    self.say(format!("{name} ✗ {}: {}", e.code, inline(&json!(e.msg), 600)));
                }
                self.last_err = Some(e.clone());
                Err(e.with("command", name).with("args", args.clone()))
            }
        }
    }

    fn reach(&mut self, name: &str, args: &Value) -> Result<Value, ApiError> {
        let info = self.reg.command_info(name);
        let key = self.keep.as_mut().filter(|_| !cfg!(target_arch = "wasm32") || name != "film.shot").and_then(|k| {
            k.feel(info, name, args);
            k.key(info, name, args)
        });
        if let (Some(key), Some(k)) = (key, &mut self.keep) {
            if let Some(v) = k.find(key, self.ctx.get_mut::<crate::stage::Stage>()) {
                return Ok(v);
            }
            self.ctx.get::<crate::stage::Stage>().watch();
        }
        let t0 = Instant::now();
        let res = self.reg.call(&mut self.ctx, name, args);
        if let (Some(key), Some(k)) = (key, &mut self.keep) {
            let st = self.ctx.get::<crate::stage::Stage>();
            let logs = st.unwatch();
            if let Ok(v) = &res {
                let files: Vec<PathBuf> = [&args["path"], &v["path"]].into_iter().chain(v["passes"].as_array().into_iter().flatten()).filter_map(Value::as_str).map(PathBuf::from).filter(|p| p.is_file()).collect::<BTreeSet<_>>().into_iter().collect();
                k.store(key, st, logs, v, &files, t0.elapsed().as_secs_f64() * 1000.0);
            }
        }
        let mut v = res?;
        for (n, a) in crate::cmd_scene::follow(&mut v) {
            self.reg.call(&mut self.ctx, &n, &a)?;
        }
        Ok(v)
    }

    fn note(&mut self, name: &str, args: &Value, out: &Value) {
        if out["film"].is_object() {
            self.film = Some(out["film"].clone());
        }
        if let Some(w) = out["fallback"].as_str() {
            self.warn(format!("{name}: {w}"));
        }
        if let (Some(p), true) = (out["path"].as_str(), out["cells"][0]["lens"].is_array()) {
            self.pics.push((PathBuf::from(p), out["cells"].clone()));
        }
        for w in out["warnings"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            self.warn(format!("{name}: {w}"));
        }
        let mut paths: Vec<&Value> = vec![&args["path"], &args["dir"], &out["path"]];
        paths.extend(out["passes"].as_array().into_iter().flatten());
        for p in paths.into_iter().filter_map(Value::as_str) {
            let fresh = std::fs::metadata(p).and_then(|m| m.modified()).is_ok_and(|t| t + std::time::Duration::from_secs(2) >= self.started);
            if fresh && !name.ends_with(".load") {
                self.files.insert(std::path::absolute(p).unwrap_or_else(|_| PathBuf::from(p)));
            }
        }
    }

    pub fn warn(&mut self, w: String) {
        if self.warnings.len() < 50 && !self.warnings.contains(&w) {
            self.warnings.push(w);
        }
    }

    fn internal(&mut self, what: &str, a: &Value) -> Result<Value, ApiError> {
        Ok(match what {
            "commands" => json!(crate::studio::commands(&self.reg).map(|c| c.name).collect::<Vec<_>>()),
            "draft" => json!(self.draft),
            "preview" => json!(self.preview),
            "trial" => json!(crate::trial()),
            "out" => json!(self.out),
            "only" => json!(self.only),
            "bare" => json!(self.bare),
            "asked" => self.asked.clone(),
            "budget" => crate::budget::declare(self.ctx.get_mut(), a)?,
            "vars" => Value::Object(self.vars.clone()),
            "math_names" => json!(MATH),
            "math" => {
                let (op, x, y) = (a[0].as_u64().unwrap_or(u64::MAX) as usize, a[1].as_f64().unwrap_or(f64::NAN), a[2].as_f64().unwrap_or(0.0));
                json!(math(op, x, y))
            }
            "tune" => {
                let (name, v) = (a["name"].as_str().unwrap_or_default().to_string(), a["value"].as_f64().unwrap_or(0.0));
                let (lo, hi) = (a["lo"].as_f64().unwrap_or(v), a["hi"].as_f64().unwrap_or(v));
                let step = a["step"].as_f64().filter(|s| *s > 0.0);
                let snap = |x: f64| step.map_or(x, |s| ((lo + ((x - lo) / s).round() * s) * 1e9).round() / 1e9);
                let now = self.tuned.get(&name).map_or(v, |x| snap(*x)).clamp(lo, hi);
                if !self.tunes.iter().any(|t| t.name == name) {
                    self.tunes.push(Tune { name, value: now, lo, hi, step });
                }
                json!(now)
            }
            "ffmpeg" => {
                if !self.bare && !cfg!(target_arch = "wasm32") {
                    crate::reel_out::ready()?;
                }
                Value::Null
            }
            "param" => {
                if !self.params.iter().any(|p| p["name"] == a["name"]) {
                    self.params.push(a.clone());
                }
                Value::Null
            }
            "unit" => crate::unit::call(self, a)?,
            "space" => crate::ask::ask(self, a)?,
            "mate" => crate::mate_tell::call(a)?,
            "world" => crate::world::call(self, a)?,
            "feel" => crate::feel::feel(self, a)?,
            "project" => self.project.clone(),
            "own" => { crate::fence::read(Path::new(a.as_str().unwrap_or_default()))?; let (id, src) = self.libs.own(Path::new(a.as_str().unwrap_or_default())); json!({"id": id, "src": src}) }
            "placed" => {
                self.placed = Some(a.clone());
                Value::Null
            }
            "manifest" => {
                self.manifest = a.clone();
                Value::Null
            }
            "lines" => {
                self.lines.extend(a.as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))));
                Value::Null
            }
            "hold" => {
                let st = self.ctx.get_mut::<crate::stage::Stage>();
                if a == "keep" {
                    self.held.push(st.clone());
                } else if let Some(was) = self.held.pop() {
                    st.back(was);
                }
                Value::Null
            }
            "marks" => {
                let st = self.ctx.get::<crate::stage::Stage>();
                json!(a.as_array().into_iter().flatten().filter_map(Value::as_str).map(|o| st.objs.digest_of(o).map(|h| format!("{h:x}"))).collect::<Vec<_>>())
            }
            "warn" => {
                self.warn(a.as_str().unwrap_or_default().to_string());
                Value::Null
            }
            "clock" => {
                crate::voice::lap(a.as_str().unwrap_or_default());
                Value::Null
            }
            "rand" => json!(rand(a.as_f64().unwrap_or(0.0))),
            "echo" => {
                if !self.quiet {
                    self.say(a.as_str().unwrap_or_default().to_string());
                }
                Value::Null
            }
            _ => return Err(ApiError::not_found(format!("Script environment lacks __{what}"))),
        })
    }
}

pub struct ForgeBridge(pub Rc<RefCell<Core>>);

impl Bridge for ForgeBridge {
    fn call(&mut self, name: &str, args_json: &str) -> String {
        let mut core = self.0.borrow_mut();
        let args: Value = match serde_json::from_str(if args_json.is_empty() { "null" } else { args_json }) {
            Ok(v) => v,
            Err(e) => return json!({"err": ApiError::bad_args(format!("Invalid JSON argument: {e}")).to_json()}).to_string(),
        };
        let res = match name.strip_prefix("__") {
            Some(what) => {
                let t = Instant::now();
                let r = core.internal(what, &args);
                crate::voice::slow(&format!("{name} {}", args["op"]), t.elapsed().as_secs_f64() * 1000.0);
                r
            }
            None => {
                let own = name.strip_prefix('+');
                core.loud = own.is_some();
                let r = core.call(own.unwrap_or(name), &args);
                core.loud = true;
                r
            }
        };
        match res {
            Ok(v) => json!({"ok": v}).to_string(),
            Err(e) => json!({"err": e.to_json()}).to_string(),
        }
    }
    fn blob_put(&mut self, _id: &str, _bytes: Vec<u8>) {}
    fn blob_take(&mut self, _id: &str) -> Option<Vec<u8>> {
        None
    }
    fn read_file(&mut self, path: &str) -> Result<Vec<u8>, String> {
        crate::fence::read(Path::new(path)).map_err(|e| e.msg)?;
        std::fs::read(path).map_err(|e| format!("Cannot read {path}: {e}"))
    }
    fn module(&mut self, spec: &str, from: &Path) -> Option<Result<(PathBuf, String), String>> {
        self.0.borrow_mut().libs.module(spec, from)
    }
    fn source(&mut self, path: &Path) -> Option<Result<String, String>> {
        Some(self.0.borrow_mut().libs.read(path))
    }
    fn linked(&mut self) -> Result<(), String> {
        let mut core = self.0.borrow_mut();
        #[cfg(feature = "node")]
        if !core.libs.trust && (core.libs.foreign || !core.libs.taken.lent.is_empty()) {
            return Err("External code requires the standalone CLI or explicit --trust after reviewing all dependencies".into());
        }
        core.libs.linked()?;
        if let Some(s) = core.libs.settle()? {
            crate::voice::err(s);
        }
        core.libs.fence();
        Ok(())
    }
    fn library(&mut self, spec: &str, from: &Path, common: bool) -> Option<Result<Book, String>> {
        self.0.borrow_mut().libs.library(spec, from, common)
    }
    fn shelf(&mut self) -> String {
        include_str!("jslib.js").into()
    }
    fn info(&mut self) -> String {
        "forge".into()
    }
    fn log(&mut self, text: &str) {
        if !text.starts_with("[script] Unhandled Promise rejection") {
            self.0.borrow_mut().say(text.to_string());
        }
    }
}

pub fn run_src(js: &mut Js, core: &Rc<RefCell<Core>>, src: &str) -> Result<(), String> {
    if src != "-" {
        js.main(Path::new(src));
    }
    core.borrow_mut().src = src.to_string();
    let solo = core.borrow_mut().libs.solo(src);
    let done = match solo {
        Some(text) => run_text(js, core, &text, true),
        None => run_file(js, core, src),
    };
    let done = done.map_err(|e| explained(js, e));
    done.map_err(|e| crate::jslib::named(e.replace("Code generation from strings disallowed for this context", "Scripts using external libraries cannot generate code from strings (eval, new Function)").replace("Array buffer allocation failed", "Array buffer allocation exceeds memory limit (6 GB total)")))
}

fn explained(js: &mut Js, e: String) -> String {
    let first = e.lines().next().unwrap_or_default().to_string();
    let told = if first.contains("of null (reading '") {
        js.action("missed", "").ok().filter(|s| !s.is_empty() && s != "undefined")
    } else if let Some(w) = first.strip_suffix(" is not defined").and_then(|x| x.rsplit(' ').next()).or_else(|| first.split_once("Can't find variable: ").map(|(_, n)| n)) {
        js.action("has", &json!([w]).to_string()).ok().filter(|s| s == "1").map(|_| format!("{w} is not defined. Add: import {{ {w} }} from \"livwerk\""))
    } else { None };
    told.map_or(e.clone(), |t| format!("Error: {t}\n{}", e.lines().skip(1).collect::<Vec<_>>().join("\n")))
}

fn run_text(js: &mut Js, core: &Rc<RefCell<Core>>, text: &str, generated: bool) -> Result<(), String> {
    let path = crate::temp().join(format!("livwerk-{}.mjs", crate::pid()));
    let tmp = engine_jshost::tidy(&std::path::absolute(path).map_err(|e| e.to_string())?);
    core.borrow_mut().libs.wrapper = generated.then(|| tmp.clone());
    core.borrow_mut().libs.overlay.insert(tmp.clone(), text.to_string());
    let res = js.import(&tmp).and_then(|_| js.action("end", "").map(drop));
    let libs = &mut core.borrow_mut().libs;
    libs.wrapper = None;
    (libs.sources.remove(&tmp), libs.overlay.remove(&tmp));
    res
}

fn run_file(js: &mut Js, core: &Rc<RefCell<Core>>, src: &str) -> Result<(), String> {
    if src == "-" {
        let mut text = String::new();
        std::io::Read::read_to_string(&mut std::io::stdin(), &mut text).map_err(|e| format!("Cannot read stdin: {e}"))?;
        return run_text(js, core, &text, false);
    }
    js.import(Path::new(src)).and_then(|_| js.action("end", "").map(drop))
}
