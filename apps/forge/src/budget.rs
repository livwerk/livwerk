use crate::budget_join::Group;
use crate::glb_pic::Pic;
use crate::stage::Stage;
use crate::{budget_draw as draw, budget_tex as tex, budget_tris as tris};
use engine_api::{ApiError, Value, json};
use std::collections::BTreeSet;

pub const TARGETS: [(&str, [f64; 4], f64); 3] = [("mobile-web", [1e5, 80.0, 64e6, 10e6], 3.0), ("web", [5e5, 200.0, 256e6, 40e6], 1.5), ("pc", [3e6, 1000.0, 1e9, 200e6], 1.0)];
pub const KEYS: [&str; 4] = ["tris", "draws", "tex", "file"];

#[derive(Clone, Debug)]
pub struct Want {
    pub target: String,
    pub most: [f64; 4],
    pub detail: f64,
    pub side: u32,
    pub near: f64,
}

#[derive(Clone, Copy)]
pub struct Way {
    pub pic: Pic,
    pub fixed: bool,
    pub compact: bool,
    pub pack: bool,
}

pub struct Tools<'a> {
    pub prep: &'a dyn Fn(&Stage, &[String]) -> Result<(Option<Stage>, Vec<String>), ApiError>,
    pub write: &'a dyn Fn(&Stage, &[String], &Way) -> Result<(Vec<u8>, Vec<String>), ApiError>,
}

pub struct Fitted {
    pub stage: Option<Stage>,
    pub ids: Vec<String>,
    pub bytes: Vec<u8>,
    pub warn: Vec<String>,
    pub way: Way,
    pub now: [f64; 4],
    pub report: Value,
}

impl Fitted {
    pub fn over(&self, want: &Want) -> f64 {
        (0..4).map(|k| self.now[k] / want.most[k]).fold(0.0, f64::max)
    }

    pub fn weigh(&mut self, want: &Want, size: f64) {
        self.now[3] = size;
        if let Some(l) = self.report["did"].as_array_mut() {
            l.retain(|x| !x.as_str().unwrap_or_default().starts_with("Vertex"));
        }
        let bad = want.over(&self.now);
        (self.report["want"], self.report["now"], self.report["ok"]) = (want.told(), numbers(&self.now), json!(!bad.contains(&true)));
        if bad[3] {
            self.report["stuck"] = json!([format!("File {:.2} MB; budget: {:.2} MB", size / 1e6, want.most[3] / 1e6)]);
        } else if !bad.contains(&true) && let Some(r) = self.report.as_object_mut() {
            r.remove("stuck");
            r.remove("cut");
        }
    }
}

pub fn declare(st: &mut Stage, v: &Value) -> Result<Value, ApiError> {
    let w = Want::read(v)?;
    st.budget = w.plain();
    Ok(json!(w.detail))
}

fn number(k: usize, v: &Value) -> Option<f64> {
    if let Some(x) = v.as_f64() {
        return Some(if k > 1 { x * 1e6 } else { x }).filter(|x| *x > 0.0);
    }
    let s = v.as_str()?.trim().to_ascii_lowercase().replace([',', '_'], "");
    let units: &[(&str, f64)] = if k > 1 { &[("gb", 1e9), ("mb", 1e6), ("kb", 1e3)] } else { &[("万", 1e4), ("m", 1e6), ("k", 1e3)] };
    let (body, unit) = units.iter().find_map(|(u, x)| s.strip_suffix(u).map(|b| (b.to_string(), *x))).unwrap_or((s, if k > 1 { 1e6 } else { 1.0 }));
    body.trim().parse::<f64>().ok().map(|x| x * unit).filter(|x| *x > 0.0 && x.is_finite())
}

