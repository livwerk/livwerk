use crate::env::env;
use crate::script::{Core, inline, run_src};
use engine_api::{ApiError, Value, json};
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Clone, Copy, Default, PartialEq)]
pub enum Trace {
    #[default]
    Off,
    Own,
    All,
}

impl Core {
    pub fn traced(&mut self, name: &str, ms: f64, ok: bool, v: &Value) {
        let all = self.trace == Trace::All;
        let own = self.trace == Trace::Own && (self.json || self.loud && !self.quiet && !self.terse);
        if !all && !own && (ok || self.json) {
            return;
        }
        let line = match (self.json, ok) {
            (true, true) => json!({"command": name, "ms": ms, "ok": v}).to_string(),
            (true, false) => json!({"command": name, "ms": ms, "err": v}).to_string(),
            (false, true) => format!("{name} → {}  ({ms:.0} ms)", inline(v, 300)),
            (false, false) => format!("{name} ✗ {}", inline(v, 2000)),
        };
        if all { crate::voice::err(line) } else { self.say(line) }
    }

    pub fn left(&self) -> Vec<&str> {
        self.placed.as_ref().and_then(|p| p["left"].as_array()).into_iter().flatten().filter_map(Value::as_str).collect()
    }
}

pub fn placed(core: &Core) {
    if core.trace == Trace::All {
        if let Some(t) = crate::unit::summary(core) {
            crate::voice::err(t);
        }
        if let Some(p) = &core.placed {
            let names: Vec<&str> = p["names"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
            crate::voice::err(format!("{} parts in the scene ({})", p["put"], names.join(", ")));
        }
    }
    let left = core.left();
    if !left.is_empty() {
        crate::voice::err(format!("Built but not added to the scene: {}", left.join(", ")));
    }
}

#[derive(Default)]
pub struct Sight {
    pub show: String,
    pub from: String,
    pub cut: String,
    pub diff: Option<String>,
    pub shots: Value,
    pub most: Option<usize>,
    pub cell: u32,
}

pub fn preview(views: &[String], cell: u32, path: Option<&str>, pixels: &[[u32; 2]]) -> String {
    let o = json!({"view": views.join(","), "cell": cell, "path": path, "pixels": pixels});
    json!([o]).to_string()
}

pub fn picture(who: Option<&String>, path: &str, s: &Sight) -> String {
    let mut o = json!({});
    if let Some(w) = who {
        o["of"] = json!(w);
    }
    if !s.show.is_empty() {
        o["show"] = json!(s.show.split(',').map(str::trim).filter(|x| !x.is_empty()).collect::<Vec<_>>());
    }
    if let Some((k, v)) = s.cut.split_once('=') {
        (o["axis"], o["at"]) = (json!(k), v.parse::<f64>().map_or(json!(v), |x| json!(x)));
    }
    if let Some((a, e)) = s.from.strip_prefix("az").and_then(|x| x.split_once("el")) {
        o["from"] = json!([a.parse::<f64>().unwrap_or(30.0), e.parse::<f64>().unwrap_or(20.0)]);
    } else if !s.from.is_empty() {
        o["from"] = json!(s.from);
    }
    if let Some(n) = s.most {
        o["n"] = json!(n);
    }
    if s.cell > 0 {
        o["cell"] = json!(s.cell);
    }
    if s.shots.is_object() {
        o["shots"] = s.shots.clone();
    }
    format!("JSON.stringify(scene.picture({}, {o}))", json!(path))
}

pub fn noted(core: &Core, src: &str, ok: bool) -> u64 {
    if core.film.is_some() || !std::path::Path::new(src).is_file() {
        return 0;
    }
    let st = core.ctx.get::<crate::stage::Stage>();
    let told = if ok { json!({"ok": true, "tris": st.objs.values().map(|o| o.mesh.nt() * o.copies()).sum::<usize>()}) } else { json!({"ok": false}) };
    crate::steps::note(src, &core.libs.sources, told).unwrap_or(0)
}

pub fn former(now: &Core, src: &str, want: &str, extra: &[&dyn engine_api::Plugin]) -> Result<(Value, Rc<RefCell<Core>>), ApiError> {
    let step = crate::steps::pick(src, if want == "last" { "" } else { want })?;
    let (reg, ctx) = crate::boot_with(extra);
    let mut core = Core::new(reg, ctx);
    (core.quiet, core.terse, core.vars, core.draft, core.libs) = (true, true, now.vars.clone(), now.draft, now.libs.clone());
    core.libs.overlay = crate::steps::texts(src, &step);
    core.keep = crate::keep::dir_default().filter(|_| now.keep.is_some()).and_then(crate::keep::Keep::open);
    let core = Rc::new(RefCell::new(core));
    env(core.clone()).and_then(|mut js| run_src(&mut js, &core, src)).map_err(|e| ApiError::new("script_error", format!("The script as of step {} does not run: {}", step["n"], e.lines().next().unwrap_or_default())))?;
    Ok((step["n"].clone(), core))
}

pub fn differ(now: &Core, src: &str, want: &str, path: &str, extra: &[&dyn engine_api::Plugin]) -> Result<String, ApiError> {
    use crate::{scene::RScene, space::World, stage::Stage};
    let (step, core) = former(now, src, want, extra)?;
    let old = core.borrow();
    let two = [old.ctx.get::<Stage>(), now.ctx.get::<Stage>()];
    let worlds = two.map(World::of);
    let scenes = two.map(|st| RScene::quick(st, &st.objs.keys().cloned().collect::<Vec<_>>()));
    let side = |k: usize| crate::compare::Side { st: two[k], w: &worlds[k] };
    let (mut told, pic) = crate::compare::compare(&side(0), &side(1), [&scenes[0], &scenes[1]]);
    crate::cmd_io::save_png(std::path::Path::new(path), &pic)?;
    (told["from"], told["picture"]) = (step, json!(path));
    Ok(told.to_string())
}

pub fn query(js: &mut engine_jshost::Js, core: &Rc<RefCell<Core>>, expression: &str) -> Result<String, String> {
    module(js, core, format!("import {{ scene }} from 'livwerk'; export default ({expression});"))
}

pub fn module(js: &mut engine_jshost::Js, core: &Rc<RefCell<Core>>, code: String) -> Result<String, String> {
    let path = crate::temp().join(format!("livwerk-query-{}.mjs", crate::pid()));
    let entry = engine_jshost::tidy(&std::path::absolute(path).map_err(|e| e.to_string())?);
    core.borrow_mut().libs.overlay.insert(entry.clone(), code);
    let result = js.import_result(&entry);
    let libs = &mut core.borrow_mut().libs;
    libs.overlay.remove(&entry);
    libs.sources.remove(&entry);
    result
}

pub fn question(l: &[String]) -> String {
    const OWN: [&str; 10] = ["distance", "overlaps", "bounds", "volume", "surface", "raycast", "closestPoint", "normalAt", "contains", "sampleSurface"];
    let one = |s: &String| serde_json::from_str::<Value>(s).map_or_else(|_| if s.trim_start().starts_with('{') { format!("({s})") } else { json!(s).to_string() }, |v| v.to_string());
    let ask = match l {
        [] => "scene.issues()".to_string(),
        [x] if x.contains('(') => x.clone(),
        [op, who, b] if ["distance", "overlaps"].contains(&op.as_str()) => format!("scene.get({}).{}(scene.get({}))", json!(who), if op == "distance" { "distanceTo" } else { op }, json!(b)),
        [op, who, rest @ ..] if OWN.contains(&op.as_str()) => format!("scene.get({}).{op}({})", json!(who), rest.iter().map(one).collect::<Vec<_>>().join(", ")),
        [op, who, rest @ ..] if op == "section" => format!("scene.section({})", json!({"of": who, "axis": rest.first().map_or("y", String::as_str), "at": rest.get(1).map(|x| x.parse::<f64>().map_or(json!(x), |x| json!(x)))})),
        [op, rest @ ..] => format!("scene.{op}({})", rest.iter().map(one).collect::<Vec<_>>().join(", ")),
    };
    format!("JSON.stringify({ask})")
}
