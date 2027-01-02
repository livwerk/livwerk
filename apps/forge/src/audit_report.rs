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

fn raised(out: &mut Vec<Issue>, r: &Rule) {
    let w = r.w;
    let loose = |i: u32| r.afloat.contains(&i) || r.through.contains(&i) || clear(r.st, &w.ids[w.nodes[i as usize].id as usize]);
    let (low, size) = (w.lo[1], sub(w.hi, w.lo));
    let feet: Vec<V3> = w.nodes.iter().filter(|n| n.put.lo[1] < low + 0.001).map(|n| mul(add(n.put.lo, n.put.hi), 0.5)).collect();
    let wide = |k: usize| feet.iter().map(|p| p[k]).fold(f32::MIN, f32::max) - feet.iter().map(|p| p[k]).fold(f32::MAX, f32::min);
    if low > 0.01 && low < size[1] * 0.6 && (3..=12).contains(&feet.len()) && [0, 2].iter().all(|k| wide(*k) > size[*k] * 0.3) && !(0..w.nodes.len() as u32).any(loose) {
        let all: Vec<u32> = (0..w.nodes.len() as u32).collect();
        let name = w.sum(&all);
        out.push(Issue { kind: "Above the ground", who: vec![name], text: format!("Everything stands {} above the ground, which is at height 0", cm(low)), at: [feet[0][0], low, feet[0][2]], reach: size[1] * 0.3, weight: 90.0, fix: Some([0.0, -low, 0.0]), hot: [all, Vec::new()], ..Default::default() });
    }
}
