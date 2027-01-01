use crate::digest::{Hash, In, Out, Pack, Sink};
use crate::script::Core;
use crate::solid::Memo;
use crate::stage::{Obj, Stage};
use engine_api::{ApiError, Value, json};
use engine_core_mesh::{Mesh, Xf};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Instant;

#[path = "unit_local.rs"]
mod local;
pub use local::incremental;

const FLAT: usize = 30_000;

#[derive(Clone)]
struct Part {
    name: String,
    obj: Obj,
    spans: Vec<(String, u32)>,
}

#[derive(Clone)]
struct Unit {
    parts: Vec<Part>,
    map: String,
    ms: f32,
}

#[derive(Default)]
struct Line {
    id: String,
    uses: usize,
    tris: usize,
    ms: f32,
    kept: bool,
}

static MADE: Memo<Arc<Unit>> = Memo::new();
static LAID: Memo<u128> = Memo::new();
static SEALS: Memo<Arc<String>> = Memo::new();

pub fn trim() {
    local::trim();
    MADE.trim(6);
    LAID.trim(6);
    SEALS.trim(6);
}

#[derive(Default)]
pub struct Units {
    local: local::Local,
    made: BTreeMap<u128, Arc<Unit>>,
    open: Vec<(u128, Instant, f32)>,
    lines: BTreeMap<u128, Line>,
}

fn strs(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect()
}

fn read(b: &[u8]) -> Option<Unit> {
    let mut r = In(b);
    let (ms, map, n) = (f32::get(&mut r)?, r.text()?, r.word()?);
    let parts = (0..n).map(|_| Some(Part { name: r.text()?, obj: Obj::get(&mut r)?, spans: Pack::get(&mut r)? })).collect::<Option<Vec<_>>>()?;
    Some(Unit { parts, map, ms })
}

fn written(u: &Unit) -> Vec<u8> {
    let mut o = Out::default();
    u.ms.put(&mut o);
    o.text(&u.map);
    o.word(u.parts.len() as u32);
    for p in &u.parts {
        o.text(&p.name);
        p.obj.put(&mut o);
        p.spans.put(&mut o);
    }
    o.0
}

fn told(key: u128, u: Option<&Unit>) -> Value {
    let mut j = json!({"key": format!("{key:032x}")});
    if let Some(u) = u {
        j["names"] = json!(u.parts.iter().map(|x| &x.name).collect::<Vec<_>>());
        j["map"] = json!(u.map);
        j["ms"] = json!(u.ms);
    }
    j
}

fn find(core: &mut Core, a: &Value) -> Value {
    let mut h = local::start(core, "unit");
    h.text(a["desc"].as_str().unwrap_or_default());
    let st = core.ctx.get::<Stage>();
    for m in strs(&a["mats"]) {
        h.text(&m);
        h.text(&format!("{:?}{:?}", st.mats.digest_of(&m), st.tiles.digest_of(&m)));
        if let Some(mat) = st.mats.peek(&m) {
            for t in [&mat.base_tex, &mat.normal_tex, &mat.data_tex, &mat.emit_tex, &mat.ao_tex].into_iter().flatten() {
                h.text(&format!("{:?}", st.texs.digest_of(t)));
            }
        }
    }
    h.text("objects");
    for o in strs(&a["objs"]) {
        h.text(&format!("{:?}", st.objs.digest_of(&o)));
        if let Some(spans) = st.spans.get(&o) { spans.put(&mut h); }
    }
    let key = h.end();
    local::link(core, key, false);
    let id = a["id"].as_str().unwrap_or_default().to_string();
    let mut source = "session";
    let cached = || {
        let k = core.keep.as_ref()?;
        if let Some(u) = MADE.get(key) { return Some(("memory", u)); }
        Some(("disk", Arc::new(read(&k.load(key, "u")?)?)))
    };
    if !core.units.made.contains_key(&key) && !core.bare && let Some((where_from, u)) = cached() {
        source = where_from;
        MADE.put(key, u.clone());
        if a["hush"] != true {
            core.units.lines.insert(key, Line { id: id.clone(), ms: u.ms, kept: true, ..Default::default() });
        }
        core.units.made.insert(key, u);
    }
    if !core.units.made.contains_key(&key) {
        source = "miss";
        core.units.open.push((key, Instant::now(), 0.0));
        if a["hush"] != true {
            core.units.lines.insert(key, Line { id, ..Default::default() });
        }
    }
    local::unit(core, a, key, source);
    told(key, core.units.made.get(&key).map(Arc::as_ref))
}

