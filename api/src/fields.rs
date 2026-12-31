use crate::{Doc, StateDef};

fn split(pattern: &str) -> Vec<&str> {
    let (mut out, mut start, mut depth) = (Vec::new(), 0, 0i32);
    for (i, c) in pattern.char_indices() {
        match c {
            '<' => depth += 1,
            '>' => depth -= 1,
            '.' if depth == 0 => {
                out.push(&pattern[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(&pattern[start..]);
    out
}

pub fn matches(pattern: &str, path: &[String]) -> bool {
    split(pattern).iter().zip(path).all(|(p, s)| p.starts_with('<') || *p == s.as_str())
}

pub struct UnknownField {
    pub entity: String,
    pub component: &'static str,
    pub path: Vec<String>,
}

pub fn unknown(doc: &Doc, states: &[StateDef]) -> Vec<UnknownField> {
    let mut out = Vec::new();
    for (entity, path, _) in doc.lines() {
        let Some(s) = states.iter().find(|s| s.name == path[0]) else { continue };
        if path.len() > 1 && !s.fields.iter().any(|f| matches(f.path, &path[1..])) {
            out.push(UnknownField { entity, component: s.name, path: path[1..].to_vec() });
        }
    }
    out
}

fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut prev = row[0];
        row[0] = i;
        for j in 1..=b.len() {
            let cur = row[j];
            row[j] = (prev + usize::from(a[i - 1] != b[j - 1])).min(row[j] + 1).min(row[j - 1] + 1);
            prev = cur;
        }
    }
    row[b.len()]
}

pub fn similar(s: &StateDef, field: &str) -> Vec<&'static str> {
    s.fields.iter().map(|f| f.path).filter(|p| !p.starts_with('<')).filter(|p| {
        let head = split(p)[0];
        distance(head, field) <= 2 || head.contains(field) || field.contains(head)
    }).take(5).collect()
}
