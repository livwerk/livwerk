use engine_api::{ApiError, Command, Param, Registry};

#[path = "help_find.rs"]
mod find;
pub use find::page_for;

pub const TOP: u32 = 420;
pub const GUIDE: u32 = 1500;
pub const PAGE: u32 = 1900;
pub const API: u32 = 480;
pub const TASK: u32 = 4200;
pub const PAGES: &[(&str, &str, u32)] = &[
    ("guide", include_str!("../../../skill/livwerk/SKILL.md"), GUIDE),
    ("shapes", include_str!("../../../skill/livwerk/references/shapes.md"), PAGE),
    ("placement", include_str!("../../../skill/livwerk/references/placement.md"), PAGE),
    ("repetition", include_str!("../../../skill/livwerk/references/repetition.md"), PAGE),
    ("materials", include_str!("../../../skill/livwerk/references/materials.md"), PAGE),
    ("booleans", include_str!("../../../skill/livwerk/references/booleans.md"), PAGE),
    ("surfaces", include_str!("../../../skill/livwerk/references/surfaces.md"), PAGE),
    ("joints", include_str!("../../../skill/livwerk/references/joints.md"), PAGE),
    ("parts", include_str!("../../../skill/livwerk/references/parts.md"), PAGE),
    ("packages", include_str!("../../../skill/livwerk/references/packages.md"), PAGE),
    ("export", include_str!("../../../skill/livwerk/references/export.md"), PAGE),
    ("checking", include_str!("../../../skill/livwerk/references/checking.md"), PAGE),
    ("trees", include_str!("pages/trees.md"), PAGE),
    ("buildings", include_str!("pages/buildings.md"), PAGE),
    ("physics", include_str!("pages/physics.md"), PAGE),
    ("film", include_str!("pages/film.md"), PAGE),
    ("sculpt", include_str!("pages/sculpt.md"), PAGE),
    ("photo", include_str!("pages/photo.md"), PAGE),
    ("assets", include_str!("pages/assets.md"), PAGE),
    ("interact", include_str!("pages/interact.md"), PAGE),
    ("cli", include_str!("pages/cli.md"), PAGE),
];
const TOPICS: &str = "Special topics, as livwerk help <topic>:
  trees      broadleaf, pine and bare trees
  buildings  windows and doors in openings, roofs, stairs, pipes, rocks, terrain
  physics    falling, breaking, cloth, soft bodies
  film       camera moves, animation, fire and smoke
  sculpt     organic forms, brush strokes, hands, folds, hair
  photo      fit a model to a photo, match a camera
  assets     photo textures, environment maps, scanned models
  interact   states and clicks for a web viewer
  cli        every command and flag, AI setup, MCP
Modeling pages: shapes placement repetition materials booleans surfaces joints parts packages export checking
";
const ALIAS: &[(&str, &str)] = &[
    ("start", "guide"), ("skill", "guide"), ("livwerk", "guide"), ("kit", "guide"), ("kit all", "guide"), ("api", "guide"),
    ("kit shapes", "shapes"), ("kit place", "placement"), ("place", "placement"), ("rooms", "placement"), ("spots", "placement"),
    ("kit repeat", "repetition"), ("repeat", "repetition"), ("kit look", "materials"), ("material", "materials"), ("looks", "materials"), ("kit stock", "materials"), ("stock", "materials"), ("kit ware", "examples"),
    ("boolean", "booleans"), ("kit curvy", "surfaces"), ("curvy", "surfaces"), ("kit assemble", "joints"), ("game", "joints"), ("joint", "joints"), ("mechanisms", "joints"),
    ("part", "parts"), ("parameters", "parts"), ("project", "parts"), ("script", "parts"), ("derive", "parts"), ("slots", "parts"), ("package", "packages"), ("npm", "packages"),
    ("budgets", "export"), ("rendering", "export"), ("printing", "export"), ("inspect", "checking"), ("check", "checking"), ("finish", "checking"), ("errors", "checking"), ("error", "checking"), ("troubleshooting", "checking"),
    ("tree", "trees"), ("building", "buildings"), ("terrain", "buildings"), ("organic", "sculpt"), ("sculpting", "sculpt"), ("fit", "photo"), ("asset", "assets"), ("state", "interact"), ("import", "cli"), ("commands", "groups"), ("all", "groups"), ("topic", "topics"),
];
const EXAMPLES: &str = include_str!("pages/examples.txt");
const NOTES: &str = include_str!("pages/commands.txt");

