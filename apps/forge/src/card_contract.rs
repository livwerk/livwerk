use super::{Value, json};

#[derive(Clone, Copy, PartialEq, PartialOrd, Debug)]
pub(super) enum Level { Minor, Major }

pub(super) struct Change {
    pub level: Level,
    pub text: String,
}

#[derive(Default)]
struct Diff(Vec<Change>);

impl Diff {
    fn major(&mut self, text: String) { self.0.push(Change { level: Level::Major, text }); }
    fn minor(&mut self, text: String) { self.0.push(Change { level: Level::Minor, text }); }
}

fn show(v: &Value) -> String {
    match v {
        Value::Null => "none".into(),
        Value::Number(n) => n.as_f64().map_or(n.to_string(), |x| format!("{}", (x * 1e6).round() / 1e6)),
        Value::Array(a) => a.iter().map(show).collect::<Vec<_>>().join(", "),
        Value::String(s) => s.clone(),
        v => v.to_string(),
    }
}

fn mm(x: f64) -> String { format!("{} mm", (x * 1e6).round() / 1e3) }

fn rows<'a>(old: &'a Value, new: &'a Value) -> impl Iterator<Item = (&'a String, &'a Value, Option<&'a Value>)> {
    old.as_object().into_iter().flatten().map(move |(k, v)| (k, v, new.get(k)))
}

fn added(d: &mut Diff, what: &str, old: &Value, new: &Value) {
    let fresh: Vec<&str> = new.as_object().into_iter().flatten().map(|x| x.0.as_str()).filter(|k| old.get(k).is_none()).collect();
    if !fresh.is_empty() { d.minor(format!("new {what}{} {}", if fresh.len() > 1 { "s" } else { "" }, fresh.join(", "))); }
}

fn range(d: &mut Diff, who: &str, old: (Option<f64>, Option<f64>), new: (Option<f64>, Option<f64>), unit: &str) {
    let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
    let unit = if unit.is_empty() { String::new() } else { format!(" {unit}") };
    for (word, a, b, tight) in [("minimum", old.0, new.0, 1.0), ("maximum", old.1, new.1, -1.0)] {
        let say = |x: Option<f64>| x.map_or("none".into(), |x| format!("{}{unit}", show(&json!(x))));
        let text = || format!("{who} {word} {} → {}", say(a), say(b));
        match (a, b) {
            (Some(x), Some(y)) if near(x, y) => {}
            (None, None) => {}
            (Some(x), Some(y)) if (y - x) * tight > 0.0 => d.major(format!("{}: {} tighter", text(), show(&json!((y - x).abs())) + &unit)),
            (None, Some(_)) => d.major(text()),
            _ => d.minor(text()),
        }
    }
}

fn ends(v: &Value) -> (Option<f64>, Option<f64>) { (v["min"].as_f64(), v["max"].as_f64()) }

fn params(d: &mut Diff, old: &Value, new: &Value) {
    for (k, a, b) in rows(old, new) {
        let Some(b) = b else { d.major(format!("parameter {k} is gone")); continue };
        let who = format!("parameter {k}");
        let plain = |t: &Value| if t == "int" || t == "number" { "number".to_owned() } else { show(t) };
        if plain(&a["type"]) != plain(&b["type"]) { d.major(format!("{who} changed from {} to {}", show(&a["type"]), show(&b["type"]))); continue; }
        if a["type"] == "number" && b["type"] == "int" { d.major(format!("{who} now takes whole steps of {}", show(&b["step"]))); }
        range(d, &who, ends(a), ends(b), b["unit"].as_str().unwrap_or(""));
        let (was, now) = (a["of"].as_array(), b["of"].as_array());
        if let (Some(was), Some(now)) = (was, now) {
            let lost: Vec<String> = was.iter().filter(|x| !now.contains(x)).map(show).collect();
            if !lost.is_empty() && b.get("ofCount").is_none() { d.major(format!("{who} no longer offers {}", lost.join(", "))); }
            let fresh: Vec<String> = now.iter().filter(|x| !was.contains(x)).map(show).collect();
            if !fresh.is_empty() { d.minor(format!("{who} also offers {}", fresh.join(", "))); }
        }
        if a["default"] != b["default"] { d.minor(format!("{who} default {} → {}", show(&a["default"]), show(&b["default"]))); }
    }
    added(d, "parameter", old, new);
}