fn open(core: &Core, a: &Value) -> Value {
    let mut h = local::start(core, "seal");
    h.text(a["desc"].as_str().unwrap_or_default());
    let key = h.end();
    let had = core.keep.as_ref().and_then(|k| SEALS.get(key).or_else(|| k.load(key, "s").and_then(|b| String::from_utf8(b).ok()).map(Arc::new)));
    if let Some(s) = &had {
        SEALS.put(key, s.clone());
    }
    json!({"key": format!("{key:032x}"), "data": had.map(|s| s.to_string())})
}

fn seal(core: &Core, key: u128, data: &str) {
    if let Some(k) = &core.keep {
        SEALS.put(key, Arc::new(data.to_string()));
        k.save(key, "s", data.as_bytes());
    }
}

fn keep(core: &mut Core, key: u128, a: &Value) -> Result<Value, ApiError> {
    let at = core.units.open.iter().rposition(|o| o.0 == key);
    let ms = at.map_or(0.0, |i| {
        let (_, from, inner) = core.units.open[i];
        core.units.open.truncate(i);
        let all = from.elapsed().as_secs_f32() * 1000.0;
        if let Some(o) = core.units.open.last_mut() {
            o.2 += all;
        }
        (all - inner).max(0.0)
    });
    let st = core.ctx.get_mut::<Stage>();
    let mut parts = Vec::new();
    for (id, name) in strs(&a["ids"]).into_iter().zip(strs(&a["names"])) {
        st.obj(&id)?;
        if let Some(o) = st.objs.remove(&id) {
            parts.push(Part { name, obj: o, spans: st.spans.remove(&id).unwrap_or_default() });
        }
    }
    let u = Unit { parts, map: a["map"].as_str().unwrap_or_default().to_string(), ms };
    if !core.bare && let Some(k) = &core.keep {
        k.save(key, "u", &written(&u));
    }
    if let Some(l) = core.units.lines.get_mut(&key) {
        l.ms = ms;
    }
    local::done(core, key, ms);
    let (j, u) = (told(key, Some(&u)), Arc::new(u));
    if core.keep.is_some() {
        MADE.put(key, u.clone());
    }
    core.units.made.insert(key, u);
    Ok(j)
}

