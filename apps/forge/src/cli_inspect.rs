use super::fail;
use crate::env::env;
use crate::script::{Core, run_src};
use crate::talk::{Sight, differ, noted, picture, placed, question};
use crate::voice::tell;
use engine_api::{ApiError, json};
use std::cell::RefCell;
use std::rc::Rc;

pub(super) fn single(args: &[String]) -> Result<bool, ApiError> {
    let flag = |a: &String| matches!(a.split('=').next(), Some("--preview" | "--pick"));
    if !args.iter().any(flag) { return Ok(false); }
    let mut it = args.iter().map(String::as_str);
    let bad = || ApiError::bad_args("Usage: livwerk inspect model.livwerk.js [--preview image.png] [--pick X,Y]… [--views iso,front] [--cell 1024]. --pick takes one view");
    let mut seen = std::collections::BTreeSet::new();
    while let Some(a) = it.next() {
        if !a.starts_with("--") { continue; }
        match a {
            "--json" | "--quiet" | "--trace" | "--studio" | "--no-cache" | "--draft" | "--trust" => continue,
            "--var" | "--parts" | "--assets" | "--detail" | "--budget" => {}
            "--pick" => {}
            "--preview" | "--views" | "--cell" if seen.insert(a) => {}
            _ => return Err(bad()),
        }
        let v = it.next().filter(|v| !v.trim().is_empty() && !v.starts_with("--")).ok_or_else(bad)?;
    }
    Ok(true)
}

pub(super) fn query(rest: &mut Vec<String>, opts: &crate::runout::Opts) -> Result<(String, Option<String>), ApiError> {
    let bad = || ApiError::bad_args("--preview and --pick require inspect with a single trusted JS/TS script");
    let [op, src, flags @ ..] = rest.as_slice() else { return Err(bad()) };
    if op != "inspect" || !(src.ends_with(".js") || src.ends_with(".ts")) { return Err(bad()); }
    let cell = opts.cell;
    if !(32..=2048).contains(&cell) { return Err(ApiError::bad_args("--cell must be 32…2048")); }
    let views = if opts.views.is_empty() { vec!["iso".to_string()] } else { opts.views.clone() };
    for v in &views { crate::cam::named(v, [0.0; 3], [1.0; 3], 1.0)?; }
    let mut path = None;
    let mut pixels = Vec::new();
    for pair in flags.chunks(2) {
        let [key, v] = pair else { return Err(bad()) };
        match key.as_str() {
            "--preview" if v.to_ascii_lowercase().ends_with(".png") => path = Some(v.as_str()),
            "--pick" => {
                let err = || ApiError::bad_args(format!("--pick X,Y requires integer coordinates from the top left in 0…{}", cell - 1));
                let (x, y) = v.split_once(',').ok_or_else(err)?;
                let coord = |s: &str| s.trim().parse::<u32>().ok().filter(|n| *n < cell).ok_or_else(err);
                if pixels.len() >= 32 { return Err(ApiError::bad_args("Specify --pick at most 32 times")); }
                pixels.push([coord(x)?, coord(y)?]);
            }
            _ => return Err(bad()),
        }
    }
    if path.is_none() && pixels.is_empty() || !pixels.is_empty() && views.len() > 1 { return Err(bad()); }
    let made = (crate::talk::preview(&views, cell, path, &pixels), path.map(String::from));
    rest.truncate(2);
    Ok(made)
}

pub(super) fn unsaved(core: &Core, res: Result<(), String>, t0: std::time::Instant, src: &str) -> i32 {
    if let Some(k) = &core.keep {
        k.tidy(core.started);
    }
    let (objects, secs) = (core.ctx.get::<crate::stage::Stage>().objs.len(), t0.elapsed().as_secs_f64());
    let error = res.err().map(|e| crate::runout::told(core, &e));
    let code = if error.is_some() { 1 } else if core.failed_checks > 0 { 3 } else { 0 };
    if core.json {
        let error = error.map_or(json!(null), |e| json!({"code": e.code, "msg": e.msg, "hint": e.hint}));
        let report = json!({"ok": code == 0, "error": error, "objects": objects, "ms": (secs * 1000.0).round(), "warnings": core.warnings});
        tell!("{}", crate::outro::digest(core, &report, None, code));
        return code;
    }
    if let Some(e) = error {
        return fail(&e, false);
    }
    placed(core);
    if !core.terse {
        let head = if code == 3 { crate::outro::failed(core.failed_checks) } else { "OK".into() };
        tell!("{head} · {} · {secs:.1} s · not saved (no --out)\nIssues: livwerk ask {src}", crate::outro::objects(objects));
    }
    code
}

pub(super) fn dispatch(core: Rc<RefCell<Core>>, src: &str, rest: &[String], out_path: Option<String>, sight: &Sight,
    preview: Option<String>, extra: &[&dyn engine_api::Plugin]) -> i32 {
    let what = rest[0].as_str();
    let as_json = core.borrow().json;
    core.borrow_mut().quiet = true;
    if what == "warm" {
        return env(core.clone()).and_then(|mut js| run_src(&mut js, &core, src)).map_or(1, |_| 0);
    }
    let single = preview.is_some();
    let words = match preview {
        Some(words) => words,
        None if what == "ask" => question(&rest[2..]),
        None => picture(rest.get(2), out_path.as_deref().unwrap_or("inspect.png"), sight),
    };
    let mut built = false;
    let got = env(core.clone()).and_then(|mut js| {
        crate::gather::run(&mut js, &core, src, extra)?;
        built = true;
        if single { js.action("preview", &words) } else { crate::talk::query(&mut js, &core, &words) }
    });
    let step = noted(&core.borrow(), src, built);
    let got = match (&sight.diff, got) {
        (Some(n), Ok(_)) => differ(&core.borrow(), src, n, out_path.as_deref().unwrap_or("inspect.png"), extra).map_err(|e| e.msg),
        (_, g) => g,
    };
    match got {
        Ok(v) => {
            tell!("{}", v.replacen('{', &format!("{{\"step\":{step},"), if what == "ask" || single { 0 } else { 1 }));
            placed(&core.borrow());
            crate::imprint::stamp(&core.borrow(), src, &core.borrow().pics);
            if what == "ask" && v.contains("\"Intersection\"") {
                crate::voice::err(crate::outro::JOINED);
            }
            if let Some(k) = &core.borrow().keep {
                crate::book::close(k, src);
            }
            0
        }
        Err(e) => {
            let e = crate::runout::told(&core.borrow(), &e);
            fail(&if built { e.hint("See livwerk help scene") } else { e }, as_json)
        }
    }
}
