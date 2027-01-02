use crate::env::env;
use crate::runout::said;
use crate::script::{Core, run_src};
use engine_api::{ApiError, Plugin, Value, json};
use engine_jshost::Js;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

const MOST: usize = 10;
const TRIES: usize = 12;

type Told = (ApiError, Option<String>);

pub struct Hunt {
    from: Instant,
    most: u64,
    tries: usize,
    names: serde_json::Map<String, Value>,
    methods: serde_json::Map<String, Value>,
    named: Vec<Told>,
    found: Vec<Told>,
}

pub fn run(js: &mut Js, core: &Rc<RefCell<Core>>, src: &str, extra: &[&dyn Plugin]) -> Result<(), String> {
    let done = run_src(js, core, src);
    if let Err(first) = &done {
        let told = {
            let now = core.borrow();
            let mut hunt = (src != "-").then(|| Hunt::new(&now, first, 5000)).flatten();
            while let Some(h) = &mut hunt && h.more() {
                let (left, found) = pass(&now, src, h.ask(), extra);
                h.step(&now, left.as_deref(), found);
            }
            hunt.map_or_else(|| unread(first), |h| h.told(src))
        };
        core.borrow_mut().told = told;
    }
    done
}

fn pass(now: &Core, src: &str, ask: Value, extra: &[&dyn Plugin]) -> (Option<String>, Vec<Told>) {
    let (reg, ctx) = crate::boot_with(extra);
    let mut core = Core::new(reg, ctx);
    (core.vars, core.libs, core.project) = (now.vars.clone(), now.libs.clone(), now.project.clone());
    core.keep = crate::keep::dir_default().filter(|_| now.keep.is_some()).and_then(crate::keep::Keep::open);
    quiet(&mut core, ask);
    let core = Rc::new(RefCell::new(core));
    let mut js = match env(core.clone()) {
        Ok(js) => js,
        Err(e) => return (Some(e), Vec::new()),
    };
    let left = run_src(&mut js, &core, src).err();
    let l = js.action("gathered", "").unwrap_or_default();
    (left, found(&core.borrow(), &l))
}

pub fn quiet(core: &mut Core, ask: Value) {
    (core.quiet, core.capture, core.bare, core.draft) = (true, Some(Vec::new()), true, true);
    (core.asked["render"], core.asked["plain"], core.asked["gather"]) = (json!(false), json!(true), ask);
}

pub fn found(core: &Core, list: &str) -> Vec<Told> {
    serde_json::from_str::<Vec<String>>(list).unwrap_or_default().iter().map(|e| said(core, e)).filter(|x| x.1.is_some()).collect()
}

fn unread(first: &str) -> Option<ApiError> {
    let e = first.strip_prefix("SyntaxError: ").filter(|e| !e.contains("livwerk'"))?;
    let (path, row) = first.rsplit_once("\n(at ")?.1.trim_end_matches(')').rsplit_once(" line ")?;
    let text = std::fs::read_to_string(path).ok()?;
    let (name, code) = (path.rsplit(['/', '\\']).next()?, text.lines().nth(row.parse::<usize>().ok()?.checked_sub(1)?)?.trim());
    let hint = if e.starts_with("Identifier ") { "" } else { "The script does not parse: look for a missing bracket, quote or comma here or just above" };
    Some(ApiError::new("script_error", format!("{name} line {row}: {}\n  {code}", e.lines().next()?)).hint(hint))
}

fn first_use(now: &Core, word: &str) -> Option<String> {
    now.libs.sources.keys().find_map(|p| {
        let row = std::fs::read_to_string(p).ok()?.lines().position(|l| l.split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| w == word))?;
        Some(format!("{} line {}", p.file_name()?.to_string_lossy(), row + 1))
    })
}

fn given(s: &str) -> Vec<String> {
    let odd = |c: char| !c.is_alphanumeric() && c != '_';
    let open = |t: &str| {
        let mut deep = 0;
        t.char_indices().rev().find(|(_, c)| { deep += match c { ')' => 1, '(' => -1, _ => 0 }; deep == 0 && (*c == '(' || odd(*c)) }).map_or(0, |x| x.0)
    };
    let takes = s.match_indices("=>").map(|(i, _)| s[..i].trim_end()).map(|t| &t[open(t)..]);
    let named = [("const ", "="), ("let ", "=;"), ("function ", ")")].into_iter().flat_map(|(k, end)| s.split(k).skip(1).filter_map(move |t| t.split(|c| end.contains(c)).next()));
    takes.chain(named).flat_map(|t| t.split(odd)).filter(|w| w.starts_with(|c: char| c.is_alphabetic() || c == '_')).map(str::to_string).collect()
}

impl Hunt {
    pub fn new(now: &Core, first: &str, most: u64) -> Option<Hunt> {
        let caught = now.libs.sources.keys().any(|p| std::fs::read_to_string(p).is_ok_and(|s| s.contains("catch")));
        if caught || !now.libs.missing.is_empty() || said(now, first).1.is_none() && !first.contains(" does not provide an export named ") || unread(first).is_some() {
            return None;
        }
        let mut h = Hunt { from: Instant::now(), most, tries: 0, names: Default::default(), methods: Default::default(), named: Vec::new(), found: Vec::new() };
        h.name(now, first);
        Some(h)
    }

