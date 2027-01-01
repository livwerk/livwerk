use super::{ALIAS, PAGES, body, shown};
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
    ("materials", &["look"]),
    ("placement", &["Piece", "scene"]),
    ("parts", &["params", "group"]),
];

pub fn page_for(name: &str) -> Option<&'static str> {
    if let Some(home) = HOME.iter().find(|h| h.1.contains(&name)) {
        return Some(home.0);
    }
    let named = PAGES.iter().filter(|p| p.0 != "guide").map(|p| (called(p.1, name), p.0)).filter(|x| x.0 > 0);
    named.reduce(|a, b| if b.0 > a.0 { b } else { a }).map(|x| x.1)
}

pub fn block(name: &str) -> Option<String> {
    let guide = page_for(name);
    PAGES
        .iter()
        .flat_map(|p| p.1.split("```js\n").skip(1).filter_map(|b| b.split("```").next()).map(move |b| (Some(p.0) != guide, b.len(), b)))
        .filter(|(_, _, b)| b.starts_with("import ") && !b.contains('…') && !b.contains("\"@") && called(b, name) > 0)
        .min_by_key(|x| (x.0, x.1))
        .map(|x| x.2.trim_end().to_string())
}

fn mentioned(word: &str) -> Vec<&'static str> {
    let whole = |text: &str| {
        text.match_indices(word).any(|(i, _)| !text[..i].chars().next_back().is_some_and(char::is_alphanumeric) && !text[i + word.len()..].chars().next().is_some_and(char::is_alphanumeric))
    };
    PAGES.iter().filter(|p| p.0 != "guide" && word.len() > 2 && whole(&body(p.1).to_lowercase())).map(|p| p.0).take(4).collect()
}

pub fn missing(reg: &Registry, name: &str, why: Option<&str>) -> ApiError {
    let more = shown(reg).map(|c| c.name.to_string()).chain(PAGES.iter().map(|p| p.0.to_string())).chain(ALIAS.iter().filter(|a| !a.0.contains(' ')).map(|a| a.0.to_string()));
    let near: Vec<String> = crate::types::closest(name, more).into_iter().filter(|n| n != name).collect();
    let pages = mentioned(&name.trim_start_matches('.').to_lowercase());
    let mut hint = Vec::new();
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
