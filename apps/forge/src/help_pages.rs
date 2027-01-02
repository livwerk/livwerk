use super::{GUIDE, PAGE};

pub const PAGES: &[(&str, &str, u32)] = &[
    ("guide", include_str!("guide/guide.md"), GUIDE),
    ("shapes", include_str!("guide/shapes.md"), PAGE),
    ("placement", include_str!("guide/placement.md"), PAGE),
    ("repetition", include_str!("guide/repetition.md"), PAGE),
    ("materials", include_str!("guide/materials.md"), PAGE),
    ("booleans", include_str!("guide/booleans.md"), PAGE),
    ("surfaces", include_str!("guide/surfaces.md"), PAGE),
    ("joints", include_str!("guide/joints.md"), PAGE),
    ("parts", include_str!("guide/parts.md"), PAGE),
    ("packages", include_str!("guide/packages.md"), PAGE),
    ("interfaces", include_str!("pages/interfaces.md"), PAGE),
    ("design", include_str!("pages/design.md"), PAGE),
    ("machines", include_str!("pages/machines.md"), PAGE),
    ("export", include_str!("guide/export.md"), PAGE),
    ("checking", include_str!("guide/checking.md"), PAGE),
    ("trees", include_str!("pages/trees.md"), PAGE),
    ("buildings", include_str!("pages/buildings.md"), PAGE),
    ("worlds", include_str!("pages/worlds.md"), PAGE),
    ("matter", include_str!("pages/matter.md"), PAGE),
    ("physics", include_str!("pages/physics.md"), PAGE),
    ("ropes", include_str!("pages/ropes.md"), PAGE),
    ("liquids", include_str!("pages/liquids.md"), PAGE),
    ("rivers", include_str!("pages/rivers.md"), PAGE),
    ("motion", include_str!("pages/motion.md"), PAGE),
    ("character", include_str!("pages/character.md"), PAGE),
    ("film", include_str!("pages/film.md"), PAGE),
    ("edit", include_str!("pages/edit.md"), PAGE),
    ("styles", include_str!("pages/styles.md"), PAGE),
    ("fur", include_str!("pages/fur.md"), PAGE),
    ("sky", include_str!("pages/sky.md"), PAGE),
    ("land", include_str!("pages/land.md"), PAGE),
    ("sculpt", include_str!("pages/sculpt.md"), PAGE),
    ("photo", include_str!("pages/photo.md"), PAGE),
    ("assets", include_str!("pages/assets.md"), PAGE),
    ("interact", include_str!("pages/interact.md"), PAGE),
    ("cli", include_str!("pages/cli.md"), PAGE),
];

pub const ALIAS: &[(&str, &str)] = &[
    ("pour", "liquids pour"), ("fluid", "liquids fluid"), ("aquarium", "liquids fluid"), ("splash", "liquids splash"), ("wet", "liquids wet"), ("liquid", "liquids"), ("water", "rivers"), ("swim", "rivers"), ("river", "rivers"), ("brook", "rivers"),
    ("of", "matter"), ("made of", "matter"), ("rope", "ropes"), ("chain", "ropes"), ("cloth", "physics cloth"), ("jelly", "physics jelly"), ("simulate", "physics simulate"),
    ("start", "guide"), ("livwerk", "guide"), ("kit", "guide"), ("kit all", "guide"), ("api", "guide"),
    ("kit shapes", "shapes"), ("kit place", "placement"), ("place", "placement"), ("rooms", "placement room"), ("spots", "placement relation"), ("measure", "placement measure"),
    ("kit repeat", "repetition"), ("repeat", "repetition"), ("kit look", "materials basic"), ("material", "materials"), ("looks", "materials"), ("kit stock", "materials wood"), ("stock", "materials wood"), ("kit ware", "examples"),
    ("boolean", "booleans"), ("kit curvy", "surfaces"), ("curvy", "surfaces"), ("kit assemble", "joints assemble"), ("game", "joints hinge"), ("joint", "joints"), ("mechanisms", "joints assemble"), ("door", "joints hinge"), ("doors", "joints hinge"), ("drawers", "joints hinge"),
    ("part", "parts"), ("parameters", "parts parameters"), ("vary", "parts parameters"), ("project", "parts files"), ("script", "parts files"), ("derive", "parts derive"), ("slots", "parts slots"), ("goals", "parts goals"), ("release", "matter moves"), ("attach", "matter moves"), ("grab", "matter hands"), ("publish", "packages release"), ("gears", "machines"), ("wheel", "machines"), ("axle", "machines"), ("drives", "machines"), ("button", "interact"), ("relations", "design"), ("revise", "design revise"), ("snapshot", "design snapshot"), ("restore", "design snapshot"), ("furniture", "design libraries"), ("machine", "design libraries"), ("interface", "interfaces"), ("mount", "interfaces mount"), ("sockets", "interfaces mount"), ("replace", "interfaces replace"), ("upgrade", "interfaces replace"), ("package", "packages"), ("npm", "packages"), ("lock", "packages use"), ("pack", "packages zip"),
    ("budgets", "export budget"), ("report", "export budget"), ("rendering", "export render"), ("printing", "export print"),
    ("inspect", "checking inspect"), ("steps", "checking inspect"), ("ask", "checking"), ("check", "checking"), ("finish", "checking"), ("errors", "checking errors"), ("error", "checking errors"), ("troubleshooting", "checking errors"),
    ("air", "sky"), ("island", "land"), ("erosion", "land"), ("waterfall", "land falls"), ("growth", "land growth"), ("sprout", "land growth"), ("hills", "land"), ("clouds", "sky"), ("sun", "sky"), ("sea", "sky sea"), ("ocean", "sky sea"), ("fog", "sky"), ("tree", "trees"), ("style", "styles"), ("anime", "styles"), ("illustration", "styles"), ("shader", "styles shader"), ("shaders", "styles shader"), ("hair", "fur"), ("plush", "fur"), ("feathers", "fur"), ("building", "buildings"), ("terrain", "buildings ground"), ("world", "worlds"), ("tiles", "worlds tiles"), ("streaming", "worlds tiles"), ("organic", "sculpt"), ("sculpting", "sculpt"), ("fit", "photo"), ("asset", "assets"), ("texture", "assets photo"), ("convert", "assets convert"), ("state", "interact"), ("sound", "edit sound"), ("music", "edit sound"), ("title", "edit titles"), ("subtitles", "edit titles"), ("grade", "edit titles"), ("animation", "motion"), ("animate", "motion"), ("timeline", "motion check"), ("characters", "character"), ("bones", "character"), ("skeleton", "character"),
    ("import", "cli"), ("run", "cli run"), ("flags", "cli"), ("trace", "cli output"), ("commands", "groups"), ("all", "groups"), ("topic", "topics"),
];