    fn more(&self) -> bool {
        self.tries < TRIES && self.from.elapsed().as_millis() < self.most as u128
    }

    pub fn ask(&self) -> Value {
        json!({"names": self.names, "methods": self.methods})
    }

    pub fn step(&mut self, now: &Core, left: Option<&str>, found: Vec<Told>) -> bool {
        (self.found, self.tries) = (found, self.tries + 1);
        if !left.is_some_and(|e| self.name(now, e)) {
            self.tries = TRIES;
        }
        self.more()
    }

    pub fn told(self, src: &str) -> Option<ApiError> {
        let mut all: Vec<(u32, String)> = self.named.into_iter().chain(self.found).map(|(e, at)| {
            let (file, row) = at.as_deref().and_then(|a| a.rsplit_once(" line ")).unwrap_or(("", "0"));
            let own = std::path::Path::new(src).file_name().is_some_and(|n| n.to_string_lossy() == file);
            let hint = if e.hint.is_empty() || e.hint.starts_with("See livwerk help") { String::new() } else { format!(". {}", e.hint) };
            (row.parse().unwrap_or(0), format!("{}line {row}: {}{hint}", if own { String::new() } else { format!("{file} ") }, e.msg))
        }).collect();
        all.sort();
        let bare = |s: &str| s.split_once(": ").map_or(s, |x| x.1).split('“').map(|x| x.split_once('”').map_or(x, |y| y.1)).collect::<String>();
        let plain = |s: &str| bare(s).chars().filter(|c| !matches!(c, '0'..='9' | '-' | '.')).collect::<String>();
        let mut once: Vec<(u32, String, Vec<u32>)> = Vec::new();
        for (row, text) in all {
            match once.iter_mut().find(|x| if x.0 == row { plain(&x.1) == plain(&text) } else { bare(&x.1).chars().take(200).eq(bare(&text).chars().take(200)) }) {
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

    fn name(&mut self, now: &Core, text: &str) -> bool {
        let head = text.lines().next().unwrap_or_default();
        let api: Vec<&str> = now.libs.names.split(", ").collect();
        let knows = |n: &str| crate::types::signatures_for(&now.reg, &[n]).is_ok();
        let same = |a: &str, b: &str| a.trim_end_matches('s') == b.trim_end_matches('s');
        let like = |n: &str, own: Vec<String>| {
            let near = crate::types::closest(n, own.iter().cloned()).into_iter().filter(|x| x != n && (api.contains(&x.as_str()) || own.contains(x)));
            let near: Vec<String> = near.collect();
            near.iter().find(|x| same(x, n)).cloned().or_else(|| near.into_iter().next().filter(|_| !crate::help::pages::wants(n)))
        };
        let page = |n: &str| Some(crate::help::pages::alias(n).to_string()).filter(|_| crate::help::pages::wants(n)).or_else(|| crate::help::pages::seek(n).first().map(|x| x.0.clone())).map_or(String::new(), |x| format!(". See livwerk help {x}"));
        let told = |like: &Option<String>, n: &str| like.as_ref().map_or_else(|| page(n), |x| format!(". Did you mean {x}?"));
        let (method, word, like, msg) = if let Some((_, rest)) = head.split_once("'livwerk' does not provide an export named '") {
            let n = rest.trim_end_matches('\'');
            let near = like(n, Vec::new());
            let msg = if n == "default" { "import by name: import { box } from \"livwerk\"".into() } else { format!("\"livwerk\" has no {n}{}", told(&near, n)) };
            (false, n, near, msg)
        } else if let Some((lead, rest)) = head.split_once(" is not defined") {
            let n = lead.rsplit(' ').next().unwrap_or_default();
            let near = like(n, now.libs.sources.keys().filter_map(|p| std::fs::read_to_string(p).ok()).flat_map(|s| given(&s)).collect());
            let msg = format!("{n} is not defined{}", if rest.is_empty() { told(&near, n) } else { rest.into() });
            (false, n, near, msg)
        } else if let Some((on, n)) = head.strip_suffix(" is not a function").and_then(|x| x.rsplit_once('.')) {
            let (on, dot) = (on.trim_start_matches("TypeError: "), format!(".{n}"));
            let near = crate::types::closest(&dot, std::iter::empty()).into_iter().find(|x| x.starts_with('.') && *x != dot);
            let msg = if knows(&dot) { format!("{on} is not one piece, so .{n} does not work on it. Call it on each piece, or group them first") } else {
                format!("there is no .{n}{}", near.as_ref().map_or(". Placing: .on .under .against .beside .inside .hang .at .center; all others: help placement".into(), |x| format!(". Did you mean {x}?")))
            };
            (true, n, near.map(|x| x[1..].to_string()), msg)
        } else if let Some(n) = head.strip_suffix(" is not a function").and_then(|x| x.rsplit(' ').next()).filter(|n| api.contains(n)) {
            self.named.push((ApiError::new("script_error", format!("{n} is a value, not a function{}", page(n))), said(now, text).1));
            return false;
        } else {
            return false;
        };
        let list = if method { &mut self.methods } else { &mut self.names };
        if list.contains_key(word) {
            return false;
        }
        list.insert(word.into(), json!(like));
        self.named.push((ApiError::new("script_error", msg), said(now, text).1.or_else(|| first_use(now, word))));
        true
    }
}
