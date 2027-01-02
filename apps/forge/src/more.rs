use crate::env::env;
use crate::script::{Core, run_src};
use crate::voice::tell;
use engine_api::{ApiError, Plugin, Value, json};
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

pub const NAMES: [&str; 8] = ["context", "report", "pick", "diff", "export", "extract", "tune", "world"];

#[derive(Default)]
pub struct Opts {
    pub target: String,
    pub allow: Vec<String>,
    pub rect: Option<String>,
    pub name: String,
    pub shots: Value,
    pub quick: bool,
    pub most: Option<usize>,
    pub world: crate::world::Ask,
}

pub fn flags(argv: &mut Vec<String>) -> Result<Opts, ApiError> {
    let mut o = Opts::default();
    match argv.first().map(String::as_str) {
        Some("inspect") => return inspecting(argv, o),
        Some("run") => {
            o.quick = argv.iter().any(|a| a == "--preview");
            argv.retain(|a| a != "--preview");
            return Ok(o);
        }
        Some(a) if NAMES.contains(&a) => {}
        _ => return Ok(o),
    }
    let mut rest = Vec::new();
    let mut it = std::mem::take(argv).into_iter();
    while let Some(a) = it.next() {
        if o.world.flag(&a, &mut it)? {
            continue;
        }
        let mut next = |what: &str| it.next().filter(|v| !v.starts_with("--")).ok_or_else(|| ApiError::bad_args(format!("{a} requires {what}")));
        match a.as_str() {
            "--target" => o.target = next("a target: web, mobile, print, blender or unity")?,
            "--allow" => o.allow.extend(next("the parts allowed to change, e.g. \"Gift.Bow.*\"")?.split(',').map(|x| x.trim().to_string())),
            "--rect" => o.rect = Some(next("left,top,right,bottom in pixels")?),
            "--name" => o.name = next("a part name")?,
            _ => rest.push(a),
        }
    }
    *argv = rest;
    Ok(o)
}

fn inspecting(argv: &mut Vec<String>, mut o: Opts) -> Result<Opts, ApiError> {
    let mut rest = Vec::new();
    let mut it = std::mem::take(argv).into_iter().peekable();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--contacts" => o.shots["contacts"] = json!(true),
            "--focus" => o.shots["focus"] = json!(it.next().filter(|v| !v.starts_with("--")).ok_or_else(|| ApiError::bad_args("--focus requires a part name"))?),
            "--smallest" => o.shots["smallest"] = json!(it.next().and_then(|v| v.parse::<u32>().ok()).ok_or_else(|| ApiError::bad_args("--smallest requires a count"))?),
            "--closeups" => o.most = Some(it.next().and_then(|v| v.parse().ok()).ok_or_else(|| ApiError::bad_args("--closeups requires a count, 0 for none"))?),
            "--views" if it.peek().is_some_and(|v| v.parse::<u32>().is_ok()) => o.shots["views"] = json!(it.next().and_then(|v| v.parse::<u32>().ok())),
            _ => rest.push(a),
        }
    }
    if o.shots.is_object() && ["contacts", "focus", "smallest"].iter().all(|k| o.shots[*k].is_null()) {
        return Err(ApiError::bad_args("--views with a count requires --focus <part>"));
    }
    *argv = rest;
    Ok(o)
}

pub fn tier(core: &mut Core, f: &Opts) -> crate::runout::Opts {
    (core.preview, core.draft) = (f.quick, f.quick);
    if !f.quick {
        return Default::default();
    }
    crate::surface::QUICK.store(512, std::sync::atomic::Ordering::Relaxed);
    crate::runout::Opts { check: false, views: vec!["iso".into()], cell: 640, ..Default::default() }
}

