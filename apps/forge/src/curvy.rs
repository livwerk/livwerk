use crate::args;
use crate::fair::{Fold, Line, Off, fair};
use crate::feel::{find, kept, xf};
use crate::hem::{Duct, Hem};
use crate::trim::{Cut, Work};
use crate::rim::{Rim, halfway, nearest, of_body, of_grid, of_sheet, told, toward};
use crate::script::Core;
use crate::sheet::{Kink, Sheet, shell};
use crate::solid::Memo;
use engine_api::{ApiError, Value, json};
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use std::sync::Arc;

type Told = Arc<(Sheet, Option<Off>)>;
static NETS: Memo<Told> = Memo::new();
type Grid = Arc<(Vec<Vec<(V3, V3)>>, bool)>;
static GRIDS: Memo<Grid> = Memo::new();

fn key_of(a: &Value) -> u128 {
    let mut h = crate::digest::Hash::default();
    crate::digest::Sink::text(&mut h, &a.to_string());
    h.end()
}

fn drawn(l: &Value) -> Result<Vec<Line>, ApiError> {
    l.as_array().into_iter().flatten().map(|l| {
        let f = &l["fold"];
        let list = |v: &Value| match v { Value::Array(l) => l.iter().filter_map(|x| x.as_f64().map(|x| x as f32)).collect(), v => vec![v.as_f64().unwrap_or(0.003) as f32] };
        Ok(Line { p: args::v3s(l, "p", 2)?, fit: args::f(l, "fit", 0.002), fold: f.is_object().then(|| Fold { from: args::f(f, "from", 0.0), to: args::f(f, "to", 1.0), round: list(&f["round"]) }) })
    }).collect()
}

fn half(l: Vec<Line>) -> Vec<Line> {
    let other = |p: &[V3]| p.iter().map(|p| [-p[0], p[1], p[2]]).collect::<Vec<V3>>();
    let mid = l[0].p.iter().all(|p| p[0].abs() < 1e-3);
    let mut out: Vec<Line> = l.iter().skip(mid as usize).rev().map(|l| Line { p: other(&l.p), fit: l.fit, fold: l.fold.as_ref().map(|f| Fold { from: f.from, to: f.to, round: f.round.clone() }) }).collect();
    out.extend(l);
    if mid {
        let k = out.len() / 2;
        out[k].p.iter_mut().for_each(|p| p[0] = 0.0);
    }
    out
}

fn matched(s: &mut Sheet) {
    let (n, even) = (s.net.len(), |a: V3, b: V3| [(a[0] - b[0]) * 0.5, (a[1] + b[1]) * 0.5, (a[2] + b[2]) * 0.5]);
    let was = s.net.clone();
    s.net.iter_mut().enumerate().for_each(|(j, r)| r.iter_mut().enumerate().for_each(|(i, p)| *p = even(was[j][i], was[n - 1 - j][i])));
    let was = s.kinks.clone();
    let m = was.len();
    s.kinks.iter_mut().enumerate().for_each(|(k, q)| { let o = &was[m - 1 - k]; q.v = (q.v + 1.0 - o.v) * 0.5; q.coef.iter_mut().zip(&o.coef).for_each(|(a, b)| *a = even(*a, *b)); q.soft.iter_mut().zip(&o.soft).for_each(|(a, b)| *a = (*a + b) * 0.5) });
}

fn outward(s: &mut Sheet, face: Option<V3>) {
    let g: Vec<_> = (0..=12).flat_map(|i| (0..=12).map(move |j| (i as f32 / 12.0, j as f32 / 12.0))).map(|(u, v)| s.at(u, v)).collect();
    let mid = mul(g.iter().fold([0f32; 3], |m, q| add(m, q.p)), 1.0 / g.len() as f32);
    if g.iter().map(|q| dot(cross(q.du, q.dv), face.unwrap_or_else(|| sub(q.p, mid)))).sum::<f32>() < 0.0 {
        s.net.iter_mut().for_each(|r| r.reverse());
        s.load.iter_mut().for_each(|r| r.reverse());
        s.kinks.iter_mut().for_each(|k| { (k.from, k.to) = (1.0 - k.to, 1.0 - k.from); k.coef.reverse(); k.soft.reverse() });
    }
}

