use crate::env::env;
use crate::script::{Core, run_src};
use crate::talk::{Sight, noted, placed};
#[path = "cli_inspect.rs"]
mod inspection;
use crate::voice::{cry, tell};
use engine_api::{ApiError, Command, Value, json};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

pub fn kv_args(c: Option<&Command>, items: &[String]) -> Result<Value, ApiError> {
    if items.len() == 1 && items[0].trim_start().starts_with('{') {
        return serde_json::from_str(&items[0]).map_err(|e| ApiError::bad_args(format!("Invalid JSON argument: {e}")));
    }
    let mut m = serde_json::Map::new();
    for it in items {
        let Some((k, v)) = it.split_once('=') else {
            return Err(ApiError::bad_args(format!("Expected key=value, got {it}")).hint("livwerk help cli"));
        };
        if let Some(k) = k.strip_suffix(':') {
            m.insert(k.to_string(), serde_json::from_str(v).map_err(|e| ApiError::bad_args(format!("Invalid JSON value for {k}: {e}")))?);
            continue;
        }
        let ty = c.and_then(|c| c.params.iter().find(|p| p.name == k)).map(|p| p.ty).unwrap_or("");
        let parsed: Option<Value> = serde_json::from_str(v).ok();
        let val = if v.starts_with('=') || (ty == "string" && !v.starts_with('"')) {
            Value::String(v.to_string())
        } else if let Some(p) = parsed {
            p
        } else if ty.ends_with("[]") || (ty.contains('[') && v.contains(',')) {
            Value::Array(v.split(',').map(|x| serde_json::from_str(x.trim()).unwrap_or_else(|_| Value::String(x.trim().to_string()))).collect())
        } else {
            Value::String(v.to_string())
        };
        m.insert(k.to_string(), val);
    }
    Ok(Value::Object(m))
}

fn fail(e: &ApiError, as_json: bool) -> i32 {
    if as_json {
        tell!("{}", json!({"err": e.to_json()}));
    } else {
        cry!("Error: {}", serde_json::to_string_pretty(&e.to_json()).unwrap_or_default());
    }
    if e.code == "check_failed" { 3 } else { 1 }
}

pub fn main(argv: Vec<String>) -> i32 {
    main_with(argv, &[])
}