fn lines(v: &Value) -> String {
    let g = |a: &str, b: &str| &v[a][b];
    let pct = |x: &Value| format!("{:.0}%", x.as_f64().unwrap_or(0.0) * 100.0);
    let mut l = vec![
        format!("Geometry     {} triangles ({} stored), {} duplicate meshes, {} hidden faces, {} non-manifold edges", g("geometry", "triangles"), g("geometry", "stored"), g("geometry", "duplicateMeshes"), pct(g("geometry", "hiddenFaces")), g("geometry", "nonManifoldEdges")),
        format!("Rendering    {} materials, {} draw calls, {} textures, {} MB texture memory", g("rendering", "materials"), g("rendering", "drawCalls"), g("rendering", "textures"), g("rendering", "textureMB")),
        format!("Composition  covers {}, {} parts, {} fully hidden{}", pct(g("composition", "coverage")), g("composition", "parts"), g("composition", "occluded"), g("composition", "occludedNames").as_array().filter(|l| !l.is_empty()).map_or(String::new(), |l| format!(" ({})", l.iter().filter_map(Value::as_str).take(4).collect::<Vec<_>>().join(", ")))),
    ];
    let s = g("composition", "smallest");
    if s.is_object() {
        l.push(format!("Smallest     {}: at {} px image width it covers {} px", s["who"].as_str().unwrap_or_default(), s["of"], s["pixels"]));
    }
    for d in v["tooDense"].as_array().into_iter().flatten() {
        l.push(format!("Too dense    {}: {} triangles for {} px on screen", d["who"].as_str().unwrap_or_default(), d["tris"], d["pixels"]));
    }
    l.join("\n")
}