fn facing(a: &Value) -> Result<Option<V3>, ApiError> {
    if a["face"].is_array() { args::v3(a, "face", Y).map(Some) } else { Ok(None) }
}

fn fitted(a: &Value) -> Result<(Sheet, Option<Off>), ApiError> {
    let (l, both) = (drawn(&a["lines"])?, a["both"] == true);
    let mut guides = drawn(&a["guides"])?;
    if both {
        let more = guides.iter().map(|g| Line { p: g.p.iter().map(|p| [-p[0], p[1], p[2]]).collect(), fit: g.fit, fold: None }).collect::<Vec<_>>();
        guides.extend(more);
    }
    let (mut s, off) = fair(&if both { half(l) } else { l }, &guides).map_err(ApiError::bad_args)?;
    if both {
        matched(&mut s);
    }
    outward(&mut s, facing(a)?);
    Ok((s, Some(off)))
}

fn put(s: &Sheet, o: &Off) -> Value {
    json!({"net": s.net, "off": [o.most, o.over, o.mean], "at": o.at, "kinks": s.kinks.iter().map(|k| json!({"v": [k.v, k.wide, k.from, k.to], "coef": k.coef, "soft": k.soft})).collect::<Vec<_>>()})
}

fn got(v: &Value) -> Option<(Sheet, Option<Off>)> {
    let net: Vec<Vec<V3>> = serde_json::from_value(v["net"].clone()).ok()?;
    let [most, over, mean]: [f32; 3] = serde_json::from_value(v["off"].clone()).ok()?;
    let kinks = v["kinks"].as_array()?.iter().map(|k| { let [v, wide, from, to]: [f32; 4] = serde_json::from_value(k["v"].clone()).ok()?; Some(Kink { v, wide, from, to, coef: serde_json::from_value(k["coef"].clone()).ok()?, soft: serde_json::from_value(k["soft"].clone()).ok()? }) }).collect::<Option<Vec<_>>>()?;
    Some((Sheet { load: net.iter().map(|r| vec![1.0; r.len()]).collect(), net, shut: [false; 2], kinks }, Some(Off { most, over, at: serde_json::from_value(v["at"].clone()).ok()?, mean })))
}

pub fn lay(core: &Core, a: &Value) -> Result<Value, ApiError> {
    let how = &a["sheet"];
    let key = key_of(how);
    if NETS.get(key).is_none() && how["lines"].is_array() {
        let kept = core.keep.as_ref().map(|k| (k, k.own(key)));
        let old = kept.and_then(|(k, h)| k.load(h, "n")).and_then(|b| serde_json::from_slice(&b).ok()).and_then(|v: Value| got(&v));
        let s = match old {
            Some(s) => s,
            None => {
                let s = fitted(how)?;
                if let (Some((k, h)), Some(o)) = (kept, &s.1) {
                    k.save(h, "n", put(&s.0, o).to_string().as_bytes());
                }
                s
            }
        };
        NETS.put(key, Arc::new(s));
    }
    let s = sheet(how)?;
    let mut out = kept(core, &format!("片{how}{}{}", a["thick"], a["coarse"]), || Ok(sheet_mesh(&s.0, args::f(a, "slack", 0.0), args::f(a, "coarse", 1.0), args::f(a, "thick", 0.0))))?;
    if let Some(o) = &s.1 {
        out["off"] = json!({"most": o.most, "over": o.over, "at": o.at, "mean": o.mean});
    }
    Ok(out)
}

pub fn sheet(a: &Value) -> Result<Told, ApiError> {
    let key = key_of(a);
    if let Some(s) = NETS.get(key) {
        return Ok(s);
    }
    let s = Arc::new(if a["lines"].is_array() { fitted(a)? } else {
        let mut s = plain(a)?;
        if let Some(f) = facing(a)? {
            outward(&mut s, Some(f));
        }
        (s, None)
    });
    NETS.put(key, s.clone());
    Ok(s)
}

