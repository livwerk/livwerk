const CELLS: usize = 6_000_000;

fn pairs(a: &[&str], b: &[&str]) -> Vec<Option<usize>> {
    let mut out = vec![None; a.len()];
    let head = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let tail = a[head..].iter().rev().zip(b[head..].iter().rev()).take_while(|(x, y)| x == y).count();
    for (i, slot) in out.iter_mut().enumerate().take(head) { *slot = Some(i); }
    for k in 1..=tail { out[a.len() - k] = Some(b.len() - k); }
    let (x, y) = (&a[head..a.len() - tail], &b[head..b.len() - tail]);
    let wide = y.len() + 1;
    if x.is_empty() || y.is_empty() || (x.len() + 1).saturating_mul(wide) > CELLS { return out; }
    let mut best = vec![0u32; (x.len() + 1) * wide];
    for i in (0..x.len()).rev() {
        for j in (0..y.len()).rev() {
            best[i * wide + j] = if x[i] == y[j] { best[(i + 1) * wide + j + 1] + 1 } else { best[(i + 1) * wide + j].max(best[i * wide + j + 1]) };
        }
    }
    let (mut i, mut j) = (0, 0);
    while i < x.len() && j < y.len() {
        if x[i] == y[j] {
            out[head + i] = Some(head + j);
            (i, j) = (i + 1, j + 1);
        } else if best[(i + 1) * wide + j] >= best[i * wide + j + 1] { i += 1 } else { j += 1 }
    }
    out
}

fn lines(text: &str) -> Vec<&str> { text.split_inclusive('\n').collect() }

pub(super) fn merge(base: &str, local: &str, next: &str) -> Result<String, usize> {
    let (base, local, next) = (lines(base), lines(local), lines(next));
    let (ours, theirs) = (pairs(&base, &local), pairs(&base, &next));
    let (mut i, mut j, mut k) = (0, 0, 0);
    let mut out = String::new();
    loop {
        let stop = (i..base.len()).find(|&n| ours[n].is_some() && theirs[n].is_some()).unwrap_or(base.len());
        let (to_j, to_k) = if stop < base.len() { (ours[stop].unwrap(), theirs[stop].unwrap()) } else { (local.len(), next.len()) };
        let (was, a, b) = (&base[i..stop], &local[j..to_j], &next[k..to_k]);
        let chosen = if a == was || a == b { b } else if b == was { a } else { return Err(j + 1) };
        chosen.iter().for_each(|s| out.push_str(s));
        if stop == base.len() { return Ok(out); }
        out.push_str(base[stop]);
        (i, j, k) = (stop + 1, to_j + 1, to_k + 1);
    }
}

pub(super) fn diff(path: &str, old: &str, new: &str) -> String {
    let (a, b) = (lines(old), lines(new));
    let links = pairs(&a, &b);
    let mut rows: Vec<(char, &str)> = Vec::new();
    let mut j = 0;
    for (i, line) in a.iter().enumerate() {
        match links[i] {
            Some(to) => {
                b[j..to].iter().for_each(|s| rows.push(('+', s)));
                rows.push((' ', line));
                j = to + 1;
            }
            None => rows.push(('-', line)),
        }
    }
    b[j..].iter().for_each(|s| rows.push(('+', s)));
    let near = |n: usize| rows[n.saturating_sub(2)..(n + 3).min(rows.len())].iter().any(|r| r.0 != ' ');
    let mut out = format!("--- {path}\n+++ {path}\n");
    let mut gap = true;
    for (n, (mark, line)) in rows.iter().enumerate() {
        if !near(n) { gap = true; continue; }
        if gap { out.push_str("@@\n"); }
        gap = false;
        out.push(*mark);
        out.push_str(line.trim_end_matches(['\r', '\n']));
        out.push('\n');
    }
    out
}