fn shown(v: &Value) -> String {
    let s = |k: &str| v[k].as_str().map(str::to_string).unwrap_or_else(|| v[k].to_string());
    let s2 = |r: &Value| r["kind"].as_str().unwrap_or_default().to_string();
    let mut l = vec![format!("Part      {}", s("who"))];
    for (k, t) in [("site", "Source"), ("mat", "Material"), ("part", "From"), ("tags", "Tags")] {
        if !v[k].is_null() {
            l.push(format!("{t:<9} {}", s(k)));
        }
    }
    l.push(format!("Position  {} normal {}", v["at"], v["normal"]));
    if let Some(m) = v["made"].as_object() {
        l.push(format!("Made with {}", crate::script::inline(&json!(m), 200)));
    }
    for r in v["relations"].as_array().into_iter().flatten().take(6) {
        let from: Vec<&str> = r["sources"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        l.push(format!("{:<9} {}", "Relation", if from.is_empty() { s2(r) } else { format!("{} · follows {}", s2(r), from.join(", ")) }));
    }
    if let Some(m) = v["editable"].as_object().filter(|m| !m.is_empty()) {
        l.push(format!("Editable  {}", m.iter().take(8).map(|(k, d)| format!("{k}={}{}", d["value"], if d["min"].is_null() { String::new() } else { format!(" ({}…{})", d["min"], d["max"]) })).collect::<Vec<_>>().join(", ")));
    }
    l.join("\n")
}

fn tune(script: &str, sets: &[String]) -> Result<String, ApiError> {
    let usage = || ApiError::bad_args("Usage: livwerk tune <script> name=value [name=value]");
    if sets.is_empty() { return Err(usage()); }
    let mut code = std::fs::read_to_string(script).map_err(|e| ApiError::new("io", format!("Cannot read {script}: {e}")))?;
    let mut done = Vec::new();
    for s in sets {
        let (k, v) = s.split_once('=').ok_or_else(usage)?;
        let to = match v { "true" => json!(true), "false" => json!(false), v => v.parse::<f64>().ok().filter(|x| x.is_finite()).map_or_else(|| json!(v), |x| json!(x)) };
        code = crate::rewrite::set(&code, k, &to).or_else(|| (!to.is_string()).then(|| crate::rewrite::set(&code, k, &json!(v))).flatten())
            .ok_or_else(|| ApiError::not_found(format!("No default value for {k} in {script}. Name the file that defines it, with a literal value in params or tune")))?;
        done.push(k);
    }
    std::fs::write(script, code).map_err(|e| ApiError::new("io", format!("Cannot write {script}: {e}")))?;
    Ok(format!("Updated {} in {script}", done.join(", ")))
}

struct Look {
    src: String,
    vars: serde_json::Map<String, Value>,
    draft: bool,
    mark: String,
    rays: Vec<Value>,
    cols: usize,
}

fn aim(args: &[String], o: &Opts) -> Result<Look, ApiError> {
    let usage = || ApiError::bad_args("Usage: livwerk pick <image.png> x y, or livwerk pick <image.png> --rect x0,y0,x1,y1");
    let [pic, at @ ..] = args else { return Err(usage()) };
    let told = crate::imprint::get(Path::new(pic))?;
    let cell = |x: f32, y: f32| told["cells"].as_array().into_iter().flatten().find(|c| { let r = |i: usize| c["rect"][i].as_f64().unwrap_or(0.0) as f32; x >= r(0) && y >= r(1) && x < r(0) + r(2) && y < r(1) + r(3) }).cloned();
    let ray = |x: f32, y: f32| cell(x, y).map(|c| {
        let r = |i: usize| c["rect"][i].as_f64().unwrap_or(1.0) as f32;
        let (o, d) = crate::imprint::ray(&c["lens"], (x + 0.5 - r(0)) / r(2), (y + 0.5 - r(1)) / r(3));
        json!([o, d].concat())
    });
    let nums = |s: &str| s.split([',', ' ', 'x']).filter(|x| !x.is_empty()).map(|x| x.trim().parse::<f32>().ok()).collect::<Option<Vec<f32>>>();
    let (rays, cols) = match &o.rect {
        Some(r) => {
            let q = nums(r).filter(|q| q.len() == 4 && q[2] > q[0] && q[3] > q[1]).ok_or_else(usage)?;
            let n = 40;
            ((0..n * n).map(|i| ray(q[0] + (q[2] - q[0]) * (i % n) as f32 / (n - 1) as f32, q[1] + (q[3] - q[1]) * (i / n) as f32 / (n - 1) as f32).unwrap_or(Value::Null)).collect::<Vec<_>>(), n)
        }
        None => {
            let q = nums(&at.join(" ")).filter(|q| q.len() == 2).ok_or_else(usage)?;
            (vec![ray(q[0], q[1]).ok_or_else(|| ApiError::bad_args("This pixel is outside every view in the image. Gaps, captions and issue close-ups cannot be picked"))?], 0)
        }
    };
    Ok(Look { src: told["src"].as_str().unwrap_or_default().into(), vars: told["vars"].as_object().cloned().unwrap_or_default(), draft: told["draft"] == true, mark: told["mark"].as_str().unwrap_or_default().into(), rays: rays.into_iter().filter(|r| !r.is_null()).collect(), cols })
}

fn build(mut core: Core, src: &str, keep: bool) -> Result<(Rc<RefCell<Core>>, engine_jshost::Js), ApiError> {
    core.libs.around(Path::new(src));
    core.libs.fence();
    core.quiet = true;
    core.keep = crate::keep::dir_default().filter(|_| keep).and_then(crate::keep::Keep::open);
    crate::keep::share(core.keep.is_some());
    let core = Rc::new(RefCell::new(core));
    let mut js = env(core.clone()).map_err(|e| ApiError::new("script", e))?;
    run_src(&mut js, &core, src).map_err(|e| crate::runout::told(&core.borrow(), &e))?;
    Ok((core, js))
}

fn ask(js: &mut engine_jshost::Js, words: &str) -> Result<Value, ApiError> {
    let s = js.action("lookUp", words).map_err(|e| ApiError::new("script", e.lines().next().unwrap_or_default().to_string()))?;
    serde_json::from_str(&s).map_err(|e| ApiError::new("script", e.to_string()))
}

fn sourced(v: &mut Value, core: &Core) {
    if let Value::Array(l) = v {
        return l.iter_mut().for_each(|x| sourced(x, core));
    }
    let Some((tail, at)) = v["site"].as_str().and_then(|s| Some(s.split_at(s.rmatch_indices(':').nth(1)?.0))) else { return };
    let here = std::env::current_dir().unwrap_or_default();
    if let Some(p) = core.libs.sources.keys().find(|p| p.ends_with(tail)) {
        let full = std::path::absolute(p).unwrap_or_else(|_| p.clone());
        v["site"] = json!(format!("{}{at}", full.strip_prefix(&here).unwrap_or(&full).display().to_string().replace('\\', "/")));
    }
}

fn pick(mut core: Core, args: &[String], o: &Opts, keep: bool) -> Result<(String, i32), ApiError> {
    let look = aim(args, o)?;
    (core.vars, core.draft) = (look.vars.clone(), look.draft);
    (core.asked["render"], core.asked["plain"]) = (json!(false), json!(true));
    let json = core.json;
    let (core, mut js) = build(core, &look.src, keep)?;
    let mut v = ask(&mut js, &json!([look.rays, look.cols > 0]).to_string())?;
    sourced(&mut v, &core.borrow());
    let stale = format!("{:x}", core.borrow().libs.mark()) != look.mark;
    if json {
        return Ok((v.to_string(), 0));
    }
    let mut out = match v.as_array() {
        Some(l) if look.cols > 0 => l.iter().map(|x| format!("{:>3.0}%  {}  {}", x["share"].as_f64().unwrap_or(0.0) * 100.0, x["who"].as_str().unwrap_or_default(), x["site"].as_str().unwrap_or_default())).collect::<Vec<_>>().join("\n"),
        _ if v.is_null() => "Background: no part at this pixel".into(),
        _ => shown(&v),
    };
    if stale {
        out.push_str("\nThe source changed after this image was made, so the match may be off. Take a new image");
    }
    Ok((out, 0))
}

pub fn run(mut core: Core, rest: &[String], o: &Opts, out: Option<String>, keep: bool, extra: &[&dyn Plugin]) -> Result<i32, ApiError> {
    let what = rest[0].as_str();
    if what == "context" {
        let plain = rest.get(1).is_some_and(|x| x == "baseline");
        let (s, bad) = crate::context::table(&core.reg, plain)?;
        tell!("{}", s.trim_end());
        return Ok(if bad { 3 } else { 0 });
    }
    if what == "pick" {
        let (s, code) = pick(core, &rest[1..], o, keep)?;
        tell!("{s}");
        return Ok(code);
    }
    let start = crate::pkgs::start(rest.get(1).map(String::as_str))?;
    core.project = crate::pkgs::told(&start.forge);
    let src = start.script;
    if what == "tune" {
        tell!("{}", tune(&src, &rest[2..])?);
        return Ok(0);
    }
    core.asked["render"] = json!(false);
    let json = core.json;
    match what {
        "report" => {
            let (core, mut js) = build(core, &src, keep)?;
            let report = crate::talk::query(&mut js, &core, "JSON.stringify(scene.report())").map_err(|e| ApiError::new("script", e))?;
            let v: Value = serde_json::from_str(&report).map_err(|e| ApiError::new("script", e.to_string()))?;
            tell!("{}", if json { v.to_string() } else { lines(&v) });
            Ok(0)
        }
        "diff" => {
            let (core, _js) = build(core, &src, keep)?;
            let step = crate::talk::noted(&core.borrow(), &src, true);
            let want = rest.get(2).map_or("", String::as_str);
            let (s, code) = crate::changes::diff(&core.borrow(), &src, want, out.as_deref(), &o.allow, extra)?;
            tell!("Step {step}. {s}");
            Ok(code)
        }
        "world" => {
            let dir = std::path::absolute(out.as_deref().unwrap_or("world")).map_err(|e| ApiError::new("io", e.to_string()))?;
            tell!("{}", crate::world::run(core, &dir, &o.world, &|c| build(c, &src, keep))?);
            Ok(0)
        }
        "export" => {
            let t = crate::hand_off::named(&o.target)?;
            core.asked["apart"] = json!(t.apart);
            let (core, _js) = build(core, &src, keep)?;
            let script = Path::new(&src);
            let own = script.file_name().and_then(|n| n.to_str()).and_then(|n| n.split('.').next()).unwrap_or("model");
            let stem = if own == "main" { script.parent().and_then(Path::file_name).and_then(|n| n.to_str()).unwrap_or("model") } else { own };
            let dir = out.map_or_else(|| script.with_file_name("export"), Into::into);
            let l = crate::hand_off::write(&mut core.borrow_mut(), t, &dir, stem)?;
            tell!("{}", l.join("\n"));
            Ok(0)
        }
        _ => {
            let Some(who) = rest.get(2) else { return Err(ApiError::bad_args("Usage: livwerk extract <script> <part> --name <name> --out parts/")) };
            let to = Path::new(out.as_deref().unwrap_or("parts"));
            let suffix = if out.as_deref().is_some_and(|p| p.ends_with(".forge.js")) { ".forge.js" } else { ".livwerk.js" };
            let file = out.as_deref().and_then(|p| p.strip_suffix(suffix)).and_then(|p| Path::new(p).file_name()?.to_str().map(str::to_string)).filter(|_| !to.is_dir());
            let (dir, name) = match file { Some(f) => (to.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new(".")), f), None => (to, o.name.clone()) };
            let s = crate::extract::part(core, &src, who, &name, dir, if to.is_dir() { ".livwerk.js" } else { suffix }, keep)?;
            tell!("{s}");
            Ok(0)
        }
    }
}
