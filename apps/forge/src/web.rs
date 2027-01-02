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

thread_local! {
    static HUNT: RefCell<Option<(crate::gather::Hunt, String)>> = const { RefCell::new(None) };
}

pub struct Run {
    core: Rc<RefCell<Core>>,
    js: Js,
    opts: Opts,
    src: String,
    isolate: Option<String>,
    reuse: Option<Vec<String>>,
    dir: PathBuf,
    from: Instant,
    world: Option<crate::world::live::Maker>,
}

fn plain(e: ApiError) -> String {
    if e.hint.is_empty() { e.msg } else { format!("{}\nFix: {}", e.msg, e.hint) }
}

fn missing(core: &Core, path: &str) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    text.trim().is_empty().then(|| format!("{} is empty", core.libs.homes.first().map_or(path.to_string(), |h| Path::new(path).strip_prefix(h).unwrap_or(Path::new(path)).display().to_string())))
}

impl Run {
    pub fn boot(ask: &Value) -> Result<Run, String> {
        let from = Instant::now();
        let on = |k: &str| ask[k].as_bool() == Some(true);
        let text = |k: &str, d: &str| ask[k].as_str().unwrap_or(d).to_string();
        engine_core_trace::par::set_width(ask["threads"].as_u64().unwrap_or(1) as usize);
        crate::fence::lower();
        crate::studio::set(false);
        crate::glb_bake::LIVE.store(false, Relaxed);
        crate::surface::QUICK.store(if on("draft") { 512 } else { 0 }, Relaxed);
        crate::solid::next_turn();
        let (reg, ctx) = crate::boot();
        let mut core = Core::new(reg, ctx);
        core.draft = on("draft");
        core.quiet = false;
        core.trace = crate::talk::Trace::Own;
        core.asked["render"] = json!(false);
        core.asked["plain"] = json!(false);
        if !ask["detail"].is_null() {
            core.asked["detail"] = ask["detail"].clone();
        }
        core.vars = ask["vars"].as_object().cloned().unwrap_or_default();
        let dir = PathBuf::from(text("out", "/out"));
        core.out = Some(dir.display().to_string());
        core.libs.outs.push(dir.clone());
        if ask["gather"].is_object() {
            crate::gather::quiet(&mut core, ask["gather"].clone());
        }
        core.keep = Keep::open(PathBuf::from(text("cache", "/cache")));
        crate::keep::share(core.keep.is_some());
        let core = Rc::new(RefCell::new(core));
        let js = env(core.clone())?;
        let opts = Opts { sheet: false, check: on("check"), ..Opts::default() };
        Ok(Run { core, js, opts, src: String::new(), isolate: None, reuse: None, dir, from, world: None })
    }

