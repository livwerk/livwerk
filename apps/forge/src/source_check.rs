use super::*;
use contract::{Change, Level, between};

pub(super) fn breaking(old: &[Value], new: &[Value]) -> Vec<String> {
    between(old, new).into_iter().filter(|c| c.level == Level::Major).map(|c| c.text).collect()
}

fn next(version: &str, level: Option<Level>) -> String {
    let core = version.split(['-', '+']).next().unwrap_or(version);
    let n: Vec<u64> = core.split('.').filter_map(|x| x.parse().ok()).collect();
    let [a, b, c] = [0, 1, 2].map(|i| n.get(i).copied().unwrap_or(0));
    match (level, a) {
        (Some(Level::Major), 0) => format!("0.{}.0", b + 1),
        (Some(Level::Major), _) => format!("{}.0.0", a + 1),
        (Some(Level::Minor), 1..) => format!("{a}.{}.0", b + 1),
        _ => format!("{a}.{b}.{}", c + 1),
    }
}

pub(super) fn release(before: &Catalog, now: &Catalog) -> Result<Vec<Value>> {
    let (mut rows, mut refused) = (Vec::new(), Vec::new());
    for (name, item) in now {
        let Some(old) = before.get(name) else { continue };
        let (have, want) = (old.version(), item.version());
        let changes = between(&old.cards, &item.cards);
        let text = |l: Level| changes.iter().filter(|c: &&Change| c.level == l).map(|c| c.text.clone()).collect::<Vec<_>>();
        let (major, minor) = (text(Level::Major), text(Level::Minor));
        if resolve::newer(have, want) { return Err(bad(format!("{name} {want} is older than the published {have}"))); }
        if !major.is_empty() && resolve::fits(want, have) {
            refused.push(format!("{name} {want} breaks models made with {have}:\n  {}\n  Release it as {}, or keep the old parameters, sockets, joints and piece names working", major.join("\n  "), next(have, Some(Level::Major))));
            continue;
        }
        let small = have.split('.').take(2).eq(want.split('.').take(2)) && !have.starts_with("0.");
        let note = if have == want && (!minor.is_empty() || old.files != item.files) { Some(format!("{want} already exists with other contents; raise the version to {} before publishing", next(have, if minor.is_empty() { None } else { Some(Level::Minor) }))) }
            else if !minor.is_empty() && small { Some(format!("adds features; {} says so better than {want}", next(have, Some(Level::Minor)))) } else { None };
        rows.push(json!({"name":name,"from":have,"to":want,"breaking":major,"added":minor,"note":note}));
    }
    if refused.is_empty() { return Ok(rows); }
    Err(bad(refused.join("\n")).hint("The comparison uses the registry file being replaced. If that version was never published, pass --against none"))
}
