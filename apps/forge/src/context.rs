use engine_api::{ApiError, Registry};
use std::collections::BTreeMap;

pub const TASKS: &[(&str, &[&str], u32)] = &[
    ("simple object", &["guide"], 1250),
    ("short film", &["guide", "matter moves"], 1550),
    ("furniture with doors", &["guide", "joints hinge"], 1650),
    ("remix a package", &["guide", "packages use", "parts derive"], 1700),
    ("organic figure", &["guide", "booleans blend", "sculpt"], 1950),
    ("product for the web", &["guide", "materials basic glass", "export files budget", ".state .toggle .onClick"], 1900),
];
const LAST: &str = include_str!("pages/baseline.txt");

pub const fn weight(c: char) -> u32 {
    let c = c as u32;
    if c < 0x80 { if (c >= 0x30 && c <= 0x39) || (c >= 0x41 && c <= 0x5A) || (c >= 0x61 && c <= 0x7A) { 28 } else if c == 0x20 || c == 0x0A { 15 } else { 60 } } else { 100 }
}

pub const fn tokens(s: &str) -> u32 {
    measure(s).0
}

pub const fn measure(s: &str) -> (u32, u32) {
    let (b, mut i, mut sum, mut from, mut most) = (s.as_bytes(), 0, 0u32, 0u32, 0u32);
    while i < b.len() {
        let c = b[i];
        if c == b'<' && i + 1 < b.len() && b[i + 1] == b'!' {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            i += 1;
            continue;
        }
        if c == b'#' && i > 0 && b[i - 1] == b'\n' && i + 2 < b.len() && b[i + 1] == b'#' && b[i + 2] == b' ' {
            if sum - from > most {
                most = sum - from;
            }
            from = sum;
        }
        if c < 0x80 {
            sum += weight(c as char);
        } else if c & 0xC0 != 0x80 {
            sum += 100;
        }
        i += 1;
    }
    if sum - from > most {
        most = sum - from;
    }
    (sum.div_ceil(100), most.div_ceil(100))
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
        let keys: Vec<&str> = crate::help::pages::parts(text).map(|p| p.key).collect();
        push(&format!("help {name}"), tokens(&crate::help::help(reg, &[name])?), if keys.is_empty() { *cap } else { crate::help::FRONT });
        for key in keys {
            push(&format!("help {name} {key}"), tokens(&crate::help::help(reg, &[name, key])?), crate::help::SECTION);
        }
    }
    let (most, name) = crate::types::heaviest(reg);
    push("help topics", tokens(&crate::help::help(reg, &["topics"])?), 0);
    push("longest signature", most, crate::help::API);
    for (task, asks, cap) in TASKS {
        let mut sum = 0;
        for a in *asks {
            let topic: Vec<&str> = a.split_whitespace().collect();
            sum += tokens(&crate::help::help(reg, &topic)?);
        }
        push(&format!("task: {task}"), sum, *cap);
    }
    out.push_str(&format!("Longest signature: {name}. Total change {:+} tokens\n", all - old));
    Ok(if plain { (list, bad) } else { (out, bad) })
}