fn plain(a: &Value) -> Result<Sheet, ApiError> {
    let net: Vec<Vec<V3>> = a["net"].as_array().into_iter().flatten().map(|r| args::v3s(&json!({"net": r}), "net", 2)).collect::<Result<_, _>>()?;
    let shut = [0, 1].map(|k| a["loop"][k] == true);
    if a["through"] == true {
        return Ok(Sheet::through(&net, shut));
    }
    let load = net.iter().enumerate().map(|(j, r)| (0..r.len()).map(|i| a["weights"][j][i].as_f64().map_or(1.0, |x| x as f32).max(1e-4)).collect()).collect();
    Ok(Sheet { net, load, shut, kinks: Vec::new() })
}

fn sheet_mesh(s: &Sheet, slack: f32, coarse: f32, thick: f32) -> Mesh {
    let (lo, hi) = s.net.iter().flatten().fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| (vmin(l, *p), vmax(h, *p)));
    let (g, _) = s.grid(coarse.max(1.0) * if slack > 0.0 { slack } else { (dist(lo, hi) * 0.0002).clamp(2e-5, if s.kinks.is_empty() { 0.001 } else { 0.0003 }) }, if coarse > 1.0 { 0.03 } else { 1.0 });
    shell(&g.iter().map(|r| r.iter().map(|q| (q.p, q.n())).collect()).collect::<Vec<_>>(), s.shut, thick)
}

fn rim(e: &Value) -> Result<Rim, ApiError> {
    if e["points"].is_array() {
        return Ok(Rim::free(&args::v3s(e, "points", 2)?));
    }
    let (x, who) = (xf(&e["frame"]), args::s(e, "who", "the part").to_string());
    let all = if e["sheet"]["edges"].is_array() { let g = bridged(&e["sheet"])?; of_grid(&g.0, g.1, &x) } else if e["sheet"].is_object() { of_sheet(&sheet(&e["sheet"])?.0, &x) } else { let b = find(e)?; of_body(&b.puts, &|p, r| b.nearest(p, r).map(|h| h.1), &x) };
    if all.is_empty() {
        return Err(ApiError::bad_args(format!("{who} has no distinct or open edges. Edges with a large fillet do not count")));
    }
    let v = |k: &str| args::v3(e, k, [0.0; 3]);
    if !e["at"].is_null() {
        return nearest(all, v("at")?).ok_or_else(|| ApiError::bad_args(format!("No edge found on {who}")));
    }
    let (lo, hi) = all.iter().flat_map(|r| &r.p).fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| (vmin(l, *p), vmax(h, *p)));
    toward(all, norm_or(v("dir")?, Z), dist(lo, hi)).map_err(|l| ApiError::bad_args(format!("{who}.edge(\"{}\") matches {} edges. Use the nearest point instead: edge([x, y, z]). Edge midpoints: {}", args::s(e, "word", ""), l.len(), told(&l))))
}

pub fn edge(a: &Value) -> Result<Value, ApiError> {
    let r = rim(a)?;
    Ok(json!({"points": r.p, "mid": halfway(&r.p)}))
}

pub fn seam(a: &Value) -> Result<Value, ApiError> {
    let (p, q) = (rim(&a["a"])?, rim(&a["b"])?);
    let (Some(s), true) = (p.sides.first(), !q.sides.is_empty()) else { return Err(ApiError::bad_args("seam needs two part edges: scene.seam(lid.edge(\"front\"), panel.edge([x, y, z]))")) };
    let mut l: Vec<[f32; 3]> = Vec::new();
    let mut at = [[0f32; 3]; 3];
    let mut most = [0f32; 3];
    for i in 0..p.p.len() {
        let Some((d, k, t)) = q.p.windows(2).enumerate().map(|(k, w)| { let e = sub(w[1], w[0]); let t = (dot(sub(p.p[i], w[0]), e) / dot(e, e).max(1e-18)).clamp(0.0, 1.0); (dist(p.p[i], madd(w[0], e, t)), k, t) }).min_by(|a, b| a.0.total_cmp(&b.0)) else { continue };
        if k == 0 && t <= 0.0 && i > 0 || k + 2 == q.p.len() && t >= 1.0 && i + 1 < p.p.len() {
            continue;
        }
        let Some(o) = q.sides.iter().max_by(|a, b| dot(a.n[k], s.n[i]).abs().total_cmp(&dot(b.n[k], s.n[i]).abs())) else { continue };
        let n = norm_or(lerp(o.n[k], o.n[k + 1], t), Y);
        let c = dot(n, s.n[i]);
        let (x, y) = (s.curl[i], (o.curl[k] + (o.curl[k + 1] - o.curl[k]) * t) * c.signum());
        let e = [d * 1000.0, engine_core_base::fm::acosf(c.abs().min(1.0)).to_degrees(), (x - y).abs() / x.abs().max(y.abs()).max(0.1) * 100.0];
        (0..3).for_each(|j| if e[j] >= most[j] { (most[j], at[j]) = (e[j], p.p[i]) });
        l.push(e);
    }
    if l.is_empty() {
        return Err(ApiError::bad_args("These two edges do not run next to each other anywhere"));
    }
    let mean = |j: usize| l.iter().map(|e| e[j]).sum::<f32>() / l.len() as f32;
    let one = |j: usize| json!({"most": most[j], "mean": mean(j), "at": at[j]});
    Ok(json!({"gap": one(0), "turn": one(1), "bend": one(2)}))
}

