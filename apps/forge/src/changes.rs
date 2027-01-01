use crate::compare::{Found, Side, draw, find};
use crate::script::Core;
use crate::space::{World, bare};
use crate::stage::Stage;
use engine_api::{ApiError, Value, json};
use std::collections::BTreeMap;

pub struct Row {
    pub mark: char,
    pub path: String,
    pub text: String,
}

fn short(v: &Value) -> String {
    let s = match v {
        Value::String(s) => s.clone(),
        Value::Null => "unset".into(),
        Value::Number(n) => n.as_f64().map_or(n.to_string(), |x| format!("{}", (x * 1e4).round() / 1e4)),
        Value::Array(l) => format!("[{}]", l.iter().map(short).collect::<Vec<_>>().join(", ")),
        v => v.to_string(),
    };
    if s.chars().count() > 44 { format!("{}…", s.chars().take(43).collect::<String>()) } else { s }
}

fn keyed(m: &Value) -> BTreeMap<&str, &Value> {
    m["parts"].as_array().into_iter().flatten().filter_map(|p| Some((p["path"].as_str()?, p))).collect()
}

fn above<'a>(path: &str, l: &BTreeMap<&'a str, &'a Value>) -> bool {
    crate::space::heads(path).skip(1).any(|h| l.contains_key(h))
}

fn apart(x: &Value, y: &Value, at: String, out: &mut Vec<String>) {
    match (x, y) {
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => a.iter().zip(b).enumerate().for_each(|(i, (p, q))| apart(p, q, format!("{at}[{i}]"), out)),
        (Value::Object(a), Value::Object(b)) if a.keys().eq(b.keys()) => a.iter().zip(b).for_each(|((k, p), (_, q))| apart(p, q, format!("{at}.{k}"), out)),
        _ if x != y => out.push(format!("{at} {} → {}", short(x), short(y))),
        _ => {}
    }
}

fn told(k: &str, x: &Value, y: &Value) -> String {
    let (a, b) = (short(x), short(y));
    if a != b && !a.ends_with('…') && !b.ends_with('…') {
        return format!("{k} {a} → {b}");
    }
    let mut l = Vec::new();
    apart(x, y, k.to_string(), &mut l);
    let many = l.len();
    format!("{}{}", l[..many.min(3)].join(", "), if many > 3 { format!(" and {} more values", many - 3) } else { String::new() })
}

fn fields(old: &Value, new: &Value, what: &str, path: &str, out: &mut Vec<Row>) {
    let (a, b) = (old[what].as_object(), new[what].as_object());
    let names: std::collections::BTreeSet<&String> = a.into_iter().chain(b).flat_map(|m| m.keys()).collect();
    for k in names {
        let (x, y) = (&old[what][k], &new[what][k]);
        if x != y {
            out.push(Row { mark: '~', path: path.into(), text: told(k, x, y) });
        }
    }
}

pub fn rows(old: &Value, new: &Value, f: &Found) -> Vec<Row> {
    let (a, b) = (keyed(old), keyed(new));
    let mut out = Vec::new();
    let gone: BTreeMap<&str, &Value> = a.iter().filter(|x| !b.contains_key(x.0)).map(|(k, v)| (*k, *v)).collect();
    let fresh: BTreeMap<&str, &Value> = b.iter().filter(|x| !a.contains_key(x.0)).map(|(k, v)| (*k, *v)).collect();
    fresh.keys().filter(|k| !above(k, &fresh)).for_each(|k| out.push(Row { mark: '+', path: k.to_string(), text: String::new() }));
    gone.keys().filter(|k| !above(k, &gone)).for_each(|k| out.push(Row { mark: '-', path: k.to_string(), text: String::new() }));
    let mut told: std::collections::BTreeSet<&str> = Default::default();
    for (k, y) in &b {
        let Some(x) = a.get(k) else { continue };
        let was = out.len();
        fields(x, y, "made", k, &mut out);
        fields(x, y, "params", k, &mut out);
        if x["mat"][1] != y["mat"][1] {
            let (m, n) = (short(&x["mat"][0]), short(&y["mat"][0]));
            out.push(Row { mark: '~', path: k.to_string(), text: if m == n { format!("material {m} settings changed") } else { format!("material {m} → {n}") } });
        }
        if x["steps"] != y["steps"] {
            out.push(Row { mark: '~', path: k.to_string(), text: "modeling steps changed".into() });
        }
        if out.len() > was {
            told.insert(k);
        }
    }
    let same = |k: &str| crate::space::heads(k).find_map(|h| a.get(h).zip(b.get(h))).is_some_and(|(x, y)| !(x["made"].is_null() && x["steps"].is_null()) && x["made"] == y["made"] && x["steps"] == y["steps"]);
    for (k, v) in f.changed.iter().filter(|x| !crate::space::heads(&x.0).any(|h| told.contains(h)) && a.contains_key(x.0.as_str()) && !(x.1.is_null() && same(&x.0))) {
        out.push(Row { mark: '~', path: k.clone(), text: if v.is_null() { "shape changed".into() } else { format!("size {} → {}", short(&v["was"]), short(&v["now"])) } });
    }
    for (k, v) in &f.moved {
        out.push(Row { mark: '~', path: k.clone(), text: format!("moved {}", short(v)) });
    }
    out
}

