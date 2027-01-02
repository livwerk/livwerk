use crate::env::env;
use crate::runout::said;
use crate::script::{Core, run_src};
use engine_api::{ApiError, Plugin, json};
use engine_jshost::Js;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

const MOST: usize = 10;
const TRIES: usize = 12;

#[derive(Default)]
struct Stubs {
    names: Vec<String>,
    methods: Vec<String>,
}

pub fn run(js: &mut Js, core: &Rc<RefCell<Core>>, src: &str, extra: &[&dyn Plugin]) -> Result<(), String> {
    let done = run_src(js, core, src);
    if let Err(e) = &done {
        let told = every(&core.borrow(), src, e, extra);
        core.borrow_mut().told = told;
    }
    done
}

fn every(now: &Core, src: &str, first: &str, extra: &[&dyn Plugin]) -> Option<ApiError> {
    let caught = now.libs.sources.keys().any(|p| std::fs::read_to_string(p).is_ok_and(|s| s.contains("catch")));
    if let Some(e) = first.strip_prefix("SyntaxError: ").filter(|e| !e.contains("livwerk'")) {
        let row = first.rsplit_once(" line ")?.1.trim_end_matches(')').parse::<usize>().ok()?;
        let path = first.rsplit_once("\n(at ")?.1.rsplit_once(" line ")?.0;
        let text = std::fs::read_to_string(path).ok()?;
        let (name, code) = (path.rsplit(['/', '\\']).next()?, text.lines().nth(row.checked_sub(1)?)?.trim());
        return Some(ApiError::new("script_error", format!("{name} line {row}: {}\n  {code}", e.lines().next()?)).hint("The script does not parse: look for a missing bracket, quote or comma here or just above"));
    }
    if src == "-" || caught || !now.libs.missing.is_empty() || said(now, first).1.is_none() {
        return None;
    }
    let (t0, mut stubs, mut named, mut found, mut left) = (Instant::now(), Stubs::default(), Vec::new(), Vec::new(), first.to_string());
    for _ in 0..TRIES {
        let fresh = name(now, &left, &mut stubs);
        let stop = fresh.is_none() && !(named.is_empty() && found.is_empty()) || t0.elapsed().as_secs() >= 5;
        named.extend(fresh);
        if stop {
            break;
        }
        let (l, end) = pass(now, src, &stubs, extra);
        found = l;
        match end {
            Some(e) => left = e,
            None => break,
        }
    }
    let mut all: Vec<(u32, String)> = named.into_iter().chain(found).map(|(e, at)| {
        let (file, row) = at.as_deref().and_then(|a| a.rsplit_once(" line ")).unwrap_or(("", "0"));
        let own = std::path::Path::new(src).file_name().is_some_and(|n| n.to_string_lossy() == file);
        let hint = if e.hint.is_empty() || e.hint.starts_with("See livwerk help") { String::new() } else { format!(". {}", e.hint) };
        (row.parse().unwrap_or(0), format!("{}line {row}: {}{hint}", if own { String::new() } else { format!("{file} ") }, e.msg))
    }).collect();
    all.sort();
    let bare = |s: &str| s.split_once(": ").map_or(s, |x| x.1).split('“').map(|x| x.split_once('”').map_or(x, |y| y.1)).collect::<String>();
    let mut once: Vec<(u32, String, Vec<u32>)> = Vec::new();
    for (row, text) in all {
        match once.iter_mut().find(|x| bare(&x.1) == bare(&text)) {
            Some(x) => if row != x.0 && !x.2.contains(&row) { x.2.push(row) },
            None => once.push((row, text, Vec::new())),
        }
    }
    let all: Vec<String> = once.into_iter().map(|(_, t, more)| if more.is_empty() { t } else { format!("{t}. Also on line {}", more.iter().map(u32::to_string).collect::<Vec<_>>().join(", ")) }).collect();
    let more = all.len().saturating_sub(MOST);
    let rows: Vec<String> = all.iter().take(MOST).cloned().collect();
    match all.len() {
        0 => None,
        1 => Some(ApiError::new("script_error", rows[0].clone())),
        n => Some(ApiError::new("script_error", format!("{n} problems\n{}{}", rows.join("\n"), if more > 0 { format!("\n… and {more} more") } else { String::new() }))),
    }
}