pub fn main_with(argv: Vec<String>, extra: &[&dyn engine_api::Plugin]) -> i32 {
    if let Some(code) = crate::mcp::early(&argv, extra) { return code; }
    crate::surface::QUICK.store(0, std::sync::atomic::Ordering::Relaxed);
    let as_json = argv.iter().any(|a| a == "--json");
    if let Some(result) = crate::describe::cards::early(&argv) {
        return match result { Ok(s) => { tell!("{s}"); 0 }, Err(e) => fail(&e, as_json) };
    }
    let attached = match crate::describe::cards::attachment(&argv, extra) {
        Ok(card) => card,
        Err(e) => return fail(&e, as_json),
    };
    if argv.first().is_some_and(|a| a == "version" || a == "--version") {
        tell!("{}", crate::version::line(as_json));
        return 0;
    }
    if argv.first().is_some_and(|a| a == "--resident") {
        return crate::live::serve(argv.get(1).map_or("", |s| s.as_str()), extra);
    }
    if argv.first().is_some_and(|a| a == "stop") {
        tell!("Stopped {} resident livwerk instances", crate::live::stop());
        return 0;
    }
    if argv.iter().any(|a| a == "--live") {
        let rest: Vec<String> = argv.iter().filter(|a| *a != "--live").cloned().collect();
        return crate::live::send(&rest).unwrap_or_else(|| main_with(rest, extra));
    }
    let mut argv = argv;
    let extra_flags = match crate::more::flags(&mut argv) {
        Ok(o) => o,
        Err(e) => return fail(&e, as_json),
    };
    crate::fence::lower();
    crate::studio::set(argv.iter().any(|a| a == "--studio"));
    let (reg, ctx) = crate::boot_with(extra);
    let mut core = Core::new(reg, ctx);
    core.json = as_json;
    core.quiet = argv.iter().any(|a| a == "--quiet");
    let mut opts = crate::more::tier(&mut core, &extra_flags);
    let single = match inspection::single(&argv) {
        Ok(v) => v,
        Err(e) => return fail(&e, as_json),
    };
    if single { opts.cell = 1024; }
    let mut rest: Vec<String> = Vec::new();
    let mut out_path: Option<String> = None;
    let mut keep = true;
    let mut sight = Sight { shots: extra_flags.shots.clone(), most: extra_flags.most, ..Default::default() };
    let mut fit = crate::fit::Opts { shots: Vec::new(), secs: 90.0, keep: false, libs: Default::default() };
    let mut it = argv.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--json" | "--quiet" | "--studio" => {}
            "--trust" => core.libs.trust = true,
            "--accept" => core.accept = true,
            "--no-sheet" => opts.sheet = false,
            "--plan-tune" => opts.plan_tune = true,
            "--no-cache" => keep = false,
            "--no-check" => opts.check = false,
            "--draft" => core.draft = true,
            "--only" => core.only = it.next().map(|v| v.split([',', ',']).filter_map(|x| x.trim().parse().ok()).collect()),
            "--parts" => core.libs.parts.extend(it.next().map(Into::into)),
            "--assets" => core.libs.assets.extend(it.next().map(Into::into)),
            "--keep" => fit.keep = true,
            "--ref" => fit.shots.push(crate::fit::Shot { photo: it.next().unwrap_or_default(), ..Default::default() }),
            "--secs" => fit.secs = it.next().and_then(|v| v.parse().ok()).unwrap_or(90.0),
            "--view" => {
                let v = it.next().and_then(|v| v.strip_prefix("az").and_then(|x| x.split_once("el")).and_then(|(a, e)| Some((a.parse().ok()?, e.parse().ok()?))));
                if let Some(s) = fit.shots.last_mut() {
                    s.view = v;
                }
            }
            "--patch" => {
                let l: Vec<[f32; 2]> = it.next().unwrap_or_default().split_whitespace().filter_map(|p| p.split_once(',').and_then(|(x, y)| Some([x.parse().ok()?, y.parse().ok()?]))).collect();
                match (fit.shots.last_mut(), <[[f32; 2]; 4]>::try_from(l)) {
                    (Some(s), Ok(c)) => s.corner = Some(c),
                    _ => return fail(&ApiError::bad_args("After --ref specify corners clockwise from top left: --patch \"x,y x,y x,y x,y\""), as_json),
                }
            }
            "--size" => {
                let v = it.next().and_then(|v| v.split_once([',', '×', 'x']).and_then(|(a, b)| Some([a.trim().parse().ok()?, b.trim().parse().ok()?])));
                match (fit.shots.last_mut(), v) {
                    (Some(s), Some(v)) => s.size = v,
                    _ => return fail(&ApiError::bad_args("After --patch specify physical dimensions: --size width,height (meters)"), as_json),
                }
            }
            "--outline" => {
                let l = it.next().unwrap_or_default().split_whitespace().filter_map(|p| p.split_once(',').and_then(|(x, y)| Some([x.parse().ok()?, y.parse().ok()?]))).collect();
                if let Some(s) = fit.shots.last_mut() {
                    s.outline = l;
                }
            }
            "--show" => sight.show = it.next().unwrap_or_default(),
            "--from" => sight.from = it.next().unwrap_or_default(),
            "--section" => {
                sight.cut = it.next().unwrap_or_default();
                if sight.show.is_empty() {
                    sight.show = "section,persp".into();
                }
            }
            "--diff" => sight.diff = it.next(),
            "--views" => opts.views = it.next().unwrap_or_default().split(',').map(|v| v.trim().to_string()).filter(|v| !v.is_empty()).collect(),
            "--cell" => match it.next().and_then(|v| v.parse::<u32>().ok()) {
                Some(n) => opts.cell = n,
                None => return fail(&ApiError::bad_args("--cell requires the cell size in pixels"), as_json),
            },
            "--budget" => match crate::budget::Want::read(&json!(it.next().unwrap_or_default())) {
                Ok(w) => core.asked["budget"] = w.plain(),
                Err(e) => return fail(&e.hint("Use --budget mobile-web (web, pc) or --budget tris=50000,draws=60,tex=64MB,file=8MB"), as_json),
            },
            "--detail" => core.asked["detail"] = it.next().map_or(Value::Null, |v| v.parse::<f64>().map_or_else(|_| json!(v), |x| json!(x))),
            "--render" => core.asked["render"] = it.next().map_or(Value::Null, |v| if v == "none" { json!(false) } else { json!(v) }),
            "--fmesh" => opts.fmesh = true,
            "--out" => out_path = it.next(),
            "--var" => {
                let kv = it.next().unwrap_or_default();
                let Some((k, v)) = kv.split_once('=') else { return fail(&ApiError::bad_args(format!("Expected --var name=value, got {kv}")), as_json) };
                let val = v.trim().parse::<f64>().ok().filter(|x| x.is_finite()).map_or_else(|| json!(v), |x| json!(x));
                core.vars.insert(k.to_string(), val);
            }
            _ => rest.push(a),
        }
    }
    sight.cell = opts.cell;
    let preview = if single {
        match inspection::query(&mut rest, &opts) {
            Ok((words, path)) => {
                core.libs.outs.extend(path.and_then(|p| std::path::absolute(p).ok()));
                Some(words)
            }
            Err(e) => return fail(&e, as_json),
        }
    } else { None };
    if let Err(e) = crate::pkg::project(&mut rest, &mut out_path, &mut fit, &mut core.libs) {
        return fail(&ApiError::not_found(e), as_json);
    }
    let place = out_path.as_deref().or(match rest.first().map(String::as_str) { Some("fit") => Some("fit"), Some("vary") => Some("vary"), Some("inspect") => Some("inspect.png"), _ => None });
    core.libs.outs.extend(place.and_then(|p| std::path::absolute(p).ok()));
    let t0 = Instant::now();
    crate::voice::lap("startup");
    match rest.first().map(String::as_str) {
        None => {
            tell!("{}", crate::help::BRIEF.trim_end());
            0
        }
        Some("help") => match crate::help::help(&core.reg, &rest[1..].iter().map(String::as_str).collect::<Vec<_>>()) {
            Ok(s) => {
                tell!("{}", s.trim_end());
                0
            }
            Err(e) => fail(&e, as_json),
        },
        Some("types") => {
            let text = crate::types::dts(&core.reg);
            match out_path {
                Some(p) => match std::fs::write(&p, text) {
                    Ok(()) => {
                        tell!("Type declarations → {p}");
                        0
                    }
                    Err(e) => fail(&ApiError::new("io", format!("Cannot write {p}: {e}")), as_json),
                },
                None => {
                    tell!("{}", text.trim_end());
                    0
                }
            }
        }
        Some("call") => {
            let Some(name) = rest.get(1) else { return fail(&ApiError::bad_args("call requires a command name").hint("livwerk help"), as_json) };
            let args = match kv_args(crate::studio::info(&core.reg, name), &rest[2..]) {
                Ok(a) => a,
                Err(e) => return fail(&e, as_json),
            };
            match core.call(name, &args) {
                Ok(_) => if core.failed_checks > 0 { 3 } else { 0 },
                Err(e) => fail(&e, as_json),
            }
        }
        Some("serve") | Some("mcp") => {
            let core = Rc::new(RefCell::new(core));
            let res = if rest[0] == "mcp" { crate::serve::mcp(core) } else { crate::serve::serve(core) };
            match res {
                Ok(()) => 0,
                Err(e) => fail(&ApiError::new("script_error", e), as_json),
            }
        }
        Some("fit") => {
            let start = crate::pkgs::start(rest.get(1).map(String::as_str)).ok().map(|s| s.script);
            let (Some(src), false) = (&start, fit.shots.is_empty()) else { return fail(&ApiError::bad_args("Usage: livwerk fit <script> --ref <photo> --out <directory>").hint("Mark adjustable numbers with tune(\"name\", { value, min, max }) in the script"), as_json) };
            let dir = out_path.unwrap_or_else(|| "fit".into());
            core.libs.around(std::path::Path::new(src));
            fit.libs = core.libs.clone();
            match crate::fit::fit(src, &fit, std::path::Path::new(&dir)) {
                Ok(v) => {
                    tell!("{v}");
                    0
                }
                Err(e) if e.starts_with("{\"") => {
                    tell!("{e}");
                    1
                }
                Err(e) => fail(&ApiError::new("fit", e), as_json),
            }
        }
        Some("vary") => {
            let Some(src) = rest.get(1).map(|a| crate::pkgs::start(Some(a)).map_or(a.clone(), |s| s.script)) else { return fail(&ApiError::bad_args("Usage: livwerk vary <script or part:name> name=value,value,value [name=value,value] --out directory"), as_json) };
            out_path.get_or_insert_with(|| "vary".into());
            let src = match crate::bale::source(&mut core.libs, src, "vary", &mut out_path) {
                Ok(s) => s,
                Err(e) => return fail(&e, as_json),
            };
            core.libs.around(std::path::Path::new(&src));
            core.libs.fence();
            let one = |v: &str| v.trim().parse::<f64>().ok().filter(|x| x.is_finite()).map_or_else(|| json!(v.trim()), |x| json!(x));
            let axes = rest[2..].iter().filter_map(|a| a.split_once('=')).map(|(k, v)| (k.trim().to_string(), v.split([',', ',']).filter(|x| !x.trim().is_empty()).map(one).collect())).collect();
            let ask = crate::vary::Ask { src: &src, libs: &core.libs, vars: &core.vars, axes, draft: core.draft, keep, cell: if opts.cell > 0 { opts.cell } else { 320 } };
            match crate::vary::vary(&ask, std::path::Path::new(out_path.as_deref().unwrap_or("vary"))) {
                Ok(s) => {
                    tell!("{s}");
                    0
                }
                Err(e) if e.starts_with("{\"") => {
                    tell!("{e}");
                    1
                }
                Err(e) => fail(&ApiError::new("vary", e), as_json),
            }
        }
        Some("pack") => {
            let Some(src) = rest.get(1).map(|a| crate::pkgs::start(Some(a)).map_or(a.clone(), |s| s.script)) else { return fail(&ApiError::bad_args("Usage: livwerk pack <script> [--out name.livwerk.zip]"), as_json) };
            let script = std::path::PathBuf::from(&src);
            core.libs.around(&script);
            (core.bare, core.quiet, core.terse, core.draft, core.inputs) = (true, true, true, true, Some(Default::default()));
            let core = Rc::new(RefCell::new(core));
            let to = out_path.map_or_else(|| script.with_file_name(format!("{}.livwerk.zip", script.file_name().and_then(|n| n.to_str()).and_then(|n| n.split('.').next()).unwrap_or("out"))), Into::into);
            let res = env(core.clone()).and_then(|mut js| run_src(&mut js, &core, &src)).and_then(|_| {
                let c = core.borrow();
                crate::bale::pack(&script, &c.libs, c.inputs.as_ref().expect("just inserted"), attached.as_deref())
            }).and_then(|(b, l)| std::fs::write(&to, &b).map(|_| (b.len(), l)).map_err(|e| format!("Cannot write {}: {e}", to.display())));
            match res {
                Ok((n, l)) => {
                    tell!("{}  {} files, {:.1} MB\n{}", to.display(), l.len(), n as f64 / 1e6, l.join("\n"));
                    core.borrow().libs.taken.unlicensed().iter().for_each(|s| tell!("{s}"));
                    0
                }
                Err(e) => fail(&ApiError::new("pack", e), as_json),
            }
        }
        Some(what) if crate::more::NAMES.contains(&what) => crate::more::run(core, &rest, &extra_flags, out_path, keep, extra).unwrap_or_else(|e| fail(&e, as_json)),
        Some("lock") => match crate::lock::redo(&rest[1..]) {
            Ok(s) => {
                tell!("{s}");
                0
            }
            Err(e) => fail(&ApiError::new("lock", e), as_json),
        },
        Some("steps") | Some("back") => {
            let src = match crate::pkgs::start(rest.get(1).map(String::as_str)) {
                Ok(s) => s.script,
                Err(e) => return fail(&e, as_json),
            };
            let got = if rest[0] == "steps" { Ok(crate::steps::shown(&src)) } else { crate::steps::back(&src, rest.get(2).map_or("", String::as_str)) };
            match got {
                Ok(s) => {
                    tell!("{s}");
                    0
                }
                Err(e) => fail(&e, as_json),
            }
        }
        Some("inspect") if rest.iter().any(|a| a == "--describe") => {
            match crate::describe::read(core, &rest[1..]) {
                Ok(card) => { tell!("{card}"); 0 }
                Err(e) => fail(&e, as_json),
            }
        }
        Some(what @ ("run" | "ask" | "inspect" | "warm")) => {
            let start = match crate::pkgs::start(rest.get(1).map(String::as_str)) {
                Ok(s) => s,
                Err(e) => return fail(&e, as_json),
            };
            if what == "run" {
                out_path = out_path.or(start.out);
                core.libs.outs.extend(out_path.as_ref().and_then(|p| std::path::absolute(p).ok()));
            }
            core.project = crate::pkgs::told(&start.forge);
            let src = start.script;
            if src.ends_with(".json") {
                return fail(&ApiError::bad_args("JSON recipes are no longer supported. Use JS or TS scripts.").hint("livwerk help script"), as_json);
            }
            let src = match crate::bale::source(&mut core.libs, src, what, &mut out_path) {
                Ok(s) => s,
                Err(e) => return fail(&e, as_json),
            };
            core.terse = crate::studio::on() && !as_json;
            if what == "run" {
                core.out = out_path.clone();
            } else {
                core.asked["render"] = json!(false);
                core.asked["plain"] = json!(what == "ask");
                let quick = match what { "ask" => 64, "inspect" if crate::live::on() => 512, _ => 0 };
                crate::surface::QUICK.store(quick, std::sync::atomic::Ordering::Relaxed);
            }
            core.libs.around(std::path::Path::new(&src));
            core.libs.fence();
            core.keep = crate::keep::dir_default().filter(|_| keep).and_then(crate::keep::Keep::open);
            crate::keep::share(core.keep.is_some());
            if let Some(k) = &core.keep {
                crate::book::open(k, &src);
            }
            let core = Rc::new(RefCell::new(core));
            if what != "run" {
                return inspection::dispatch(core, &src, &rest, out_path, &sight, preview, extra);
            }
            let look = out_path.is_some() && opts.check;
            let res = env(core.clone()).and_then(|mut js| run_src(&mut js, &core, &src).map(|_| if look { let _ = js.action("lined", ""); }));
            if let Some(dir) = &out_path {
                noted(&core.borrow(), &src, res.is_ok());
                placed(&core.borrow(), false);
                let code = crate::runout::finish(&mut core.borrow_mut(), res, std::path::Path::new(dir), &opts, t0, &src);
                if let Some(k) = &core.borrow().keep {
                    crate::book::close(k, &src);
                }
                return code;
            }
            let c = core.borrow();
            if let Some(k) = &c.keep {
                k.tidy(c.started);
            }
            match res {
                Ok(()) => {
                    placed(&c, false);
                    if !as_json && !c.terse {
                        tell!("{} objects, {:.1} s{}. Not saved (no --out). Check with livwerk ask {src}", c.ctx.get::<crate::stage::Stage>().objs.len(), t0.elapsed().as_secs_f64(), if c.failed_checks > 0 { format!(", {} failed checks", c.failed_checks) } else { String::new() });
                    }
                    if c.failed_checks > 0 { 3 } else { 0 }
                }
                Err(e) => fail(&crate::runout::told(&c, &e), as_json),
            }
        }
        Some(other) => fail(&ApiError::bad_args(format!("Unknown command: {other}")).hint("Usage: livwerk help"), as_json),
    }
}
