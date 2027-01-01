use crate::audit::cm;
use crate::runout::OWN;
use crate::script::Core;
use crate::voice::cry;
use engine_api::Value;
use std::path::{Path, absolute};

pub const JOINED: &str = "For intentional intersections or welds, set through: true or combine the parts with union";

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

fn flaws(l: &[Value], src: &str) -> Option<String> {
    let mut kinds: Vec<(&str, usize)> = Vec::new();
    for i in l.iter().filter(|i| i.is_object()) {
        let k = text(&i["kind"]);
        match kinds.iter_mut().find(|x| x.0 == k) {
            Some(x) => x.1 += 1,
            None => kinds.push((k, 1)),
        }
    }
    let each = kinds.iter().map(|(k, n)| format!("{k} {n}")).chain(l.iter().filter_map(Value::as_str).map(String::from)).collect::<Vec<_>>().join("、");
    (!kinds.is_empty()).then(|| format!("Issues: {each}. Details and fixes: livwerk ask {src}"))
}

fn flaw(i: &Value) -> String {
    let deep = ["deep", "gap"].iter().find_map(|k| i[*k].as_f64()).map_or(String::new(), |d| format!(" {}", cm(d as f32)));
    let with = i["with"].as_str().map_or(String::new(), |b| format!(" ↔ {b}"));
    let line = i["line"].as_str().map_or(String::new(), |l| format!(",{l}"));
    match i["text"].as_str() {
        Some(t) => format!("  {}:{t}{line}", text(&i["kind"])),
        None => format!("  {} {}{with}{deep}{line}", text(&i["kind"]), text(&i["who"])),
    }
}

fn made(report: &Value, dir: &Path) -> String {
    let root = absolute(dir).unwrap_or_else(|_| dir.to_path_buf());
    let own = |f: &str| dir.join(f).display().to_string().replace('\\', "/");
    let shown: Vec<String> = report["files"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|f| !f.contains(".film")).map(|f| Path::new(f).strip_prefix(&root).map_or(f.to_string(), |r| own(&r.to_string_lossy()))).collect();
    let more = if shown.len() > 5 { format!(" ({} total)", shown.len()) } else { String::new() };
    let mut l = Vec::new();
    if !shown.is_empty() {
        l.push(format!("Renders: {}{more}", shown[..shown.len().min(5)].join("、")));
    }
    for (what, f) in [("Inspection", OWN[1]), ("Model", OWN[0]), ("Model", OWN[4])] {
        if dir.join(f).is_file() {
            l.push(format!("{what} {}", own(f)));
        }
    }
    l.join(";")
}

pub fn tell(core: &Core, report: &Value, dir: &Path, src: &str) {
    if core.json {
        return;
    }
    let none = Vec::new();
    let l = report["issues"].as_array().unwrap_or(&none);
    let flaws = flaws(l, src);
    if core.quiet {
        flaws.into_iter().for_each(|t| cry!("{t}"));
        return;
    }
    let size = report["size"].as_array().into_iter().flatten().filter_map(Value::as_f64).map(|x| format!("{x:.2}")).collect::<Vec<_>>().join(" × ");
    cry!("{} triangles, {} objects, {size} m, {:.1} s", report["tris"], report["objects"].as_array().map_or(0, Vec::len), report["ms"].as_f64().unwrap_or(0.0) / 1000.0);
    cry!("{}", made(report, dir));
    let changes: Vec<&str> = report["changes"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    if !changes.is_empty() {
        cry!("Changes since last run:\n  {}", changes.join("\n  "));
    }
    for w in report["warnings"].as_array().into_iter().flatten().filter_map(Value::as_str).take(4) {
        cry!("Warning: {}", w.chars().take(240).collect::<String>());
    }
    match flaws {
        Some(t) => {
            cry!("{t}");
            l.iter().filter(|i| i.is_object()).take(3).for_each(|i| cry!("{}", flaw(i)));
            if l.iter().any(|i| i["kind"] == "Intersection") {
                cry!("  {JOINED}");
            }
        }
        None if report["issues"].is_array() => cry!("No issues"),
        None => {}
    }
}