impl Want {
    pub fn read(v: &Value) -> Result<Want, ApiError> {
        let names = TARGETS.map(|t| t.0).join(", ");
        let odd = |why: String| ApiError::bad_args(why).with("got", v.clone()).hint(format!("Use budget(\"mobile-web\"), budget({{ tris: 50000, draws: 60, tex: \"64MB\", file: \"8MB\" }}) or combine them: {{ target: \"web\", file: \"20MB\" }}. Targets: {names}"));
        let mut w = Want { target: String::new(), most: [f64::INFINITY; 4], detail: 1.0, side: 0, near: 0.0 };
        let mut aim = |w: &mut Want, n: &str| -> bool {
            let t = TARGETS.iter().find(|t| t.0 == n);
            t.map(|t| (w.target, w.most, w.detail) = (t.0.into(), t.1, t.2)).is_some()
        };
        match v {
            Value::String(s) if !s.contains('=') => {
                if !aim(&mut w, s.trim()) {
                    return Err(odd(format!("Unknown budget target {s}")));
                }
            }
            Value::String(s) => {
                let l: serde_json::Map<String, Value> = s.split(',').filter_map(|p| p.split_once('=')).map(|(k, v)| (k.trim().to_string(), json!(v.trim()))).collect();
                return Want::read(&Value::Object(l));
            }
            Value::Object(m) => {
                if let Some(t) = m.get("target") {
                    if !aim(&mut w, t.as_str().unwrap_or_default()) {
                        return Err(odd(format!("Unknown budget target {t}")));
                    }
                }
                for (k, x) in m.iter().filter(|x| x.0 != "target" && !x.1.is_null()) {
                    if k == "near" {
                        w.near = number(0, x).filter(|x| (0.02..=100.0).contains(x)).ok_or_else(|| odd("Budget near must be the closest viewing distance in meters, e.g. 0.3".into()))?;
                        continue;
                    }
                    if k == "side" {
                        w.side = number(0, x).filter(|x| (64.0..=8192.0).contains(x)).ok_or_else(|| odd("Budget side must be the longest texture edge in pixels, e.g. 2048".into()))? as u32;
                        continue;
                    }
                    let Some(i) = KEYS.iter().position(|n| n == k) else { return Err(odd(format!("Unknown budget key {k}. Options: target, tris, draws, tex, file, side, near"))) };
                    w.most[i] = number(i, x).ok_or_else(|| odd(format!("Budget {k} must be positive{}", if i > 1 { " (MB), or specify \"64MB\"" } else { "" })))?;
                }
            }
            _ => return Err(odd("Budget requires a target name or limits".into())),
        }
        if w.side == 0 && w.near == 0.0 && w.most.iter().all(|x| x.is_infinite()) {
            return Err(odd("Budget specifies no limits".into()));
        }
        Ok(w)
    }

    pub fn over(&self, now: &[f64; 4]) -> [bool; 4] {
        [0, 1, 2, 3].map(|k| now[k] > self.most[k])
    }

    pub fn plain(&self) -> Value {
        let mut j = json!({});
        if !self.target.is_empty() {
            j["target"] = json!(self.target);
        }
        for (k, n) in KEYS.iter().enumerate().filter(|(k, _)| self.most[*k].is_finite()) {
            j[*n] = json!(if k > 1 { self.most[k] / 1e6 } else { self.most[k] });
        }
        if self.side > 0 {
            j["side"] = json!(self.side);
        }
        if self.near > 0.0 {
            j["near"] = json!(self.near);
        }
        j
    }

    fn told(&self) -> Value {
        numbers(&self.most)
    }
}

pub fn numbers(x: &[f64; 4]) -> Value {
    let mb = |x: f64| (x / 1e4).round() / 100.0;
    let mut j = json!({});
    for (k, n) in ["tris", "draws", "tex_mb", "file_mb"].iter().enumerate().filter(|(k, _)| x[*k].is_finite()) {
        j[*n] = if k > 1 { json!(mb(x[k])) } else { json!(x[k] as u64) };
    }
    j
}

pub fn husk(st: &Stage) -> Stage {
    Stage { mats: st.mats.clone(), texs: st.texs.clone(), tiles: st.tiles.clone(), rigs: st.rigs.clone(), clips: st.clips.clone(), clouds: st.clouds.clone(), motions: st.motions.clone(), phys: st.phys.clone(), notes: st.notes.clone(), gear: st.gear.clone(), act: st.act.clone(), budget: st.budget.clone(), ..Stage::default() }
}

pub fn count(st: &Stage, ids: &[String]) -> [f64; 2] {
    ids.iter().map(|i| &st.objs[i]).fold([0.0; 2], |s, o| [s[0] + (o.mesh.nt() * o.copies()) as f64, s[1] + draw::draws(o) as f64])
}

fn measure(st: &Stage, ids: &[String], pic: Pic, bytes: usize) -> [f64; 4] {
    let [t, d] = count(st, ids);
    [t, d, tex::used(st, ids).keys().map(|n| tex::memory(&st.texs[n], pic)).sum::<f64>() + 0.0, bytes as f64]
}

fn painted(b: &[u8]) -> f64 {
    let n = u32::from_le_bytes([b[12], b[13], b[14], b[15]]) as usize;
    let j: Value = serde_json::from_slice(&b[20..20 + n]).unwrap_or_default();
    j["images"].as_array().into_iter().flatten().filter_map(|i| j["bufferViews"][i["bufferView"].as_u64()? as usize]["byteLength"].as_f64()).sum()
}

