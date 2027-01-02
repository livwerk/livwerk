use engine_api::{ApiError, Command, Param, Registry};

#[path = "help_find.rs"]
mod find;
#[path = "help_pages.rs"]
pub mod pages;
pub use find::page_for;
pub use pages::{PAGES, plain};

pub const TOP: u32 = 140;
pub const GUIDE: u32 = 1250;
pub const PAGE: u32 = 1500;
pub const FRONT: u32 = 450;
pub const SECTION: u32 = 520;
pub const API: u32 = 480;
const EXAMPLES: &str = include_str!("pages/examples.txt");
const NOTES: &str = include_str!("pages/commands.txt");

const _: () = {
    let mut i = 0;
    while i < PAGES.len() {
        let (all, most) = crate::context::measure(PAGES[i].1);
        assert!(all <= PAGES[i].2, "A help page is over its token budget. Shorten it or move detail one level down");
        assert!(most <= if i == 0 { GUIDE } else { SECTION }, "A help section is over its token budget. Shorten it or split it");
        i += 1;
    }
    assert!(crate::context::tokens(BRIEF) <= TOP, "The help home page is over its token budget");
};

pub const BRIEF: &str = include_str!("pages/home.txt");

fn note(key: &str) -> Option<&'static str> {
    NOTES.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix(' '))
}

pub fn title(c: &Command) -> &'static str {
    note(c.name).unwrap_or("no English description yet")
}

fn about(c: &Command, p: &Param) -> Option<&'static str> {
    note(&format!("{}.{}", c.name, p.name)).or_else(|| note(&format!("*.{}", p.name)).filter(|_| crate::studio::modelling(c)))
}

fn param(c: &Command, p: &Param, full: bool) -> String {
    let said = about(c, p);
    let set = p.default.map(str::trim).filter(|d| !d.is_empty() && d.is_ascii() && (full || d.len() <= 24)).map_or(String::new(), |d| format!(" = {d}"));
    let ty = if !full && p.ty.chars().count() > 60 { "{…}" } else { p.ty };
    let doc = match said {
        Some(s) => format!("  {s}"),
        None if full => format!("  [zh] {}", p.doc),
        None => String::new(),
    };
    format!("  {}{} {ty}{set}{doc}\n", p.name, if p.default.is_none() { "*" } else { "" })
}

fn usage(c: &Command, full: bool) -> String {
    let list = crate::studio::params(c);
    let mut out = format!("livwerk.{}  {}\n", c.name, title(c));
    if full && !c.doc.is_ascii() {
        out.push_str(&format!("  [zh] {}\n", c.doc));
    }
    list.iter().for_each(|p| out.push_str(&param(c, p, full)));
    if full && !c.returns.is_empty() && list.len() == c.params.len() {
        out.push_str(&format!("Returns {}\n", c.returns));
    }
    if !c.example.is_empty() {
        out.push_str(&format!("Example: livwerk.{}({})\n", c.name, c.example));
    }
    let plain = list.iter().filter(|p| about(c, p).is_none()).count();
    if full {
        if out.contains("[zh]") {
            out.push_str("[zh] marks notes that exist only in Chinese so far.\n");
        }
    } else {
        out.push_str(&format!("* required. Full types{}: help {} full\n", if plain > 0 { " and the original Chinese notes" } else { "" }, c.name));
    }
    out
}

fn shown(reg: &Registry) -> impl Iterator<Item = &Command> {
    crate::studio::commands(reg).filter(|c| !c.inner && crate::studio::modelling(c))
}

fn groups(reg: &Registry) -> String {
    let mut all = std::collections::BTreeMap::<&str, Vec<&str>>::new();
    for c in shown(reg) {
        let (g, name) = c.name.split_once('.').unwrap_or((c.name, ""));
        all.entry(g).or_default().push(name);
    }
    let rows: String = all.iter().map(|(g, l)| format!("  {g}: {}\n", l.join(" "))).collect();
    format!("Low-level commands, called as livwerk.<group>.<name>({{ … }}) after import {{ livwerk }} from \"livwerk\". The Kit functions in help guide cover most modeling.\n{rows}One group with descriptions: help stone. One command: help stone.rock.\n")
}

fn group(reg: &Registry, name: &str) -> Option<String> {
    let head = format!("{}.", name.trim_end_matches('*').trim_end_matches('.'));
    let hits: Vec<&Command> = shown(reg).filter(|c| c.name.starts_with(&head)).collect();
    if hits.is_empty() {
        return None;
    }
    let (main, rest): (Vec<&Command>, Vec<&Command>) = hits.iter().partition(|c| hits.len() <= 12 || crate::studio::CORE.contains(&c.name));
    let mut out: String = main.iter().map(|c| format!("  {:<16} {}\n", c.name, title(c))).collect();
    if !rest.is_empty() {
        out.push_str(&format!("  Also: {}\n", rest.iter().map(|c| c.name.trim_start_matches(&head)).collect::<Vec<_>>().join(" ")));
    }
    Some(format!("{out}Parameters: help {}\n", hits[0].name))
}

fn written(name: &str) -> Option<&'static str> {
    EXAMPLES.split("## ").find_map(|b| b.strip_prefix(name)?.strip_prefix('\n')).map(str::trim_end)
}

fn example(name: &str) -> Option<String> {
    let bare = name.trim_start_matches("Piece");
    let find = |n: &str| written(n).map(String::from).or_else(|| find::block(n));
    if bare.trim_start_matches('.').is_empty() {
        return None;
    }
    find(bare).or_else(|| find(&if bare.starts_with('.') { bare[1..].to_string() } else { format!(".{bare}") }))
}

pub fn has_example(name: &str) -> bool {
    example(name).is_some()
}

