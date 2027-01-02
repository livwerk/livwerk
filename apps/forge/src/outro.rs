use crate::audit::cm;
use crate::runout::OWN;
use crate::script::Core;
use crate::voice::cry;
use engine_api::{Value, json};
use std::path::{Path, absolute};

const MOST: usize = 3;
const LISTED: usize = 12;
pub const JOINED: &str = "For intentional intersections or welds, set through: true or combine the parts with union";

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

fn counts(l: &[&Value]) -> String {
    let mut kinds: Vec<(&str, usize)> = Vec::new();
    for i in l {
        let k = text(&i["kind"]);
        match kinds.iter_mut().find(|x| x.0 == k) {
            Some(x) => x.1 += 1,
            None => kinds.push((k, 1)),
        }
    }
    kinds.iter().map(|(k, n)| format!("{k} {n}")).collect::<Vec<_>>().join(", ")
}

fn flaw(i: &Value) -> String {
    let kind = text(&i["kind"]);
    let line = i["line"].as_str().map_or(String::new(), |l| format!(" ({l})"));
    if let Some(t) = i["text"].as_str() {
        return format!("{kind}: {t}{line}");
    }
    let with = i["with"].as_str().map_or(String::new(), |b| format!(" {} {b}", if kind == "Intersection" { "↔" } else { "→" }));
    let deep = i["deep"].as_f64().map(|d| format!(", {}", cm(d as f32))).or_else(|| i["gap"].as_f64().map(|d| format!(", gap {}", cm(d as f32)))).unwrap_or_default();
    format!("{kind}: {}{with}{deep}{line}", text(&i["who"]))
}

fn grouped(n: u64) -> String {
    let s = n.to_string();
    s.char_indices().flat_map(|(i, c)| (i > 0 && (s.len() - i) % 3 == 0).then_some(',').into_iter().chain([c])).collect()
}

pub fn failed(n: usize) -> String {
    format!("{n} failed check{}", if n == 1 { "" } else { "s" })
}

pub fn objects(n: usize) -> String {
    format!("{n} object{}", if n == 1 { "" } else { "s" })
}

fn saved(report: &Value, dir: &Path) -> Vec<String> {
    let root = absolute(dir).unwrap_or_else(|_| dir.to_path_buf());
    let own = |f: &str| dir.join(f).display().to_string().replace('\\', "/");
    let extra = report["files"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|f| !f.contains(".film")).map(|f| Path::new(f).strip_prefix(&root).map_or(f.to_string(), |r| own(&r.to_string_lossy())));
    [OWN[0], OWN[4], OWN[1]].into_iter().filter(|f| dir.join(f).is_file()).map(own).chain(extra).collect()
}

fn issues(report: &Value) -> (Vec<&Value>, bool) {
    let l = || report["issues"].as_array().into_iter().flatten();
    (l().filter(|i| i.is_object()).collect(), l().any(Value::is_string))
}

fn filmed(report: &Value) -> Vec<&str> {
    report["film"]["issues"].as_array().into_iter().flatten().filter_map(Value::as_str).collect()
}

fn head(report: &Value, failed: usize) -> String {
    let (l, more) = issues(report);
    let n = l.len() + filmed(report).len();
    let mut out = Vec::new();
    if failed > 0 {
        out.push(self::failed(failed));
    }
    if n > 0 {
        out.push(format!("{n}{} issue{}", if more { "+" } else { "" }, if n > 1 { "s" } else { "" }));
    } else if !report["locked"].is_null() {
        out.push("locked parts changed".into());
    } else if failed == 0 {
        out.push(if report["issues"].is_array() { "OK" } else { "Built, not checked" }.into());
    }
    let size = report["size"].as_array().into_iter().flatten().filter_map(Value::as_f64).map(|x| format!("{x:.2}")).collect::<Vec<_>>().join(" × ");
    out.push(objects(report["objects"].as_array().map_or(0, Vec::len)));
    out.push(format!("{} tris", grouped(report["tris"].as_u64().unwrap_or(0))));
    out.push(format!("{size} m"));
    out.push(format!("{:.1} s", report["ms"].as_f64().unwrap_or(0.0) / 1000.0));
    out.join(" · ")
}

pub fn tell(core: &Core, report: &Value, dir: &Path, src: &str) {
    let (l, _) = issues(report);
    let mut out = Vec::new();
    if !core.quiet || !l.is_empty() || !filmed(report).is_empty() {
        out.push(head(report, core.failed_checks));
    }
    out.extend(l.iter().take(MOST).map(|i| flaw(i)));
    if l.len() > MOST {
        out.push(format!("… all: {}", counts(&l)));
    }
    if !l.is_empty() {
        out.push(format!("Fixes: livwerk ask {src}"));
    }
    let film = filmed(report);
    out.extend(film.iter().take(MOST).map(|t| format!("Film: {t}")));
    if film.len() > MOST {
        out.push(format!("… {} more in report.json", film.len() - MOST));
    }
    if !core.quiet {
        let warnings = report["warnings"].as_array().into_iter().flatten().filter_map(Value::as_str).take(4);
        out.extend(warnings.map(|w| format!("Warning: {}", w.chars().take(240).collect::<String>())));
        out.extend(report["note"].as_str().map(|n| format!("Note: {n}")));
        let changes: Vec<&str> = report["changes"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        if !changes.is_empty() {
            out.push(format!("Changes since last run:\n  {}", changes.join("\n  ")));
        }
        let files = saved(report, dir);
        let more = if files.len() > 7 { format!("  ({} files)", files.len()) } else { String::new() };
        out.push(format!("{}{more}", files[..files.len().min(7)].join("  ")));
    }
    out.iter().filter(|t| !t.is_empty()).for_each(|t| cry!("{t}"));
}

pub fn digest(core: &Core, report: &Value, dir: Option<&Path>, code: i32) -> Value {
    let mut out = json!({"ok": code == 0, "exit": code, "objects": report["objects"].as_array().map_or_else(|| report["objects"].clone(), |l| json!(l.len())), "ms": report["ms"]});
    if report["tris"].as_u64().is_some_and(|n| n > 0) {
        out["tris"] = report["tris"].clone();
        out["size"] = json!(report["size"].as_array().into_iter().flatten().filter_map(Value::as_f64).map(|x| (x * 1e4).round() / 1e4).collect::<Vec<_>>());
    }
    for k in ["error", "kept", "changes", "warnings", "locked", "budget", "film"] {
        let v = &report[k];
        if !v.is_null() && v.as_array().is_none_or(|l| !l.is_empty()) {
            out[k] = v.clone();
        }
    }
    if report["issues"].is_array() {
        let (l, more) = issues(report);
        out["issues"] = json!(l.iter().take(LISTED).collect::<Vec<_>>());
        if l.len() > LISTED || more {
            out["all_issues"] = json!(counts(&l));
        }
    }
    if !core.checks.is_empty() {
        out["checks"] = json!(core.checks);
    }
    let left = core.left();
    if !left.is_empty() {
        out["not_added"] = json!(left);
    }
    if let Some(dir) = dir {
        out["files"] = json!(saved(report, dir));
        out["report"] = json!(dir.join(OWN[2]).display().to_string().replace('\\', "/"));
    }
    out
}
