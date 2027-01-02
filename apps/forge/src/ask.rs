use crate::audit::{Issue, Kind, Rule, shift};
use crate::script::Core;
use crate::space::{World, bare};
use crate::stage::Stage;
use engine_api::{ApiError, Value, json};
use engine_core_mesh::v::*;
use std::collections::{BTreeMap, HashSet};

pub fn r(x: f32) -> f64 {
    let x = x as f64;
    let k = if x.abs() >= 10.0 { 1e2 } else if x.abs() >= 0.1 { 1e3 } else { 1e4 };
    (x * k).round() / k + 0.0
}

pub fn rv(v: V3) -> Value {
    json!(v.map(r))
}

pub fn find(w: &World, v: &Value) -> Result<Vec<u32>, ApiError> {
    let mut out: Vec<u32> = Vec::new();
    let l: Vec<&str> = match v {
        Value::Array(l) => l.iter().filter_map(Value::as_str).collect(),
        v => v.as_str().into_iter().collect(),
    };
    if l.is_empty() {
        return Err(ApiError::bad_args("Specify a part or name: scene.inspect(\"door\"), scene.distance(\"chair#2\", \"table\")"));
    }
    for q in l {
        let got = w.find(q);
        if got.is_empty() {
            return Err(ApiError::not_found(format!("No object named {q}. Available: {}", w.like(q).join(", "))));
        }
        out.extend(got);
    }
    out.sort();
    out.dedup();
    Ok(out)
}

pub fn span(w: &World, l: &[u32]) -> (V3, V3) {
    l.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(a, b), i| (vmin(a, w.nodes[*i as usize].put.lo), vmax(b, w.nodes[*i as usize].put.hi)))
}

pub fn way(v: V3) -> &'static str {
    let k = (0..3).max_by(|a, b| v[*a].abs().total_cmp(&v[*b].abs())).unwrap_or(1);
    [["right", "left"], ["down", "up"], ["back", "front"]][k][(v[k] > 0.0) as usize]
}

pub struct Near {
    pub d: f32,
    pub a: V3,
    pub b: V3,
    pub i: u32,
    pub j: u32,
}

pub fn nearest(w: &World, a: &[u32], b: &[u32], most: f32) -> Option<Near> {
    let of = |l: &[u32]| l.iter().map(|i| &w.nodes[*i as usize].put).collect::<Vec<_>>();
    crate::gap::closest(&of(a), &of(b), most).map(|n| Near { d: n.d, a: n.a, b: n.b, i: a[n.i], j: b[n.j] })
}

pub fn head(name: &str, deep: usize) -> &str {
    name.match_indices('.').nth(deep).map_or(name, |x| &name[..x.0])
}

fn kids(w: &World, l: &[u32]) -> Value {
    let top = w.sum(l);
    let deep = if l.iter().all(|i| w.name(*i as usize).starts_with(&top)) { top.matches('.').count() + 1 } else { 0 };
    let mut count: BTreeMap<String, HashSet<&str>> = BTreeMap::new();
    for i in l {
        let n = w.name(*i as usize);
        if let Some(seg) = n.split('.').nth(deep) {
            count.entry(bare(seg).to_string()).or_default().insert(head(n, deep));
        }
    }
    let mut l: Vec<(usize, String)> = count.into_iter().map(|(k, s)| (s.len(), k)).collect();
    l.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let many = l.len();
    let mut out: Vec<String> = l.into_iter().take(16).map(|(n, k)| if n > 1 { format!("{k}×{n}") } else { k }).collect();
    if many > 16 {
        out.push(format!("{many} types in total"));
    }
    json!(out)
}