fn fewer(st: &mut Stage, ids: &mut Vec<String>, want: &Want, px: f64, did: &mut Vec<String>) -> (Vec<Group>, BTreeSet<String>) {
    let most = want.most[1];
    let now = |st: &Stage, ids: &[String]| count(st, ids)[1];
    let groups = if now(st, ids) > most { crate::budget_join::join(st, ids, most as usize, want.most[0], px) } else { Vec::new() };
    let mut solid: BTreeSet<String> = groups.iter().filter(|g| g.sheet).map(|g| g.name.clone()).collect();
    if !groups.is_empty() {
        did.push(format!("Merged {} objects into {}{}", groups.iter().map(|g| g.set.len()).sum::<usize>(), groups.len(), if solid.is_empty() { "" } else { " (patterns and textures baked into a shared atlas)" }));
    }
    let before = solid.len();
    let mut l: Vec<(usize, String)> = ids.iter().filter(|i| draw::free(st, i) && !solid.contains(*i)).map(|i| (draw::draws(&st.objs[i]), i.clone())).filter(|x| x.0 > 1).collect();
    l.sort_by(|a, b| b.cmp(a));
    let mut left = now(st, ids) - solid.iter().map(|i| draw::draws(&st.objs[i]).saturating_sub(tris::alone(st, i)) as f64).sum::<f64>();
    for (n, i) in l {
        if left <= most {
            break;
        }
        let alone = tris::alone(st, &i);
        if alone < n {
            left -= (n - alone) as f64;
            solid.insert(i);
        }
    }
    if solid.len() > before {
        did.push(format!("Baked materials from {} objects into one texture set", solid.len() - before));
    }
    (groups, solid)
}

fn capped(st: &Stage, ids: &[String], side: u32) -> Option<Stage> {
    let big: Vec<String> = tex::used(st, ids).keys().map(|n| n.to_string()).filter(|n| side > 0 && st.texs.get(n).is_some_and(|t| t.w.max(t.h) > side)).collect();
    let mut s = (!big.is_empty()).then(|| Stage { objs: st.objs.clone(), ..husk(st) })?;
    for n in big {
        let t = crate::imgfile::shrink((*s.texs[&n]).clone(), side);
        s.texs.insert(n, std::sync::Arc::new(t));
    }
    Some(s)
}