fn slots(d: &mut Diff, old: &Value, new: &Value) {
    for (k, a, b) in rows(old, new) {
        let Some(b) = b else { d.major(format!("slot {k} is gone")); continue };
        if a["type"] != b["type"] { d.major(format!("slot {k} takes {} instead of {}", show(&b["type"]), show(&a["type"]))); }
        for (p, v) in b["match"].as_object().into_iter().flatten() {
            let was = &a["match"][p.as_str()];
            if was != v { d.major(format!("slot {k} requires {p} {} instead of {}", show(v), if was.is_null() { "any".into() } else { show(was) })); }
        }
        if let Some(lost) = a["match"].as_object().and_then(|m| m.keys().find(|p| b["match"].get(p.as_str()).is_none())) { d.minor(format!("slot {k} no longer requires {lost}")); }
    }
    added(d, "slot", old, new);
}

fn sockets(d: &mut Diff, old: &Value, new: &Value) {
    for (k, a, b) in rows(old, new) {
        let Some(b) = b else { d.major(format!("socket {k} is gone")); continue };
        let holes = |v: &Value| v["holes"].as_u64().unwrap_or(0);
        let who = format!("socket {k}");
        if holes(a) != holes(b) {
            d.major(format!("{who} has {} mounting holes instead of {}", holes(b), holes(a)));
        } else {
            let list = |v: &Value| v["spacing"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect::<Vec<_>>();
            if let Some((x, y)) = list(a).into_iter().zip(list(b)).max_by(|p, q| (p.0 - p.1).abs().total_cmp(&(q.0 - q.1).abs())).filter(|p| (p.0 - p.1).abs() > 1e-5) {
                d.major(format!("{who} hole spacing {} → {}, difference {}", mm(x), mm(y), mm((x - y).abs())));
            }
        }
        if let (Some(x), Some(y)) = (a["bore"].as_f64(), b["bore"].as_f64()) {
            if y < x - 1e-6 { d.major(format!("{who} holes {} → {}, {} narrower", mm(x), mm(y), mm(x - y))); } else if y > x + 1e-6 { d.minor(format!("{who} holes {} → {}", mm(x), mm(y))); }
        }
        let way = |v: &Value| [0, 1, 2].map(|i| v["facing"][i].as_f64().unwrap_or(0.0));
        if way(a).iter().zip(way(b)).map(|(x, y)| x * y).sum::<f64>() < 0.999 && a["facing"].is_array() { d.major(format!("{who} faces [{}] instead of [{}]", show(&b["facing"]), show(&a["facing"]))); }
        let pair = |v: &Value| (v[0].as_f64(), v[1].as_f64());
        range(d, &format!("{who} size"), pair(&a["size"]), pair(&b["size"]), "m");
        if a["depth"].as_f64().unwrap_or(0.0) > b["depth"].as_f64().unwrap_or(0.0) + 1e-6 { d.major(format!("{who} depth {} → {} m", show(&a["depth"]), show(&b["depth"]))); }
    }
    added(d, "socket", old, new);
}

fn joints(d: &mut Diff, old: &Value, new: &Value) {
    for (k, a, b) in rows(old, new) {
        let Some(b) = b else { d.major(format!("joint {k} is gone; models that open it would close")); continue };
        if a["kind"] != b["kind"] { d.major(format!("joint {k} is a {} instead of a {}", show(&b["kind"]), show(&a["kind"]))); continue; }
        let pair = |v: &Value| (v["range"][0].as_f64(), v["range"][1].as_f64());
        range(d, &format!("joint {k}"), pair(a), pair(b), a["unit"].as_str().unwrap_or(""));
    }
    added(d, "joint", old, new);
}

fn goals(d: &mut Diff, old: &Value, new: &Value) {
    for (k, a, b) in rows(old, new) {
        let Some(b) = b else { d.major(format!("goal {k} is gone")); continue };
        if a["unit"] != b["unit"] { d.major(format!("goal {k} is measured in {} instead of {}", show(&b["unit"]), show(&a["unit"]))); }
        let lost: Vec<String> = a["by"].as_array().into_iter().flatten().filter(|x| !b["by"].as_array().is_some_and(|l| l.contains(x))).map(show).collect();
        if !lost.is_empty() { d.major(format!("goal {k} is no longer changed by {}", lost.join(", "))); }
        if let (Some(x), Some(y)) = (a["value"].as_f64(), b["value"].as_f64()) && (x - y).abs() > 1e-5 { d.minor(format!("goal {k} measures {} → {} by default", show(&a["value"]), show(&b["value"]))); }
    }
    added(d, "goal", old, new);
}

fn names<'a>(v: &'a Value, key: &str) -> Vec<&'a str> { v[key].as_array().into_iter().flatten().filter_map(Value::as_str).collect() }