fn under(a: &Value) -> Result<Mesh, ApiError> {
    let x = xf(&a["frame"]);
    let kept = a["mesh"].as_str().and_then(|k| u128::from_str_radix(k, 16).ok()).and_then(|k| crate::drift::FALLEN.get(k));
    let mut m = match kept {
        Some(m) => (*m).clone(),
        None => {
            let mut m = Mesh::new();
            let mat = m.mat("default");
            for p in &find(a)?.puts {
                for t in p.s.tris.iter() {
                    let q = t.map(|v| m.push(p.x.point(v), Y, [0.0; 2], [255; 4]));
                    m.push_tri(q[0], q[1], q[2], mat);
                }
            }
            engine_core_mesh::normals::auto(&mut m, 40.0);
            let c = engine_core_mesh::topo::weld(&m.pos, 1e-6).class;
            let mut one = std::collections::HashMap::new();
            for i in 0..m.idx.len() {
                let v = m.idx[i];
                m.idx[i] = *one.entry((c[v as usize], m.nrm[v as usize].map(|x| (x * 500.0).round() as i32))).or_insert(v);
            }
            m
        }
    };
    if x != Xf::ID {
        m.pos.iter_mut().for_each(|p| *p = x.point(*p));
        m.nrm.iter_mut().for_each(|n| *n = x.normal(*n));
        if x.det() < 0.0 {
            m.idx.chunks_exact_mut(3).for_each(|t| t.swap(1, 2));
        }
    }
    Ok(m)
}

static SEAMS: Memo<Arc<String>> = Memo::new();

pub fn dent(core: &Core, a: &Value) -> Result<Value, ApiError> {
    let mut found = None;
    let mut out = kept(core, &format!("凹{a}"), || {
        let mut w = Work::of(&under(&a["of"])?);
        let mut seams = Vec::new();
        for d in a["dents"].as_array().into_iter().flatten() {
            let axes = [0, 1, 2].map(|i| args::v3(&json!({"v": d["axes"][i]}), "v", [0.0; 3]).unwrap_or(Y));
            let sides = d["sides"].as_array().into_iter().flatten().map(|s| Ok(crate::dent::Side { line: serde_json::from_value(s["line"].clone()).map_err(|_| ApiError::bad_args("Dent outline must be a list of [a, b]"))?, join: s["join"].as_i64().unwrap_or(-1) as i32 })).collect::<Result<Vec<_>, ApiError>>()?;
            let depth: Vec<[f64; 3]> = serde_json::from_value(d["depth"].clone()).unwrap_or_default();
            seams.extend(crate::dent::dent(&mut w, axes, &sides, &depth).map_err(ApiError::bad_args)?);
        }
        found = Some(json!(seams.iter().map(|s| json!({"join": s.join, "gap": s.gap, "turn": s.turn, "bend": s.bend})).collect::<Vec<_>>()).to_string());
        Ok(crate::hem::build(&w, &[], 0.0, 5))
    })?;
    let key = key_of(a);
    let store = core.keep.as_ref().map(|k| (k, k.own(key)));
    if let Some(s) = found {
        if let Some((k, h)) = store {
            k.save(h, "s", s.as_bytes());
        }
        SEAMS.put(key, Arc::new(s));
    }
    let told = SEAMS.get(key).map(|s| s.to_string()).or_else(|| store.and_then(|(k, h)| k.load(h, "s")).and_then(|b| String::from_utf8(b).ok()));
    if out.is_object() {
        out["seams"] = told.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(json!([]));
    }
    Ok(out)
}

