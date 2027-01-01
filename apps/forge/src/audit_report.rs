pub fn merged(l: Vec<Issue>) -> Vec<(Issue, usize)> {
    let plain = |s: &str| s.split('.').map(|s| bare(s).trim_end_matches(|c: char| c.is_ascii_digit())).collect::<Vec<_>>().join(".");
    let mut seen: BTreeMap<(&str, String, String), usize> = BTreeMap::new();
    let mut out: Vec<(Issue, usize)> = Vec::new();
    for i in l {
        let (a, b) = (i.who.first().map_or(String::new(), |s| plain(s)), i.by.as_deref().map_or(String::new(), plain));
        let key = if i.kind == "Floating" { (i.kind, a, String::new()) } else { (i.kind, a.clone().min(b.clone()), a.max(b)) };
        match seen.get(&key) {
            Some(k) => out[*k].1 += 1,
            None => {
                seen.insert(key, out.len());
                out.push((i, 0));
            }
        }
    }
    out
}

pub fn worded(i: &Issue, same: usize) -> String {
    let fix = i.fix.filter(|_| i.kind != "Detached fragment").map_or(String::new(), |f| format!(": {}", shift(f)));
    let more = if same > 0 { format!(" ({same} similar issues)") } else { String::new() };
    format!("{}{fix}{more}", i.text)
}