fn inspect(w: &World, rule: &Rule, st: &Stage, l: &[u32]) -> Value {
    let (lo, hi) = span(w, l);
    let own: HashSet<u32> = l.iter().copied().collect();
    let mats: std::collections::BTreeSet<&String> = l.iter().filter_map(|i| st.objs.peek(&w.ids[w.nodes[*i as usize].id as usize])).flat_map(|o| &o.mesh.mats).collect();
    let mut hold: BTreeMap<&str, (f32, &str)> = BTreeMap::new();
    for (a, b, m) in w.meets() {
        let (o, side) = match (own.contains(a), own.contains(b)) { (true, false) => (*b, m.side), (false, true) => (*a, -m.side), _ => continue };
        let mut n = [0.0; 3];
        n[(m.axis as usize).min(2)] = -side;
        let word = match rule.kind(*a, *b, m) { Kind::Clash => "Intersection", Kind::Hidden => "Buried", _ => way(n) };
        let deep = m.deep;
        hold.entry(w.name(o as usize)).and_modify(|x| if deep > x.0 { *x = (deep, word) }).or_insert((deep, word));
    }
    let many = hold.len();
    let mut hold: Vec<(&str, (f32, &str))> = hold.into_iter().collect();
    hold.sort_by(|a, b| b.1.0.total_cmp(&a.1.0));
    let touch: Vec<Value> = hold.into_iter().take(8).map(|(n, (d, s))| if d > 0.0 { json!([n, s, r(d)]) } else { json!([n, s]) }).collect();
    let whole = l.iter().map(|i| w.nodes[*i as usize].put.s.tris.len()).sum::<usize>();
    let mut j = json!({"who": w.sum(l), "size": rv(sub(hi, lo)), "lo": rv(lo), "hi": rv(hi), "tris": whole, "parts": kids(w, l), "mats": mats.len(), "touch": touch});
    if many > 8 {
        j["touching"] = json!(many);
    }
    if !l.iter().any(|i| rule.held[*i as usize]) {
        j["float"] = json!(true);
    }
    j
}

fn distance(w: &World, a: &[u32], b: &[u32]) -> Value {
    let (x, y): (HashSet<&u32>, HashSet<&u32>) = (a.iter().collect(), b.iter().collect());
    let (a, b): (Vec<u32>, Vec<u32>) = (a.iter().filter(|i| !y.contains(i)).copied().collect(), b.iter().filter(|i| !x.contains(i)).copied().collect());
    let Some(n) = nearest(w, &a, &b, f32::MAX) else { return Value::Null };
    let deep = w.meets().iter().filter(|(i, j, _)| x.contains(i) && y.contains(j) || x.contains(j) && y.contains(i)).map(|m| m.2.deep).fold(0f32, f32::max);
    let (p, q) = (span(w, &a), span(w, &b));
    let mid = sub(mul(add(q.0, q.1), 0.5), mul(add(p.0, p.1), 0.5));
    let mut j = json!({"gap": r(n.d), "from": rv(n.a), "to": rv(n.b), "side": way(if n.d > 1e-4 { sub(n.b, n.a) } else { mid }), "between": [w.name(n.i as usize), w.name(n.j as usize)]});
    if deep > 0.0 {
        j["deep"] = json!(r(deep));
    }
    j
}

pub fn neighbors(w: &World, l: &[u32], a: &Value) -> Value {
    let own: HashSet<u32> = l.iter().copied().collect();
    let top = w.sum(l);
    let deep = top.matches('.').count();
    let (lo, hi) = span(w, l);
    let most = a["within"].as_f64().map_or(dist(lo, hi) * 2.0 + 1.0, |x| x as f32);
    let mut by: BTreeMap<String, Vec<u32>> = BTreeMap::new();
    w.near(sub(lo, [most; 3]), add(hi, [most; 3]), |j| if !own.contains(&j) {
        let n = w.name(j as usize);
        let k = if deep > 0 && head(n, deep - 1) == head(&top, deep - 1) { deep } else { 0 };
        by.entry(head(n, k).to_string()).or_default().push(j);
    });
    let mut out: Vec<(f32, Value)> = by.into_iter().filter_map(|(k, v)| nearest(w, l, &v, most).map(|n| {
        let (p, q) = (span(w, &v), (lo, hi));
        let mid = sub(mul(add(p.0, p.1), 0.5), mul(add(q.0, q.1), 0.5));
        (n.d, json!({"who": k, "gap": r(n.d), "side": way(if n.d > 1e-3 { sub(n.b, n.a) } else { mid })}))
    })).collect();
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    json!(out.into_iter().take(a["n"].as_u64().unwrap_or(8) as usize).map(|x| x.1).collect::<Vec<_>>())
}