pub fn panel(core: &Core, a: &Value) -> Result<Value, ApiError> {
    let l = a["cuts"].as_array().cloned().unwrap_or_default();
    let hem = |v: &Value| -> Result<Hem, ApiError> {
        let d = &v["duct"];
        Ok(Hem { round: args::f(v, "round", 0.0).max(0.0), deep: args::f(v, "hem", 0.0).max(0.0), lip: args::f(v, "lip", 0.0).max(0.0), duct: if d.is_object() { Some(Duct { to: args::v3s(d, "to", 1)?, scale: args::f(d, "scale", 1.0) }) } else { None } })
    };
    let missed = std::cell::RefCell::new(Vec::new());
    let mut out = kept(core, &format!("板{a}"), || {
        let mut w = Work::of(&under(&a["of"])?);
        let mut hems = Vec::new();
        for (k, c) in l.iter().enumerate() {
            let axes = [0, 1, 2].map(|i| args::v3(&json!({"v": c["axes"][i]}), "v", [0.0; 3]).unwrap_or(Y));
            let rings: Vec<Vec<[f64; 2]>> = serde_json::from_value(c["rings"].clone()).map_err(|_| ApiError::bad_args(format!("Points of line {} must be [a, b]", k + 1)))?;
            let h = hem(c)?;
            let made = crate::trim::cut(&mut w, &Cut { axes, rings, inside: c["inside"] == true, gap: args::f(c, "gap", 0.0), round: h.round, through: c["through"] == true, all: false }, k);
            if made == 0 {
                missed.borrow_mut().push(k);
            }
            hems.push(h);
            if w.tris.is_empty() {
                return Err(ApiError::bad_args(format!("Nothing is left after cutting along line {}: it does not enclose the surface, or the view direction is reversed", k + 1)));
            }
        }
        let thick = args::f(a, "thick", 0.0).max(0.0);
        if a["rim"].is_object() || thick > 0.0 {
            crate::hem::border(&mut w, hems.len());
            hems.push(hem(&a["rim"])?);
        }
        Ok(crate::hem::build(&w, &hems, thick, (5.0 / args::f(a, "coarse", 1.0).max(1.0).sqrt()).round().max(2.0) as usize))
    })?;
    if out.is_object() {
        out["missed"] = json!(missed.into_inner());
    }
    Ok(out)
}

fn bridged(a: &Value) -> Result<Grid, ApiError> {
    let key = key_of(a);
    if let Some(g) = GRIDS.get(key) {
        return Ok(g);
    }
    let l = a["edges"].as_array().cloned().unwrap_or_default();
    let names: Vec<String> = l.iter().enumerate().map(|(i, e)| format!("line {} ({})", i + 1, args::s(e, "who", ""))).collect();
    let rims = l.iter().map(rim).collect::<Result<Vec<_>, _>>()?;
    let mut g = crate::patch::patch(&rims, &names, args::u(a, "smooth", 1).min(2)).map_err(ApiError::bad_args)?;
    if let Some(f) = facing(a)? && g.0.iter().flatten().map(|q| dot(q.1, f)).sum::<f32>() < 0.0 {
        g.0.reverse();
        g.0.iter_mut().flatten().for_each(|q| q.1 = mul(q.1, -1.0));
    }
    let g = Arc::new(g);
    GRIDS.put(key, g.clone());
    Ok(g)
}

pub fn fill(core: &Core, a: &Value) -> Result<Value, ApiError> {
    kept(core, &a.to_string(), || {
        let g = bridged(&a["sheet"])?;
        Ok(shell(&g.0, [g.1, false], args::f(a, "thick", 0.0)))
    })
}