const _: () = {
    let mut i = 0;
    while i < PAGES.len() {
        assert!(crate::context::tokens(PAGES[i].1) <= PAGES[i].2, "A help page is over its token budget. Shorten it or move detail one level down");
        i += 1;
    }
    assert!(crate::context::tokens(BRIEF) <= TOP, "The help home page is over its token budget");
};

pub const BRIEF: &str = include_str!("pages/home.txt");

fn body(text: &str) -> &str {
    text.strip_prefix("---").and_then(|t| t.split_once("\n---")).map_or(text, |t| t.1).trim_start()
}

fn page(key: &str) -> Option<&'static str> {
    PAGES.iter().find(|p| p.0 == key).map(|p| body(p.1))
}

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

fn example(name: &str) -> Option<String> {
    let bare = name.trim_start_matches("Piece");
    let find = |n: &str| EXAMPLES.split("## ").find_map(|b| b.strip_prefix(n)?.strip_prefix('\n')).map(|s| s.trim_end().to_string()).or_else(|| find::block(n));
    if bare.trim_start_matches('.').is_empty() {
        return None;
    }
    find(bare).or_else(|| find(&if bare.starts_with('.') { bare[1..].to_string() } else { format!(".{bare}") }))
}

pub fn has_example(name: &str) -> bool {
    example(name).is_some()
}

fn answer(reg: &Registry, t: &str) -> Option<String> {
    if let Some(p) = page(ALIAS.iter().find(|a| a.0 == t).map_or(t, |a| a.1)) {
        return Some(p.into());
    }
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

pub fn help(reg: &Registry, topic: &[&str]) -> Result<String, ApiError> {
    let key = topic.join(" ");
    let key = ALIAS.iter().find(|a| a.0 == key).map_or(key.as_str(), |a| a.1);
    match key {
        "" | "help" | "home" => return Ok(BRIEF.into()),
        "topics" => return Ok(TOPICS.into()),
        "groups" => return Ok(groups(reg)),
        "examples" => return Ok(format!("help <name> example prints a complete small script. Written for: {}. Names used on the modeling pages have one too.\n", EXAMPLES.split("## ").filter_map(|b| b.lines().next()).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" "))),
        _ => {}
    }
    if let Some(p) = page(key) {
        return Ok(p.into());
    }
    if let [names @ .., "example"] = topic && !names.is_empty() {
        return names.iter().map(|n| example(n).ok_or_else(|| find::missing(reg, n, Some("has no example")))).collect::<Result<Vec<_>, _>>().map(|l| l.join("\n\n"));
    }
    let topic = match topic {
        ["api" | "kit", rest @ ..] if !rest.is_empty() => rest,
        _ => topic,
    };
    if let [name, rest @ ..] = topic && !rest.is_empty() && let Some(c) = crate::studio::info(reg, name) {
        if rest == ["full"] {
            return Ok(usage(c, true));
        }
        if rest.iter().all(|n| crate::studio::params(c).iter().any(|p| p.name == *n)) {
            return Ok(crate::studio::params(c).iter().filter(|p| rest.contains(&p.name)).map(|p| param(c, p, true)).collect());
        }
    }
    let names: Vec<&str> = topic.iter().copied().filter(|t| answer_is_symbol(reg, t)).collect();
    if names.len() == topic.len() && names.len() > 1 && let Ok(s) = crate::types::signatures_for(reg, &names) {
        return Ok(s);
    }
    let mut out = Vec::new();
    let mut lost = Vec::new();
    for t in topic {
        match answer(reg, t) {
            Some(s) => out.push(s.trim_end().to_string()),
            None => lost.push(find::missing(reg, t, None)),
        }
    }
    if out.is_empty() && let Some(e) = lost.pop() {
        return Err(e);
    }
    out.extend(lost.into_iter().map(|e| format!("{}. {}", e.msg, e.hint)));
    Ok(out.join("\n\n") + "\n")
}

fn answer_is_symbol(reg: &Registry, t: &str) -> bool {
    page(ALIAS.iter().find(|a| a.0 == t).map_or(t, |a| a.1)).is_none() && crate::studio::info(reg, t).is_none() && crate::types::signatures_for(reg, &[t]).is_ok()
}