fn lost(d: &mut Diff, what: &str, tail: &str, old: Vec<&str>, new: &[&str]) {
    let gone: Vec<&str> = old.into_iter().filter(|x| !new.contains(x)).collect();
    if gone.is_empty() { return; }
    let more = if gone.len() > 6 { format!(" and {} more", gone.len() - 6) } else { String::new() };
    d.major(format!("{what}{} {}{more} {} gone{tail}", if gone.len() > 1 { "s" } else { "" }, gone[..gone.len().min(6)].join(", "), if gone.len() > 1 { "are" } else { "is" }));
}

fn compare(old: &Value, new: &Value) -> Vec<Change> {
    let mut d = Diff::default();
    match (old["provide"].as_str(), new["provide"].as_str()) {
        (Some(a), b) if b != Some(a) => d.major(format!("provides {} instead of {a}", b.unwrap_or("no interface"))),
        (None, Some(b)) => d.minor(format!("now provides {b}")),
        _ => {}
    }
    params(&mut d, &old["params"], &new["params"]);
    lost(&mut d, "preset", "", names(old, "presets"), &names(new, "presets"));
    slots(&mut d, &old["slots"], &new["slots"]);
    let (a, b) = (&old["contract"], &new["contract"]);
    if a.is_null() || b.is_null() { return d.0; }
    sockets(&mut d, &a["sockets"], &b["sockets"]);
    joints(&mut d, &a["joints"], &b["joints"]);
    goals(&mut d, &a["goals"], &b["goals"]);
    lost(&mut d, "anchor", "", names(a, "anchors"), &names(b, "anchors"));
    if b.get("partCount").is_none() { lost(&mut d, "piece", "; changes made to it in existing models would be lost", names(a, "parts"), &names(b, "parts")); }
    if a["physics"] != b["physics"] { d.minor(format!("physics {} → {}", show(&a["physics"]), show(&b["physics"]))); }
    d.0
}

pub(super) fn between(old: &[Value], new: &[Value]) -> Vec<Change> {
    let mut out = Vec::new();
    for a in old {
        let key = &a["package"]["import"];
        let name = key.as_str().unwrap_or("?");
        match new.iter().find(|b| b["package"]["import"] == *key) {
            None => out.push(Change { level: Level::Major, text: format!("{name}: this export is gone") }),
            Some(b) => out.extend(compare(a, b).into_iter().map(|c| Change { level: c.level, text: format!("{name}: {}", c.text) })),
        }
    }
    for b in new.iter().filter(|b| !old.iter().any(|a| a["package"]["import"] == b["package"]["import"])) {
        out.push(Change { level: Level::Minor, text: format!("{}: new export", b["package"]["import"].as_str().unwrap_or("?")) });
    }
    out
}