    pub fn start(&mut self, ask: &Value) -> Result<Value, String> {
        self.from = Instant::now();
        self.isolate = ask["isolate"].as_str().map(String::from);
        self.reuse = ask["reuse"].as_array().map(|l| l.iter().filter_map(Value::as_str).map(String::from).collect());
        let mut core = self.core.borrow_mut();
        core.started = std::time::SystemTime::now();
        core.vars = ask["vars"].as_object().cloned().unwrap_or_default();
        self.opts.check = ask["check"].as_bool() == Some(true);
        core.asked["web"] = json!(ask["render"].as_str().unwrap_or("preview"));
        if core.asked["web"] == "image" {
            core.asked["render"] = Value::Null;
        }
        core.asked["plain"] = json!(ask["sketch"].as_bool() == Some(true));
        if ask["world"].is_object() {
            core.asked["world"] = ask["world"].clone();
            core.asked["render"] = json!(false);
            crate::surface::QUICK.store(if core.asked["plain"] == true { 64 } else { 512 }, Relaxed);
        }
        crate::glb_bake::LIVE.store(ask["preview"].as_bool() == Some(true), Relaxed);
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

    pub fn world(&mut self, ask: &Value) -> Result<Value, String> {
        use crate::world::live::{Maker, write_kind};
        let say = |e: ApiError| crate::jslib::named(e.msg);
        let dir = self.dir.clone();
        let _ = std::fs::create_dir_all(&dir);
        match ask["op"].as_str() {
            Some("job") => {
                self.js.action("end", "").map_err(crate::jslib::named)?;
                write_kind(&mut self.core.borrow_mut(), &dir, ask["texture"].as_u64().unwrap_or(512) as u32).map_err(say)
            }
            Some("open") => {
                let (m, plan) = Maker::new(&mut self.js, &self.core, &dir).map_err(say)?;
                self.world = Some(m);
                Ok(plan)
            }
            Some("kind") => self.world.as_mut().ok_or("No world is open")?.take(ask["name"].as_str().unwrap_or_default(), &dir).map_err(say),
            _ => {
                let at: Vec<[u32; 3]> = serde_json::from_value(ask["tiles"].clone()).map_err(|e| e.to_string())?;
                self.world.as_mut().ok_or("No world is open")?.tiles(&mut self.js, &self.core, &at).map_err(say)
            }
        }
    }

    pub fn hunt(run: Option<&Run>, ask: &Value) -> Value {
        HUNT.with(|h| {
            let mut h = h.borrow_mut();
            let Some((hunt, src)) = h.as_mut() else { return Value::Null };
            let more = match (ask["found"].as_str(), run) {
                (Some(l), Some(run)) => { let core = run.core.borrow(); hunt.step(&core, ask["left"].as_str(), crate::gather::found(&core, l)) }
                _ => true,
            };
            if more {
                return json!({"ask": hunt.ask()});
            }
            let src = src.clone();
            h.take().and_then(|x| x.0.told(&src)).map_or(Value::Null, |e| json!({"told": e.msg}))
        })
    }

    pub fn finish(mut self, failed: Option<String>) -> i32 {
        HUNT.with(|h| *h.borrow_mut() = failed.as_ref().and_then(|e| Some((crate::gather::Hunt::new(&self.core.borrow(), e, 2000)?, self.src.clone()))));
        let res = match failed {
            Some(e) => Err(crate::jslib::named(e)),
            None => self.js.action("end", "").map(drop).map_err(crate::jslib::named),
        };
        if res.is_ok() && let Some(id) = &self.isolate {
            let mut core = self.core.borrow_mut();
            let st = core.ctx.get_mut::<crate::stage::Stage>();
            let others = st.objs.keys().filter(|k| *k != id).cloned().collect::<Vec<_>>();
            for k in others {
                st.objs.remove(&k);
            }
            st.clouds.clear();
            st.phys.clear();
            st.gear = Value::Null;
            st.budget = Value::Null;
            st.notes.retain(|k, _| k == id);
        }
        if res.is_ok() && crate::glb_bake::LIVE.load(Relaxed) {
            let core = self.core.borrow();
            let st = core.ctx.get::<crate::stage::Stage>();
            let l = crate::glb_bake::lost::plain(st, &st.objs.keys().cloned().collect::<Vec<_>>());
            if core.asked["plain"] != true && !l.is_empty() {
                crate::voice::out(format!("The live preview shows plain color on {}. The exported GLB has the full textures", l.join(", ")));
            }
        }
        if res.is_ok() && !self.opts.check && let Some(reuse) = &self.reuse {
            let saved = preview(&self.core.borrow(), &self.dir, &self.src, reuse);
            if saved.is_some() {
                crate::book::trim();
                return 0;
            }
        }
        if res.is_ok() && self.opts.check {
            let _ = self.js.action("lined", "");
        }
        let code = crate::runout::finish(&mut self.core.borrow_mut(), res, &self.dir, &self.opts, self.from, &self.src);
        crate::book::trim();
        code
    }
}

fn preview(core: &Core, dir: &Path, src: &str, reuse: &[String]) -> Option<()> {
    use crate::digest::{Hash, Sink};
    use engine_core_mesh::v::{sub, vmax, vmin};
    use std::collections::{BTreeMap, BTreeSet};
    let st = core.ctx.get::<crate::stage::Stage>();
    if core.failed_checks != 0 || !core.libs.missing.is_empty() || core.film.is_some() || !st.clouds.is_empty() || !st.clips.is_empty() || !st.phys.is_empty() || !st.gear.is_null() || !st.act.is_null() || !st.budget.is_null() || st.objs.is_empty() {
        return None;
    }
    let old = reuse.iter().collect::<BTreeSet<_>>();
    let mut groups = BTreeMap::<u64, Vec<String>>::new();
    let mut objects = Vec::new();
    let mut lo = [f32::INFINITY; 3];
    let mut hi = [f32::NEG_INFINITY; 3];
    let mut tris = 0;
    for (id, o) in &st.objs {
        if o.rig.is_some() || o.follow.is_some() || o.lod.is_some() || !o.mesh.morphs.is_empty() || o.mesh.nt() == 0 {
            return None;
        }
        let n = o.mesh.nt() * o.copies();
        let (a, b) = o.bounds();
        lo = vmin(lo, a);
        hi = vmax(hi, b);
        tris += n;
        objects.push(json!({"id": id, "size": sub(b, a), "tris": n}));
        let textured = o.mesh.mats.iter().any(|name| st.mats.get(name).is_some_and(|m| {
            m.base_tex.is_some() || m.data_tex.is_some() || m.ao_tex.is_some() || m.normal_tex.is_some() || m.emit_tex.is_some()
        }));
        let group = if textured { 0 } else { 1 + crate::fnv(id.as_bytes()) % 64 };
        groups.entry(group).or_default().push(id.clone());
    }
    let save = crate::glb_out::Save { pic: crate::glb_pic::Pic::Png, cover: false, loose: false, instancing: true, compact: false, pack: false, still: true, sun: None, lamps: Vec::new() };
    let mut keys = Vec::new();
    let mut warnings = core.warnings.clone();
    for (i, (&group, ids)) in groups.iter().enumerate() {
        let mut h = Hash::default();
        if group == 0 {
            for name in st.texs.keys() {
                h.text(name);
                h.text(&format!("{:x}", st.texs.digest_of(name)?));
            }
        }
        for id in ids {
            h.text(id);
            h.text(&format!("{:x}", st.objs.digest_of(id)?));
            h.text(&serde_json::to_string(&st.notes.get(id)).ok()?);
            for name in &st.objs[id].mesh.mats {
                h.text(&format!("{:?}", st.mats.digest_of(name)));
            }
        }
        let key = format!("batch:{:032x}", h.end());
        if !old.contains(&key) {
            let data = crate::glb_out::write_opts(st, ids, &save, &mut warnings).ok()?;
            std::fs::write(dir.join(format!("batch-{i}.glb")), data).ok()?;
        }
        keys.push(key);
    }
    let mut report = json!({"ok": true, "draft": core.draft, "params": core.params, "warnings": warnings, "tris": tris, "objects": objects, "size": sub(hi, lo), "batches": keys, "view": {"air": crate::cmd_air::for_web(&st.air)}});
    report["incremental"] = crate::unit::incremental(core, src, true);
    report["parts"] = crate::unit::report(core);
    if st.style.is_object() {
        report["style"] = st.style.clone();
    }
    if let Some(k) = &core.keep {
        report["reused"] = json!({"commands": k.hits, "saved_ms": k.saved_ms.round()});
        k.tidy(core.started);
    }
    std::fs::write(dir.join("report.json"), serde_json::to_vec(&report).ok()?).ok()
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