pub fn fits(rule: &str, path: &str) -> bool {
    let want: Vec<&str> = rule.split('.').map(str::trim).filter(|w| !w.is_empty()).collect();
    let have: Vec<&str> = path.split('.').collect();
    let one = |w: &str, h: &str| {
        let h = if w.contains('#') { h } else { bare(h) };
        match w.split_once('*') { None => w == h, Some((a, b)) => h.len() + 1 >= w.len() && h.starts_with(a) && h.ends_with(b) }
    };
    let (want, open) = match want.split_last() { Some((l, r)) if *l == "*" || *l == "**" => (r, true), _ => (&want[..], false) };
    (0..have.len()).any(|i| {
        let rest = &have[i..];
        rest.len() >= want.len() + open as usize && want.iter().zip(rest).all(|(w, h)| one(w, h))
    })
}

pub fn text(l: &[Row]) -> Vec<String> {
    let mut each: Vec<(&str, char, Vec<&str>)> = Vec::new();
    for r in l {
        match each.last_mut().filter(|x| x.0 == r.path && x.1 == r.mark) {
            Some(x) => x.2.push(&r.text),
            None => each.push((&r.path, r.mark, vec![&r.text])),
        }
    }
    let mut out: Vec<(String, String, char, usize)> = Vec::new();
    for (path, mark, what) in each {
        let plain = path.split('.').map(bare).collect::<Vec<_>>().join(".");
        let more = what.len().saturating_sub(2);
        let text = format!("{}{}", what[..what.len().min(2)].join("; "), if more > 0 { format!("; {more} more") } else { String::new() });
        match out.iter_mut().find(|x| x.0 == plain && x.1 == text && x.2 == mark) {
            Some(x) => x.3 += 1,
            None => out.push((plain, text, mark, 1)),
        }
    }
    let many = out.len();
    let mut l: Vec<String> = out.into_iter().take(24).map(|(p, t, m, n)| format!("{m} {p}{}{}", if n > 1 { format!(" ×{n}") } else { String::new() }, if t.is_empty() { String::new() } else { format!("  {t}") })).collect();
    if many > 24 {
        l.push(format!("… {} more", many - 24));
    }
    l
}

pub fn diff(now: &Core, src: &str, want: &str, out: Option<&str>, allow: &[String], extra: &[&dyn engine_api::Plugin]) -> Result<(String, i32), ApiError> {
    let (step, old) = crate::talk::former(now, src, want, extra)?;
    let old = old.borrow();
    let two = [old.ctx.get::<Stage>(), now.ctx.get::<Stage>()];
    let worlds = two.map(World::of);
    let side = |k: usize| Side { st: two[k], w: &worlds[k] };
    let found = find(&side(0), &side(1));
    let l = rows(&old.manifest, &now.manifest, &found);
    let mut told = vec![format!("Compared with step {step}: {}", if l.is_empty() { "no changes".into() } else { format!("{} change{}", l.len(), if l.len() > 1 { "s" } else { "" }) })];
    told.extend(text(&l));
    if let Some(p) = out {
        let scenes = two.map(|st| crate::scene::RScene::quick(st, &st.objs.keys().cloned().collect::<Vec<_>>()));
        crate::cmd_io::save_png(std::path::Path::new(p), &draw(&side(0), &side(1), [&scenes[0], &scenes[1]], &found))?;
        told.push(format!("Comparison image {p} (green added, red removed, orange changed, blue moved, gray unchanged)"));
    }
    let odd: Vec<Row> = if allow.is_empty() { Vec::new() } else { l.into_iter().filter(|r| !allow.iter().any(|a| fits(a, &r.path))).collect() };
    if odd.is_empty() {
        return Ok((told.join("\n"), 0));
    }
    told.push(format!("Outside the allowed parts ({}):", allow.join(", ")));
    told.extend(text(&odd));
    Ok((told.join("\n"), 3))
}

pub fn since(core: &Core, src: &str) -> Vec<String> {
    let now = json!({"vars": core.vars, "man": core.manifest});
    let Some(old) = crate::steps::last(src, &now).filter(|o| o["vars"] == now["vars"]) else { return Vec::new() };
    let none = Found::default();
    let l = rows(&old["man"], &now["man"], &none);
    let many = text(&l);
    if many.is_empty() || l.len() * 2 > keyed(&now["man"]).len().max(6) { Vec::new() } else { many.into_iter().take(6).collect() }
}