pub fn fit(st: &Stage, ids: &[String], want: &Want, way: Way, tools: &Tools) -> Result<Fitted, ApiError> {
    let small = capped(st, ids, want.side);
    let st = small.as_ref().unwrap_or(st);
    let (own, warn) = (tools.prep)(st, ids)?;
    let (bytes, more) = (tools.write)(own.as_ref().unwrap_or(st), ids, &way)?;
    let was = measure(own.as_ref().unwrap_or(st), ids, way.pic, bytes.len());
    let over = want.over(&was);
    let mut report = json!({"target": want.target, "ok": true, "want": want.told(), "was": numbers(&was), "now": numbers(&was), "did": []});
    if !over.contains(&true) {
        report["most"] = crate::budget_say::most(own.as_ref().unwrap_or(st), ids, way.pic);
        return Ok(Fitted { stage: None, ids: ids.to_vec(), bytes, warn: [warn, more].concat(), way, now: was, report });
    }
    drop((own, bytes));
    let (mut s, mut names, mut way, mut did) = (husk(st), ids.to_vec(), way, Vec::new());
    ids.iter().for_each(|i| drop(s.objs.insert(i.clone(), st.objs[i].clone())));
    let same = draw::twins(&mut s, &mut names);
    if same > 0 {
        did.push(format!("Instanced {same} identical objects"));
    }
    let px = (want.most[2] * 0.75 / 4.0).min(want.most[3] * 2.0).min(6e7);
    if over[1] {
        let (from, to) = draw::palette(&mut s, &names);
        if from > 0 {
            did.push(format!("Merged {from} solid colors into {to} materials using a palette texture"));
        }
    }
    let raw = Stage { objs: s.objs.clone(), ..husk(&s) };
    let apart = names.clone();
    let (groups, solid) = fewer(&mut s, &mut names, want, px, &mut did);
    let mut aim = want.most[0];
    let mut room = if want.most[2].is_finite() { want.most[2] * 0.75 / if matches!(way.pic, Pic::Ktx2) { 1.0 } else { 4.0 } } else { f64::INFINITY };
    if over[2] {
        let (jpg, ktx) = (want.most[2] * 0.75 / 4.0, (want.most[2] * 0.75).min(want.most[3] * 0.7));
        if !way.fixed && ktx > jpg {
            way.pic = Pic::Ktx2;
        }
        room = if matches!(way.pic, Pic::Ktx2) { want.most[2] * 0.75 } else { jpg };
    }
    let mut ladder = crate::budget_level::Ladder::new(&raw, &apart, &solid, &groups);
    let parts = tris::Parts { raw: &raw, joined: &s, groups: &groups, solid: &solid };
    let mut shaped: Option<(f64, Stage, usize, Vec<String>)> = None;
    let mut last = f64::INFINITY;
    let (t, bytes, now, warn) = loop {
        if shaped.as_ref().is_none_or(|x| x.0 != aim) {
            let (t, baked) = tris::shape(&parts, &mut ladder, aim, room.min(px))?;
            let (own, w) = (tools.prep)(&t, &names)?;
            shaped = Some((aim, own.unwrap_or(t), baked, w));
        }
        let (_, base, _, w) = shaped.as_ref().expect("just computed");
        let mut t = Stage { objs: base.objs.clone(), ..husk(base) };
        tex::shrink(&mut t, &names, room);
        if let Some(x) = capped(&t, &names, want.side) {
            t = x;
        }
        let (bytes, more) = (tools.write)(&t, &names, &way)?;
        let now = measure(&t, &names, way.pic, bytes.len());
        let warn = [w.clone(), more].concat();
        if now[3] <= want.most[3] {
            break (t, bytes, now, warn);
        }
        if !way.compact || !way.pack {
            (way.compact, way.pack) = (true, way.compact);
            continue;
        }
        if now[3] > last * 0.97 {
            break (t, bytes, now, warn);
        }
        last = now[3];
        let (pic, all) = (painted(&bytes), now[3]);
        let mesh = all - pic;
        let need = want.most[3] * 0.96;
        let (kp, km) = if pic > mesh { (((need - mesh) / pic).clamp(0.2, 1.0), if mesh > need * 0.8 { 0.5 } else { 1.0 }) } else { (if pic > need * 0.8 { 0.4 } else { 1.0 }, ((need - pic) / mesh).clamp(0.2, 1.0)) };
        if kp < 1.0 {
            room = tex::used(&t, &names).keys().map(|n| tex::pixels(&t.texs[n])).sum::<f64>() * kp;
        }
        if km < 1.0 {
            aim = now[0] * km;
        }
    };
    let baked = shaped.map_or(0, |x| x.2);
    if now[0] < was[0] * 0.98 {
        let e = ladder.error() * 1000.0;
        let e = if e < 1.0 { format!("{e:.2} mm") } else if e < 100.0 { format!("{e:.0} mm") } else { format!("{:.0} cm", e / 10.0) };
        did.push(format!("Triangles {} → {}, mean shape deviation within {e}{}", crate::budget_say::many(was[0]), crate::budget_say::many(now[0]), if baked > solid.len() { format!(", baked detail from {} objects into normal maps", baked - solid.len()) } else { String::new() }));
    }
    let px = |st: &Stage, l: &[String]| tex::used(st, l).keys().map(|n| tex::pixels(&st.texs[n])).sum::<f64>();
    if now[2] < was[2] * 0.98 && px(st, ids) > px(&t, &names) {
        did.push(format!("Textures resized: {:.1} → {:.1} megapixels", px(st, ids) / 1e6, px(&t, &names) / 1e6));
    }
    for (on, text) in [(way.pic == Pic::Ktx2 && over[2] && !way.fixed, "Converted textures to KTX2 for one quarter of the memory (three.js requires KTX2Loader)"), (way.compact && over[3], "Vertex data quantized to integers"), (way.pack && over[3], "Vertex data compressed with meshopt (three.js requires MeshoptDecoder; unsupported in Blender)")] {
        if on {
            did.push(text.into());
        }
    }
    let bad = want.over(&now);
    (report["now"], report["did"], report["ok"]) = (numbers(&now), json!(did), json!(!bad.contains(&true)));
    report["most"] = crate::budget_say::most(&t, &names, way.pic);
    if bad.contains(&true) {
        let (stuck, cut) = crate::budget_say::stuck(&t, &names, want, &now, painted(&bytes), way.pic);
        (report["stuck"], report["cut"]) = (json!(stuck), json!(cut));
    }
    Ok(Fitted { stage: Some(t), ids: names, bytes, warn, way, now, report })
}
