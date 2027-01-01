use engine_api::{ApiError, Registry};
use std::collections::BTreeMap;

pub const TASKS: &[(&str, &[&str])] = &[
    ("simple object", &["guide", "ball box cyl .on"]),
    ("furniture with doors", &["guide", "placement", "joints"]),
    ("remix a package", &["guide", "parts", "packages"]),
    ("organic figure", &["guide", "booleans", "sculpt"]),
    ("product for the web", &["guide", "materials", "export", ".state .toggle .onClick"]),
];
const LAST: &str = include_str!("pages/baseline.txt");

pub const fn weight(c: char) -> u32 {
    let c = c as u32;
    if c < 0x80 { if (c >= 0x30 && c <= 0x39) || (c >= 0x41 && c <= 0x5A) || (c >= 0x61 && c <= 0x7A) { 28 } else if c == 0x20 || c == 0x0A { 15 } else { 60 } } else { 100 }
}

pub const fn tokens(s: &str) -> u32 {
    let (b, mut i, mut sum) = (s.as_bytes(), 0, 0u32);
    while i < b.len() {
        let c = b[i];
        if c < 0x80 {
            sum += weight(c as char);
        } else if c & 0xC0 != 0x80 {
            sum += 100;
        }
        i += 1;
    }
    sum.div_ceil(100)
}

fn before() -> BTreeMap<&'static str, u32> {
    LAST.lines().filter_map(|l| l.rsplit_once(' ')).filter_map(|(k, v)| Some((k.trim(), v.trim().parse().ok()?))).collect()
}

fn row(name: &str, now: u32, cap: u32, was: Option<u32>) -> String {
    let wide: usize = name.chars().map(|c| if c.is_ascii() { 1 } else { 2 }).sum();
    let d = was.map_or("new".to_string(), |w| format!("{:+}", now as i64 - w as i64));
    format!("{name}{}{now:>6}{:>8}{d:>8}{}\n", " ".repeat(26usize.saturating_sub(wide)), if cap > 0 { cap.to_string() } else { "-".into() }, if cap > 0 && now > cap { "  FAIL" } else { "" })
}

pub fn table(reg: &Registry, plain: bool) -> Result<(String, bool), ApiError> {
    let was = before();
    let (mut out, mut list, mut bad, mut all, mut old) = (String::from("Help budget (estimated tokens)\n                             now     cap  change\n"), String::new(), false, 0i64, 0i64);
    let mut push = |name: &str, now: u32, cap: u32| {
        bad |= cap > 0 && now > cap;
        all += now as i64;
        old += was.get(name).copied().unwrap_or(now) as i64;
        list.push_str(&format!("{name} {now}\n"));
        out.push_str(&row(name, now, cap, was.get(name).copied()));
    };
    push("help", tokens(&crate::help::help(reg, &[])?), crate::help::TOP);
    for (name, text, cap) in crate::help::PAGES.iter() {
        push(&format!("help {name}"), tokens(text), *cap);
    }
    let (most, name) = crate::types::heaviest(reg);
    push("longest signature", most, crate::help::API);
    for (task, asks) in TASKS {
        let mut sum = 0;
        for a in *asks {
            let topic: Vec<&str> = a.split_whitespace().collect();
            sum += tokens(&crate::help::help(reg, &topic)?);
        }
        push(&format!("task: {task}"), sum, crate::help::TASK);
    }
    out.push_str(&format!("Longest signature: {name}. Total change {:+} tokens\n", all - old));
    Ok(if plain { (list, bad) } else { (out, bad) })
}