fn put(core: &mut Core, key: u128, a: &Value) -> Result<Value, ApiError> {
    let u = core.units.made.get(&key).cloned().ok_or_else(|| ApiError::not_found("This part has not been built yet"))?;
    let xfs = a["list"].as_array().into_iter().flatten().map(crate::args::place).collect::<Result<Vec<Xf>, _>>()?;
    let st = core.ctx.get_mut::<Stage>();
    for d in strs(&a["drop"]) {
        st.objs.remove(&d);
    }
    let (mut ids, mut at) = (Vec::new(), Vec::new());
    let mut lay = |st: &mut Stage, id: String, o: Obj| {
        let mut h = Hash::default();
        h.text(&format!("{key:x} {}", ids.len()));
        h.word(a["id"].is_string() as u32);
        if let Some(m) = a["mat"].as_str() { h.text(m); }
        xfs.put(&mut h);
        let d = LAID.of(h.end(), || crate::shelf::Digest::digest(&o));
        st.objs.insert_as(id.clone(), o, d);
        ids.push(id);
    };
    if let Some(id) = a["id"].as_str() {
        let (mut all, mut spans) = (Mesh::new(), Vec::new());
        for p in &u.parts {
            let (n, o) = (&p.name, &p.obj);
            if o.inst.is_empty() || o.mesh.nt() * o.inst.len() <= FLAT {
                for x in o.places() {
                    let from = all.nt() as u32;
                    all.append(&o.mesh, x);
                    spans.extend(p.spans.iter().map(|(s, end)| (format!("{n}{}", s.trim_start_matches('@')), from + end)));
                    if p.spans.is_empty() {
                        spans.push((n.clone(), all.nt() as u32));
                    }
                }
                at.push(json!([id, true, 1]));
                continue;
            }
            let mut c = o.clone();
            c.inst = xfs.iter().flat_map(|x| o.places().into_iter().map(|p| x.mul(p))).collect();
            c.xf = Xf::ID;
            let id = format!("{id}.{}", n.split_once('.').map_or(n.as_str(), |x| x.1));
            if !p.spans.is_empty() {
                st.spans.insert(id.clone(), p.spans.clone());
            }
            at.push(json!([id, false, o.copies()]));
            lay(st, id, c);
        }
        if all.nt() > 0 {
            let mut o = Obj::new(all);
            o.inst = xfs.clone();
            st.spans.insert(id.to_string(), spans);
            lay(st, id.to_string(), o);
        }
        ids.reverse();
    } else {
        let heavy = u.parts.iter().map(|p| p.obj.mesh.nt()).sum::<usize>() > 20_000;
        let one = |k: u32| {
            let mut c = u.parts[k as usize].obj.clone();
            if let Some(m) = a["mat"].as_str() { c.mesh.mats.fill(m.to_string()); }
            for x in &xfs {
                if c.inst.is_empty() {
                    c.mesh.transform(*x);
                } else {
                    c.inst.iter_mut().for_each(|i| *i = x.mul(*i));
                }
            }
            c
        };
        let n = u.parts.len() as u32;
        let made = if heavy { crate::par::rows(n, &one) } else { (0..n).map(one).collect() };
        for ((p, c), n) in u.parts.iter().zip(made).zip(strs(&a["names"])) {
            if !p.spans.is_empty() {
                st.spans.insert(n.clone(), p.spans.clone());
            }
            lay(st, n, c);
        }
    }
    let tris = u.parts.iter().map(|p| p.obj.mesh.nt() * p.obj.copies()).sum();
    if let Some(l) = core.units.lines.get_mut(&key) {
        l.uses += xfs.len();
        l.tris = tris;
    }
    Ok(json!({"ids": ids, "at": at}))
}

pub fn call(core: &mut Core, a: &Value) -> Result<Value, ApiError> {
    let key = || u128::from_str_radix(a["key"].as_str().unwrap_or_default(), 16).unwrap_or(0);
    match a["op"].as_str() {
        Some("bypass") => {
            local::record(core, a, "unit", 0, a["reason"].as_str().unwrap_or("unsupported"));
            Ok(Value::Null)
        }
        Some("shape") => Ok(local::shape(core, a)),
        Some("freeze") => local::freeze(core, a),
        Some("edited") => Ok(local::edited(core, a)),
        Some("edits") => Ok(core.vars.get("$edits").cloned().unwrap_or_default()),
        Some("find") => Ok(find(core, a)),
        Some("keep") => keep(core, key(), a),
        Some("open") => Ok(open(core, a)),
        Some("seal") => {
            seal(core, key(), a["data"].as_str().unwrap_or_default());
            Ok(Value::Null)
        }
        _ => put(core, key(), a),
    }
}

pub fn report(core: &Core) -> Value {
    json!(core.units.lines.values().filter(|l| l.uses > 0).map(|l| json!({"part": l.id, "uses": l.uses, "tris": l.tris, "ms": l.ms.round(), "reused": l.kept})).collect::<Vec<_>>())
}

fn label_key(id: &str, part: &str, turn: usize, n: usize) -> String {
    format!("{id}|{part}|{turn}#{n}")
}