pub struct Part {
    pub key: &'static str,
    pub about: &'static str,
    pub text: &'static str,
}

pub fn alias(key: &str) -> &str {
    ALIAS.iter().find(|a| a.0 == key).map_or(key, |a| a.1)
}

pub fn text(page: &str) -> Option<&'static str> {
    PAGES.iter().find(|p| p.0 == page).map(|p| p.1)
}

pub fn parts(text: &'static str) -> impl Iterator<Item = Part> {
    text.split("\n## ").skip(1).filter_map(|s| {
        let (head, text) = s.split_once('\n')?;
        let (key, about) = head.split_once(": ")?;
        Some(Part { key, about, text: text.trim() })
    })
}

fn head(text: &'static str) -> &'static str {
    text.split("\n## ").next().unwrap_or(text).trim_end()
}

pub fn front(page: &str) -> Option<String> {
    let text = text(page)?;
    let list: Vec<Part> = parts(text).collect();
    if list.is_empty() {
        return Some(text.into());
    }
    let wide = list.iter().map(|p| p.key.len()).max().unwrap_or(0);
    let more: String = list.iter().map(|p| format!("  help {page} {:<wide$}  {}\n", p.key, p.about)).collect();
    Some(format!("{}\n\nMore:\n{more}", head(text)))
}

fn usage(command: &str) -> Option<&'static str> {
    head(text("cli")?).lines().filter(|l| l.starts_with("livwerk ")).find(|l| l.split(|c: char| !c.is_ascii_alphanumeric()).any(|w| w == command))
}

fn part(page: &str, key: &str) -> Option<&'static str> {
    let text = text(page)?;
    if key == "full" {
        return Some(text);
    }
    parts(text).find(|p| p.key == key).map(|p| p.text).or_else(|| usage(key).filter(|_| page == "cli"))
}

pub fn has(page: &str, key: &str) -> bool {
    part(page, key).is_some()
}

pub fn sections(page: &str, keys: &[&str]) -> Option<String> {
    if keys.contains(&"full") {
        return text(page).map(String::from);
    }
    let mut out: Vec<&str> = Vec::new();
    for s in keys.iter().filter_map(|k| part(page, k)) {
        if !out.contains(&s) {
            out.push(s);
        }
    }
    let rest: Vec<&str> = parts(text(page)?).map(|p| p.key).filter(|k| !keys.contains(k)).collect();
    let more = if rest.is_empty() { String::new() } else { format!("\n\nAlso: help {page} {}", rest.join(" | ")) };
    Some(format!("{}{more}\n", out.join("\n\n")))
}

pub fn sample(words: &[&str]) -> Option<String> {
    let key = alias(words.first()?);
    let (page, own) = key.split_once(' ').map_or((key, None), |(p, k)| (p, Some(k)));
    let text = match own.or(words.get(1).copied()) {
        Some(k) => part(page, k)?,
        None => text(page)?,
    };
    text.split("```js\n").skip(1).filter_map(|b| b.split("```").next()).find(|b| b.starts_with("import ")).map(|b| b.trim_end().into())
}

pub fn topics() -> String {
    let rows: String = PAGES.iter().filter(|p| p.0 != "guide").map(|p| {
        let keys: Vec<&str> = parts(p.1).map(|s| s.key).collect();
        let about = if keys.is_empty() { p.1.lines().next().and_then(|l| l.split_once(": ")).map_or(String::new(), |x| x.1.into()) } else { keys.join(" ") };
        format!("{}: {about}\n", p.0)
    }).collect();
    format!("livwerk help <page> [section]\n\n{rows}\nSeveral at once: help joints hinge pose. Whole page: help joints full.\nExact signature: help api film. Low-level commands: help commands, help mesh.tree.\n")
}

pub fn plain(argv: Vec<String>) -> Vec<String> {
    if !argv.iter().any(|a| a == "--help" || a == "-h") {
        return argv;
    }
    let words: Vec<String> = argv.into_iter().filter(|a| !a.starts_with('-')).collect();
    let lead: &[&str] = match words.first().map(String::as_str) {
        None => &["help"],
        Some("help") => &[],
        Some(what) if has("cli", what) => &["help", "cli"],
        Some(_) => return vec!["help".into(), "cli".into()],
    };
    let most = if lead.len() == 2 { 1 } else { words.len() };
    lead.iter().map(|s| s.to_string()).chain(words.into_iter().take(most)).collect()
}