pub fn tell(l: &[(Issue, usize)], most: usize, lines: &BTreeMap<String, String>) -> Value {
    let many = l.len();
    let mut out: Vec<Value> = l.iter().take(most).enumerate().map(|(k, (i, same))| {
        let mut j = json!({"n": k + 1, "kind": i.kind, "who": i.who[0], "at": rv(i.at)});
        if let Some(l) = i.who.first().and_then(|w| lines.get(w)) {
            j["line"] = json!(l);
        }
        if *same > 0 {
            j["same"] = json!(same);
        }
        if let Some(b) = &i.by {
            j["with"] = json!(b);
        }
        if i.deep > 0.0 && !["Unstable", "Blocked"].contains(&i.kind) {
            j[if i.kind == "Intersection" { "deep" } else { "gap" }] = json!(r(i.deep));
        }
        if let Some(f) = i.fix {
            j["fix"] = json!(shift(f));
        }
        if ["Overlapping faces", "Unstable", "Inverted faces", "Texture distortion", "Coarse mesh", "Unexpected scale", "Blocked"].contains(&i.kind) || i.deep <= 0.0 {
            j["text"] = json!(i.text);
        }
        j
    }).collect();
    if many > most {
        out.push(json!(format!("{} more issues", many - most)));
    }
    json!(out)
}

pub fn list(st: &Stage, draft: bool, own: &Option<Vec<u32>>) -> Vec<(Issue, usize)> {
    static LAST: std::sync::Mutex<Option<(u128, Vec<Issue>)>> = std::sync::Mutex::new(None);
    let mut h = crate::digest::Hash::default();
    let w = World::of(st);
    use crate::digest::Sink;
    h.text(&format!("{:x}{:?}{:?}{:?}{:?}{:?}{:?}", w.key, st.links, st.afloat, st.through, st.crews, st.zones, st.scans));
    let mut seen = HashSet::new();
    for id in &w.ids {
        if let Some(o) = st.objs.peek(id) {
            for name in &o.mesh.mats {
                if !seen.insert(name) {
                    continue;
                }
                h.word(st.mats.peek(name).map_or(0, |m| {
                    let clear = m.alpha != crate::stage::Alpha::Opaque || m.num("surf.transmit") > 0.05;
                    1 | (clear as u32) << 1 | (m.two_sided as u32) << 2 | (crate::flaw::textured(m) as u32) << 3
                }));
            }
        }
    }
    let key = h.end();
    let had = LAST.lock().ok().and_then(|l| l.as_ref().filter(|x| x.0 == key).map(|x| x.1.clone()));
    let mut all = had.unwrap_or_else(|| {
        let l = crate::audit::audit(st, false);
        if let Ok(mut x) = LAST.lock() {
            *x = Some((key, l.clone()));
        }
        l
    });
    if draft {
        all.retain(|i| i.kind != "Detached fragment");
    }
    if !st.scans.is_empty() {
        all.retain(|i| !i.who.iter().any(|w| st.scans.iter().any(|s| s == w.split('#').next().unwrap_or(w))));
    }
    crate::audit::merged(crate::inspect::touching(all, own))
}

fn show(core: &Core, st: &Stage, w: &World, a: &Value) -> Result<Value, ApiError> {
    let own = crate::inspect::focus(w, &a["a"])?;
    let ids: Vec<String> = st.objs.keys().cloned().collect();
    let sc = crate::scene::RScene::quick(st, &ids);
    let found = list(st, core.draft, &own);
    let words = crate::args::strs(a, "show");
    let from = a["from"].as_array().and_then(|l| Some((l.first()?.as_f64()? as f32, l.get(1)?.as_f64()? as f32)));
    let ask = crate::inspect::Ask { own, show: if words.is_empty() { crate::inspect::SHOW.map(String::from).to_vec() } else { words }, from, cut: json!({"axis": a["axis"], "at": a["at"]}), lines: &core.lines, most: a["n"].as_u64().unwrap_or(8) as usize, wide: a["cell"].as_u64().unwrap_or(0) as u32 };
    crate::voice::lap("image: scene");
    let (pic, cells) = if a["shots"].is_object() { crate::closeup::shots(core, w, &sc, &a["shots"], ask.own.as_deref())? } else { crate::inspect::picture(st, w, &sc, &found, &ask)? };
    let path = crate::args::path(a, "path")?;
    crate::cmd_io::save_png(&path, &pic)?;
    crate::voice::lap("image: save");
    let issues = tell(&found, 20, &core.lines);
    Ok(json!({"picture": path.display().to_string(), "cells": cells, "issues": issues}))
}

