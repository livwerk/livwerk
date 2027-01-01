use super::pages::{ALIAS, PAGES, parts};
use super::shown;
use engine_api::{ApiError, Registry};

fn called(text: &str, name: &str) -> usize {
    let bare = name.trim_start_matches('.');
    if bare.is_empty() {
        return 0;
    }
    text.match_indices(name)
        .filter_map(|(i, _)| {
            let (before, after) = (text[..i].chars().next_back(), text[i + name.len()..].chars().next());
            let starts = name.starts_with('.') || !before.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.');
            (starts && matches!(after, Some('(' | '`'))).then(|| if before == Some('`') { 20 } else { 1 })
        })
        .sum()
}

const HOME: &[(&str, &[&str])] = &[
    ("shapes", &["box", "ball", "cyl", "cone", "rod", "torus"]),
    ("shapes outline", &["plate", "slab"]),
    ("shapes lathe", &["lathe"]),
    ("shapes path", &["tube", "limb", "ribbon"]),
    ("shapes text", &["words", "solid"]),
    ("shapes edit", &[".round", ".grow", ".mirror", ".clone", ".lay", ".noise"]),
    ("placement", &["Piece", "scene", ".on", ".under", ".against", ".beside", ".hang", ".inside", ".at", ".center", ".pin", ".shift"]),
    ("placement relation", &[".turn", ".slide", ".tip", ".root", ".along", ".top", ".bottom", ".left", ".right", ".front", ".back"]),
    ("placement measure", &[".bounds", ".distanceTo", ".closestPoint", ".raycast", ".surface", ".sampleSurface", ".width", ".height", ".depth"]),
    ("repetition", &["both", "corners"]),
    ("repetition circle", &["around", "scatter"]),
    ("repetition rails", &["row"]),
    ("repetition surface", &["along"]),
    ("repetition crowd", &["crowd", ".instance"]),
    ("materials basic", &["look", "mat", ".look"]),
    ("materials wood", &["wood", "stone", "porous", "rock", "cast", "plaster", "bark", "metal", "fabric", "hide", "rind", "crumb"]),
    ("booleans", &["union", "subtract", "intersect", ".union", ".subtract", ".intersect"]),
    ("booleans cut", &[".hole", ".inner"]),
    ("surfaces sweep", &["sweep"]),
    ("surfaces surface", &["surface"]),
    ("parts parameters", &["params"]),
    ("parts files", &["group", ".spot"]),
];

pub fn page_for(name: &str) -> Option<String> {
    if let Some(home) = HOME.iter().find(|h| h.1.contains(&name)) {
        return Some(home.0.into());
    }
    let (_, page) = PAGES.iter().filter(|p| p.0 != "guide").map(|p| (called(p.1, name), p)).filter(|x| x.0 > 0).reduce(|a, b| if b.0 > a.0 { b } else { a })?;
    let part = parts(page.1).map(|s| (called(s.text, name), s.key)).filter(|x| x.0 > 0).reduce(|a, b| if b.0 > a.0 { b } else { a });
    Some(part.map_or(page.0.into(), |x| format!("{} {}", page.0, x.1)))
}

pub fn block(name: &str) -> Option<String> {
    let found = page_for(name).unwrap_or_default();
    let home = found.split(' ').next().unwrap_or_default();
    PAGES
        .iter()
        .flat_map(|p| p.1.split("```js\n").skip(1).filter_map(|b| b.split("```").next()).map(move |b| (p.0 != home, b.len(), b)))
        .filter(|(_, _, b)| b.starts_with("import ") && !b.contains('…') && !b.contains("\"@") && called(b, name) > 0)
        .min_by_key(|x| (x.0, x.1))
        .map(|x| x.2.trim_end().to_string())
        .or_else(|| super::written("guide").filter(|b| called(b, name) > 0).map(String::from))
}

fn mentioned(word: &str) -> Vec<String> {
    let whole = |text: &str| {
        text.match_indices(word).any(|(i, _)| !text[..i].chars().next_back().is_some_and(char::is_alphanumeric) && !text[i + word.len()..].chars().next().is_some_and(char::is_alphanumeric))
    };
    PAGES.iter().filter(|p| p.0 != "guide" && word.len() > 2 && whole(&p.1.to_lowercase())).map(|p| {
        parts(p.1).find(|s| s.key == word).or_else(|| parts(p.1).find(|s| whole(&s.text.to_lowercase()))).map_or(p.0.into(), |s| format!("{} {}", p.0, s.key))
    }).take(4).collect()
}

pub fn missing(reg: &Registry, name: &str, why: Option<&str>) -> ApiError {
    let more = shown(reg).map(|c| c.name.to_string()).chain(PAGES.iter().map(|p| p.0.to_string())).chain(ALIAS.iter().filter(|a| !a.0.contains(' ')).map(|a| a.0.to_string()));
    let near: Vec<String> = crate::types::closest(name, more).into_iter().filter(|n| n != name).collect();
    let pages = mentioned(&name.trim_start_matches('.').to_lowercase());
    let mut hint = Vec::new();
    if PAGES.iter().any(|p| p.0 == name) {
        hint.push(format!("It is a page: help {name}"));
    }
    if !near.is_empty() {
        hint.push(format!("Closest names: {}", near.join(", ")));
    }
    if !pages.is_empty() {
        hint.push(format!("The word appears in: {}", pages.iter().map(|p| format!("help {p}")).collect::<Vec<_>>().join(", ")));
    }
    if hint.is_empty() {
        hint.push("help lists the pages, help commands the low-level commands".into());
    }
    ApiError::not_found(format!("{name} {}", why.unwrap_or("is not a known name"))).hint(hint.join(". "))
}