type Told = (ApiError, Option<String>);

fn pass(now: &Core, src: &str, stubs: &Stubs, extra: &[&dyn Plugin]) -> (Vec<Told>, Option<String>) {
    let (reg, ctx) = crate::boot_with(extra);
    let mut core = Core::new(reg, ctx);
    (core.quiet, core.capture, core.bare, core.vars, core.draft, core.libs, core.project) = (true, Some(Vec::new()), true, now.vars.clone(), true, now.libs.clone(), now.project.clone());
    core.keep = crate::keep::dir_default().filter(|_| now.keep.is_some()).and_then(crate::keep::Keep::open);
    (core.asked["render"], core.asked["plain"]) = (json!(false), json!(true));
    core.asked["gather"] = json!({"names": stubs.names, "methods": stubs.methods});
    let core = Rc::new(RefCell::new(core));
    let mut js = match env(core.clone()) {
        Ok(js) => js,
        Err(e) => return (Vec::new(), Some(e)),
    };
    let end = run_src(&mut js, &core, src).err();
    let l: Vec<String> = js.action("gathered", "").ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    (l.iter().map(|e| said(&core.borrow(), e)).filter(|x| x.1.is_some()).collect(), end)
}

fn name(now: &Core, text: &str, stubs: &mut Stubs) -> Option<Told> {
    let head = text.lines().next()?;
    let own = now.libs.sources.keys().filter_map(|p| std::fs::read_to_string(p).ok()).flat_map(|s| {
        let l: Vec<String> = s.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|w| !w.is_empty()).map(String::from).collect();
        l.windows(2).filter(|w| matches!(w[0].as_str(), "const" | "let" | "function")).map(|w| w[1].clone()).collect::<Vec<_>>()
    }).collect::<Vec<_>>();
    let near = |n: &str, method: bool| crate::types::closest(n, own.iter().cloned()).into_iter().find(|x| x.starts_with('.') == method).map_or(String::new(), |x| format!(". Did you mean {x}?"));
    let knows = |n: &str| crate::types::signatures_for(&now.reg, &[n]).is_ok();
    let (list, word, msg) = if let Some((_, rest)) = head.split_once("'livwerk' does not provide an export named '") {
        let n = rest.trim_end_matches('\'');
        (&mut stubs.names, n, if n == "default" { "import by name: import { box } from \"livwerk\"".into() } else { format!("\"livwerk\" has no {n}{}", near(n, false)) })
    } else if let Some((lead, rest)) = head.split_once(" is not defined") {
        let n = lead.rsplit(' ').next()?;
        (&mut stubs.names, n, if rest.is_empty() { format!("{n} is not defined{}", near(n, false)) } else { format!("{n} is not defined{rest}") })
    } else if let Some((on, n)) = head.strip_suffix(" is not a function").and_then(|x| x.rsplit_once('.')) {
        let (on, dot) = (on.trim_start_matches("TypeError: "), format!(".{n}"));
        let why = if knows(&dot) { format!("{on} is not one piece, so .{n} does not work on it. Call it on each piece, or group them first") } else {
            let like = near(&dot, true);
            format!("there is no .{n}{}", if like.is_empty() { ". Placing: .on .under .against .beside .inside .hang .at .center; all others: help placement".into() } else { like })
        };
        (&mut stubs.methods, n, why)
    } else {
        return None;
    };
    if list.iter().any(|x| x == word) {
        return None;
    }
    list.push(word.into());
    let (_, at) = said(now, text);
    Some((ApiError::new("script_error", msg), at))
}