pub fn hit_label<'a>(st: &'a Stage, id: &str, nth: u32, local: u32) -> Option<&'a str> {
    let spans = st.spans.get(id).map_or(&[][..], Vec::as_slice);
    let (part, turn) = if spans.is_empty() {
        ("", 0)
    } else {
        if spans.last()?.1 as usize != st.objs.peek(id)?.mesh.nt() || spans.windows(2).any(|w| w[0].1 > w[1].1) { return None; }
        let i = spans.partition_point(|s| s.1 <= local);
        let part = spans.get(i)?.0.as_str();
        (part, spans[..i].iter().filter(|s| s.0 == part).count())
    };
    st.names.get(&label_key(id, part, turn, nth.checked_sub(1)? as usize)).map(String::as_str).filter(|s| !s.is_empty())
}

pub fn labels(id: &str, spans: &[(String, u32)], copies: usize, of: &dyn Fn(&str) -> Option<String>) -> Vec<String> {
    let own: Vec<&str> = if spans.is_empty() { vec![""] } else { spans.iter().map(|s| s.0.as_str()).collect() };
    (0..copies).flat_map(|n| own.iter().enumerate().map(move |(i, s)| (n, i, *s)).collect::<Vec<_>>()).map(|(n, i, s)| {
        let turn = own[..i].iter().filter(|x| **x == s).count();
        of(&label_key(id, s, turn, n)).or_else(|| of(&label_key(id, s, 0, n))).unwrap_or_default()
    }).collect()
}

pub fn parts(core: &Core, key: u128) -> Option<Vec<(Obj, Vec<(String, u32)>, Vec<String>)>> {
    let u = core.units.made.get(&key).cloned().or_else(|| MADE.get(key)).or_else(|| core.keep.as_ref()?.load(key, "u").and_then(|b| read(&b)).map(Arc::new))?;
    MADE.put(key, u.clone());
    let map: Value = serde_json::from_str(&u.map).ok()?;
    let tags: BTreeMap<String, String> = map["tags"].as_array()?.iter().map(|t| (format!("{}|{}|{}#{}", t[0], t[1].as_str().unwrap_or_default(), t[2], t[3]), t[4].as_str().unwrap_or_default().to_string())).collect();
    Some(u.parts.iter().enumerate().map(|(i, p)| (p.obj.clone(), p.spans.clone(), labels(&i.to_string(), &p.spans, p.obj.copies(), &|k| tags.get(k).cloned()))).collect())
}

pub fn summary(core: &Core) -> Option<String> {
    let l: Vec<&Line> = core.units.lines.values().filter(|l| l.uses > 0 || !l.kept && l.ms > 0.0).collect();
    let (old, new): (Vec<&Line>, Vec<&Line>) = l.into_iter().partition(|l| l.kept);
    if old.is_empty() && new.len() < 2 {
        return None;
    }
    let clip = |n: &str| if n.chars().count() > 18 { n.chars().take(17).collect::<String>() + "…" } else { n.to_string() };
    let sum = |l: &[&Line]| {
        let mut by: BTreeMap<String, (usize, f32)> = BTreeMap::new();
        l.iter().for_each(|x| { let e = by.entry(clip(&x.id)).or_default(); *e = (e.0 + 1, e.1 + x.ms) });
        by
    };
    let (old, new) = (sum(&old), sum(&new));
    let mut fresh: Vec<(String, (usize, f32))> = new.into_iter().collect();
    fresh.sort_by(|a, b| b.1.1.total_cmp(&a.1.1));
    let many = |n: usize| if n > 1 { format!("×{n}") } else { String::new() };
    let a: Vec<String> = fresh.iter().take(5).map(|(n, (c, ms))| format!("{n}{} {}", many(*c), if *ms < 100.0 { format!("{ms:.0} ms") } else { format!("{:.1} s", ms / 1000.0) })).collect();
    let b: Vec<String> = old.iter().take(5).map(|(n, (c, _))| format!("{n}{}", many(*c))).collect();
    Some(format!("Rebuilt: {}. Reused: {}", if a.is_empty() { "none".into() } else { a.join(", ") }, if b.is_empty() { "none".into() } else { b.join(", ") }))
}