pub fn ask(core: &mut Core, a: &Value) -> Result<Value, ApiError> {
    crate::voice::lap("script");
    let st = core.ctx.get::<Stage>();
    let w = World::of(st);
    crate::voice::lap("space ready");
    if a["op"] == "names" {
        if core.asked["lines"] == true {
            return Ok(json!((0..w.nodes.len()).map(|i| w.name(i)).filter(|n| !n.is_empty()).collect::<Vec<_>>()));
        }
        let l = list(st, core.draft, &None);
        return Ok(json!(l.iter().take(40).filter_map(|i| i.0.who.first()).collect::<Vec<_>>()));
    }
    if a["op"] == "picture" {
        let mut j = show(core, st, &w, a)?;
        let cells = j["cells"].take();
        let mut kept = vec![(std::path::PathBuf::from(j["picture"].as_str().unwrap_or_default()), cells)];
        j.as_object_mut().map(|m| m.remove("cells"));
        core.pics.append(&mut kept);
        return Ok(j);
    }
    if a["op"] == "cast" {
        return Ok(crate::closeup::cast(core, &w, a));
    }
    let rule = Rule::new(&w, st);
    let most = a["n"].as_u64().unwrap_or(20) as usize;
    let all = |kinds: &[&str]| -> Result<Value, ApiError> {
        let l: Vec<(Issue, usize)> = list(st, core.draft, &crate::inspect::focus(&w, &a["a"])?);
        let mut j = tell(&l, usize::MAX, &core.lines);
        if let Value::Array(l) = &mut j {
            l.retain(|i| kinds.is_empty() || i["kind"].as_str().is_some_and(|k| kinds.contains(&k)));
            if l.len() > most {
                let more = l.len() - most;
                l.truncate(most);
                l.push(json!(format!("{more} more issues")));
            }
        }
        Ok(j)
    };
    Ok(match a["op"].as_str().unwrap_or_default() {
        "list" => {
            let l = if a["a"].is_null() { (0..w.nodes.len() as u32).collect() } else { find(&w, &a["a"])? };
            let (lo, hi) = span(&w, &l);
            json!({"parts": kids(&w, &l), "size": rv(sub(hi, lo))})
        }
        "inspect" => inspect(&w, &rule, st, &find(&w, &a["a"])?),
        "distance" => distance(&w, &find(&w, &a["a"])?, &find(&w, &a["b"])?),
        "neighbors" => neighbors(&w, &find(&w, &a["a"])?, a),
        "relate" => crate::relate::relate(core, &w, a)?,
        "free" => crate::room_free::free(core, &w, &find(&w, &a["a"])?, a)?,
        "intersections" => {
            let mut j = json!({"bad": all(&["Intersection", "Hidden", "Overlapping faces"])?});
            let l: Vec<_> = w.meets().iter().filter(|(x, y, m)| rule.kind(*x, *y, m) == Kind::Seat).collect();
            j["seated"] = if a["all"] == true { json!(l.iter().take(200).map(|(x, y, m)| json!([w.name(*x as usize), w.name(*y as usize), r(m.deep)])).collect::<Vec<_>>()) } else { json!(l.len()) };
            j
        }
        "floating" => all(&["Floating", "Unstable", "Detached fragment"])?,
        "issues" => {
            let l = rule.joints();
            if !l.is_empty() {
                let few: Vec<String> = l.iter().take(4).map(|(a, b, d)| format!("{a} and {b}: {}", crate::audit::cm(*d))).collect();
                crate::voice::err(format!("Ignored {} intersections within groups (no action needed if intentional): {}{}", l.len(), few.join(", "), if l.len() > few.len() { " …" } else { "" }));
            }
            all(&[])?
        }
        "section" => crate::slice::section(&w, &if a["a"].is_null() { (0..w.nodes.len() as u32).collect() } else { find(&w, &a["a"])? }, a)?,
        "visible" => crate::sight::visible(&w, a)?,
        "sweep" => crate::sweep::sweep(&w, a)?,
        "materials" => {
            let own = if a["a"].is_null() { None } else { Some(find(&w, &a["a"])?.iter().map(|i| w.ids[w.nodes[*i as usize].id as usize].clone()).collect::<Vec<_>>()) };
            crate::support::report(st, own.as_deref())
        }
        "report" => crate::quality::report(core, &w)?,
        x => return Err(ApiError::not_found(format!("Unknown scene query: {x}"))),
    })
}
