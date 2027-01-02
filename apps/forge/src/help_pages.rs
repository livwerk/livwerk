use super::{GUIDE, PAGE};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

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
    ("light", include_str!("pages/light.md"), PAGE),
    ("fur", include_str!("pages/fur.md"), PAGE),
    ("sky", include_str!("pages/sky.md"), PAGE),
    ("land", include_str!("pages/land.md"), PAGE),
    ("sculpt", include_str!("pages/sculpt.md"), PAGE),
    ("photo", include_str!("pages/photo.md"), PAGE),
    ("assets", include_str!("pages/assets.md"), PAGE),
    ("interact", include_str!("pages/interact.md"), PAGE),
    ("cli", include_str!("pages/cli.md"), PAGE),
];

pub struct Part {
    pub key: &'static str,
    pub about: &'static str,
    pub wants: &'static str,
    pub text: &'static str,
}

fn cut(text: &'static str) -> (&'static str, &'static str) {
    text.strip_prefix("<!--").and_then(|t| t.split_once("-->\n")).map_or(("", text), |(w, t)| (w, t.trim_start()))
}

fn phrases(l: &'static str) -> impl Iterator<Item = &'static str> {
    l.split(';').map(str::trim).filter(|w| !w.is_empty())
}

static WANTS: LazyLock<BTreeMap<&str, String>> = LazyLock::new(|| {
    let own = [("commands", "groups"), ("all", "groups"), ("topic", "topics"), ("kit ware", "examples")].map(|(k, v)| (k, v.to_string()));
    let pages = PAGES.iter().flat_map(|p| {
        let at = |w: &'static str, to: String| phrases(w).map(move |k| (k, to.clone())).collect::<Vec<_>>();
        at(cut(p.1).0, p.0.into()).into_iter().chain(parts(p.1).flat_map(move |s| at(s.wants, format!("{} {}", p.0, s.key))))
    });
    pages.filter(|x| text(x.0).is_none()).chain(own).collect()
});

pub fn alias(key: &str) -> &str {
    WANTS.get(key).map_or(key, String::as_str)
}

pub fn wants(word: &str) -> bool {
    WANTS.contains_key(word) || text(word).is_some()
}

pub fn wanted() -> impl Iterator<Item = &'static str> {
    WANTS.keys().copied()
}

pub fn text(page: &str) -> Option<&'static str> {
    PAGES.iter().find(|p| p.0 == page).map(|p| cut(p.1).1)
}

pub fn parts(text: &'static str) -> impl Iterator<Item = Part> {
    text.split("\n## ").skip(1).filter_map(|s| {
        let (head, text) = s.split_once('\n')?;
        let (key, about) = head.split_once(": ")?;
        let (wants, text) = cut(text);
        Some(Part { key, about, wants, text: text.trim() })
    })
}

fn head(text: &'static str) -> &'static str {
    cut(text).1.split("\n## ").next().unwrap_or(text).trim_end()
}

fn stem(w: &str) -> String {
    let w = w.to_lowercase();
    let mut s = ["ing", "ed", "es", "s"].iter().find_map(|e| w.strip_suffix(e).filter(|r| r.len() > 2 && !r.ends_with('s'))).unwrap_or(&w).trim_end_matches('e').to_string();
    if s.len() > 3 && s.as_bytes()[s.len() - 1] == s.as_bytes()[s.len() - 2] {
        s.pop();
    }
    s
}

fn stems(text: &str) -> Vec<String> {
    const IDLE: &str = " a an the i my me you it its is are be to in on at of off and or for with that this how do does can some want make build create add put get use need what when into from like have so not one two ";
    text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty() && !IDLE.contains(&format!(" {} ", w.to_lowercase()))).map(stem).collect()
}

pub fn seek(ask: &str) -> Vec<(String, &'static str)> {
    let ask: BTreeSet<String> = stems(ask).into_iter().collect();
    let units: Vec<(String, &str, Vec<Vec<String>>, BTreeSet<String>, BTreeSet<String>)> = PAGES.iter().flat_map(|p| {
        let title = head(p.1).lines().next().unwrap_or_default();
        let lead = (p.0.to_string(), title.split_once(": ").map_or(title.trim_start_matches("# "), |x| x.1), cut(p.1).0, head(p.1));
        [lead].into_iter().chain(parts(p.1).map(move |s| (format!("{} {}", p.0, s.key), s.about, s.wants, s.text)))
    }).map(|(key, about, wants, text)| {
        let title = stems(&format!("{key} {about}")).into_iter().collect();
        (key, about, phrases(wants).map(stems).collect(), title, stems(text).into_iter().collect())
    }).collect();
    let mut all: Vec<(f32, String, &str)> = units.iter().filter_map(|(key, about, wants, title, text)| {
        let rare = |w: &String| (units.len() as f32 / units.iter().filter(|u| u.3.contains(w) || u.4.contains(w) || u.2.iter().flatten().any(|x| x == w)).count().max(1) as f32).ln() + 0.3;
        let hit = |l: &Vec<String>| { let n = l.iter().filter(|w| ask.contains(*w)).count(); l.iter().filter(|w| ask.contains(*w)).map(rare).sum::<f32>() * n as f32 / l.len().max(1) as f32 };
        let (want, name) = (wants.iter().map(hit).fold(0.0, f32::max), ask.iter().filter(|w| title.contains(*w)).map(rare).sum::<f32>());
        (want + name > 0.0).then(|| (want * 4.0 + name * 2.0 + ask.iter().filter(|w| text.contains(*w)).map(rare).sum::<f32>() * 0.5, key.clone(), *about))
    }).collect();
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    let least = all.first().map_or(0.0, |x| x.0 * 0.4);
    all.into_iter().take_while(|x| x.0 >= least).take(4).map(|x| (x.1, x.2)).collect()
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
    parts(text).find(|p| p.key == key).map(|p| p.text).or_else(|| usage(key).filter(|_| page == "cli"))
}

pub fn has(page: &str, key: &str) -> bool {
    key == "full" && text(page).is_some() || part(page, key).is_some()
}

pub fn sections(page: &str, keys: &[&str]) -> Option<String> {
    if keys.contains(&"full") {
        return text(page).map(|t| t.lines().filter(|l| !l.starts_with("<!--")).map(|l| format!("{l}\n")).collect());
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
        let about = if keys.is_empty() { head(p.1).lines().next().and_then(|l| l.split_once(": ")).map_or(String::new(), |x| x.1.into()) } else { keys.join(" ") };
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
