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

fn strange(out: &mut Vec<Issue>, r: &Rule) {
    let w = r.w;
    let loose = |i: u32| r.afloat.contains(&i) || r.through.contains(&i) || clear(r.st, &w.ids[w.nodes[i as usize].id as usize]);
    let mut l: Vec<(f32, u32)> = w.nodes.iter().enumerate().map(|(i, n)| (dist(n.put.lo, n.put.hi), i as u32)).collect();
    l.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut rest = vec![([f32::MAX; 3], [f32::MIN; 3]); l.len() + 1];
    for k in (0..l.len()).rev() {
        let p = &w.nodes[l[k].1 as usize].put;
        rest[k] = (vmin(rest[k + 1].0, p.lo), vmax(rest[k + 1].1, p.hi));
    }
    let wild = (1..=l.len() / 2).find(|k| {
        let (lo, hi) = rest[*k];
        let mid = mul(add(lo, hi), 0.5);
        l[k - 1].0 > dist(lo, hi) * 12.0 && l[..*k].iter().all(|x| {
            let p = &w.nodes[x.1 as usize].put;
            !loose(x.1) && (0..3).all(|a| p.lo[a] < hi[a] && p.hi[a] > lo[a]) && (p.within(mid) || p.hit(mid, [0.0, -1.0, 0.0], 0.0, 1e9).is_none())
        })
    });
    if let Some(k) = wild {
        let big: Vec<u32> = l[..k].iter().map(|x| x.1).collect();
        let (name, whole) = (w.name(big[0] as usize).to_string(), dist(rest[k].0, rest[k].1));
        out.retain(|i| !big.iter().any(|b| i.who.iter().chain(&i.by).any(|n| n == w.name(*b as usize))));
        let text = format!("{name} is {} across, but the other {} pieces together only {}. Check its numbers, they are in meters", cm(l[0].0), l.len() - k, cm(whole));
        out.push(Issue { kind: "Unexpected scale", who: vec![name], text, at: mul(add(rest[k].0, rest[k].1), 0.5), reach: whole, weight: 200.0, hot: [big, Vec::new()], ..Default::default() });
        return;
    }
    let (low, size) = (w.lo[1], sub(w.hi, w.lo));
    let feet: Vec<V3> = w.nodes.iter().filter(|n| n.put.lo[1] < low + 0.001).map(|n| mul(add(n.put.lo, n.put.hi), 0.5)).collect();
    let wide = |k: usize| feet.iter().map(|p| p[k]).fold(f32::MIN, f32::max) - feet.iter().map(|p| p[k]).fold(f32::MAX, f32::min);
    if low > 0.01 && low < size[1] * 0.6 && (3..=12).contains(&feet.len()) && [0, 2].iter().all(|k| wide(*k) > size[*k] * 0.3) && !(0..w.nodes.len() as u32).any(loose) {
        let all: Vec<u32> = (0..w.nodes.len() as u32).collect();
        let name = w.sum(&all);
        out.push(Issue { kind: "Above the ground", who: vec![name], text: format!("Everything stands {} above the ground, which is at height 0", cm(low)), at: [feet[0][0], low, feet[0][2]], reach: size[1] * 0.3, weight: 90.0, fix: Some([0.0, -low, 0.0]), hot: [all, Vec::new()], ..Default::default() });
    }
}