fn answer(reg: &Registry, t: &str) -> Option<String> {
    let bare = t.strip_prefix("livwerk.").or_else(|| t.strip_prefix("forge.")).unwrap_or(t);
    if let Some(c) = crate::studio::info(reg, bare) {
        return Some(usage(c, false));
    }
    if (t == "mesh" || t.ends_with(['.', '*'])) && let Some(g) = group(reg, bare) {
        let kit = crate::types::signatures_for(reg, &[&format!("{}.*", t.trim_end_matches(['.', '*']))]).ok().filter(|_| t != "mesh");
        return Some(kit.map_or(String::new(), |k| k + "\n\n") + &g);
    }
    if let Ok(s) = crate::types::signatures_for(reg, &[t]) {
        let more = group(reg, bare).filter(|_| !t.contains('.')).map_or(String::new(), |_| format!("\nLow-level commands with this prefix: help {t}.*"));
        return Some(s + &more);
    }
    group(reg, bare)
}

fn examples(reg: &Registry, names: &[&str]) -> Result<String, ApiError> {
    if names.len() > 1 && let Some(s) = pages::sample(names).filter(|_| names.len() == 2 && pages::has(pages::alias(names[0]), names[1])) {
        return Ok(s);
    }
    let mut out: Vec<String> = Vec::new();
    for n in names {
        let s = example(n).or_else(|| pages::sample(&[n])).ok_or_else(|| find::missing(reg, n, Some("has no example")))?;
        if !out.contains(&s) {
            out.push(s);
        }
    }
    Ok(out.join("\n\n"))
}

fn sought(reg: &Registry, words: &[&str]) -> Option<String> {
    let found = pages::seek(&words.join(" "));
    let (best, rest) = found.split_first()?;
    let more: String = rest.iter().map(|(k, a)| format!("  help {k}  {a}\n")).collect();
    let text = help(reg, &best.0.split(' ').collect::<Vec<_>>()).ok()?;
    Some(format!("help {}\n\n{}\n{}", best.0, text.split("\n\nAlso: help ").next().unwrap_or(&text).trim_end(), if more.is_empty() { more } else { format!("\nClose to it:\n{more}") }))
}

pub fn help(reg: &Registry, topic: &[&str]) -> Result<String, ApiError> {
    let key = topic.join(" ");
    let key = pages::alias(&key);
    match key {
        "" | "help" | "home" => return Ok(BRIEF.into()),
        "topics" => return Ok(pages::topics()),
        "groups" => return Ok(groups(reg)),
        "examples" => return Ok(format!("help <name> example prints a complete small script. Written for: {}. Names used on the modeling pages have one too.\n", EXAMPLES.split("## ").filter_map(|b| b.lines().next()).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" "))),
        _ => {}
    }
    let words: Vec<&str> = key.split_whitespace().collect();
    let (exact, words) = match words.as_slice() {
        [lead @ ("api" | "kit"), rest @ ..] if !rest.is_empty() => (*lead == "api", rest),
        all => (false, all),
    };
    if let [names @ .., "example"] | ["example", names @ ..] = words && !names.is_empty() {
        return examples(reg, names).or_else(|e| sought(reg, &words).ok_or(e));
    }
    if let [name, rest @ ..] = words && !rest.is_empty() && let Some(c) = crate::studio::info(reg, name) {
        if rest == ["full"] {
            return Ok(usage(c, true));
        }
        if rest.iter().all(|n| crate::studio::params(c).iter().any(|p| p.name == *n)) {
            return Ok(crate::studio::params(c).iter().filter(|p| rest.contains(&p.name)).map(|p| param(c, p, true)).collect());
        }
    }
    let known = |t: &str| pages::text(pages::alias(t).split(' ').next().unwrap_or(t)).is_some() || crate::studio::info(reg, t.strip_prefix("livwerk.").unwrap_or(t)).is_some() || crate::types::signatures_for(reg, &[t]).is_ok() || group(reg, t).is_some();
    let words: Vec<&str> = words.iter().map(|t| t.split_once('.').filter(|x| !known(t) && known(x.0)).map_or(*t, |x| x.0)).collect();
    if !exact && !words.iter().enumerate().all(|(i, t)| known(t) || i > 0 && pages::has(pages::alias(words[i - 1]).split(' ').next().unwrap_or_default(), t)) && let Some(s) = sought(reg, &words) {
        return Ok(s);
    }
    let (mut out, mut names, mut lost) = (Vec::<String>::new(), Vec::new(), Vec::new());
    let mut rest = words.iter().copied().peekable();
    while let Some(t) = rest.next() {
        let mut key = pages::alias(t).split(' ');
        if !exact && let Some(page) = key.next().filter(|p| pages::text(p).is_some()) {
            let mut keys: Vec<&str> = key.collect();
            while let Some(k) = rest.next_if(|k| pages::has(page, k)) {
                keys.push(k);
            }
            out.extend(if keys.is_empty() { pages::front(page) } else { pages::sections(page, &keys) });
        } else if crate::studio::info(reg, t).is_none() && crate::types::signatures_for(reg, &[t]).is_ok() {
            names.push(t);
        } else {
            let own = format!(".{t}");
            match answer(reg, t).or_else(|| answer(reg, &own)) {
                Some(s) => out.push(s),
                None => lost.push(find::missing(reg, t, None)),
            }
        }
    }
    out.extend(if let [one] = names[..] { answer(reg, one) } else { crate::types::signatures_for(reg, &names).ok().filter(|_| !names.is_empty()) });
    if out.is_empty() && let Some(e) = lost.pop() {
        return Err(e);
    }
    out.extend(lost.into_iter().map(|e| format!("{}. {}", e.msg, e.hint)));
    Ok(out.iter().map(|s| s.trim_end()).collect::<Vec<_>>().join("\n\n") + "\n")
}
