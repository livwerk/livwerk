use super::*;

static SHAPES: Memo<Arc<Mesh>> = Memo::new();
static CHILDREN: Memo<Arc<Vec<(u128, bool)>>> = Memo::new();
const LIMIT: usize = 4096;

#[derive(Default)]
pub(super) struct Local {
    shapes: BTreeMap<u128, Arc<Mesh>>,
    pending: BTreeMap<String, (u128, String, Instant, Option<usize>)>,
    children: BTreeMap<u128, Vec<(u128, bool)>>,
    building: BTreeMap<u128, usize>,
    rows: Vec<Value>,
    counts: BTreeMap<String, [usize; 3]>,
    edits: Vec<Value>,
    omitted: usize,
}

pub(super) fn trim() {
    SHAPES.trim(3);
    CHILDREN.trim(6);
}

pub(super) fn link(core: &mut Core, key: u128, geometry: bool) {
    if !cfg!(target_arch = "wasm32") || core.keep.is_none() { return; }
    if let Some(&(parent, _, _)) = core.units.open.last() {
        core.units.local.children.entry(parent).or_default().push((key, geometry));
    }
}

fn refresh(key: u128) {
    let mut stack = vec![key];
    let mut seen = std::collections::BTreeSet::new();
    while let Some(parent) = stack.pop() {
        if !seen.insert(parent) { continue; }
        if let Some(deps) = CHILDREN.get(parent) {
            for &(child, shape) in deps.iter() {
                if shape { let _ = SHAPES.get(child); }
                else if MADE.get(child).is_some() { stack.push(child); }
            }
        }
    }
}

pub(super) fn unit(core: &mut Core, a: &Value, key: u128, source: &str) {
    if source == "memory" && cfg!(target_arch = "wasm32") { refresh(key); }
    let layer = if a["step"].is_number() { "csg" } else { "unit" };
    if let Some(i) = record(core, a, layer, key, source) {
        if let Some(u) = core.units.made.get(&key) {
            core.units.local.rows[i]["originalMs"] = json!(u.ms);
        } else {
            core.units.local.building.insert(key, i);
        }
    }
}

pub(super) fn done(core: &mut Core, key: u128, ms: f32) {
    let local = &mut core.units.local;
    if let Some(i) = local.building.remove(&key) { local.rows[i]["ms"] = json!(ms); }
    if let Some(children) = local.children.remove(&key) { CHILDREN.put(key, Arc::new(children)); }
}

fn digest(text: &str) -> u128 {
    let mut h = Hash::default();
    h.text(text);
    h.end()
}

pub(super) fn start(core: &Core, domain: &str) -> Hash {
    let mut h = Hash::default();
    h.text("livwerk:local:2");
    h.text(domain);
    h.word(core.draft as u32 | (core.bare as u32) << 1);
    if let Some(k) = &core.keep {
        k.stamp(&mut h);
    }
    h
}

pub(super) fn record(core: &mut Core, a: &Value, layer: &str, key: u128, source: &str) -> Option<usize> {
    let path = a["path"].as_str()?;
    if path.is_empty() || a["hush"] == true { return None; }
    let reuse = matches!(source, "session" | "memory" | "disk");
    let local = &mut core.units.local;
    let counts = local.counts.entry(layer.to_string()).or_default();
    counts[if reuse { 0 } else if source == "miss" { 1 } else { 2 }] += 1;
    if local.rows.len() >= LIMIT {
        local.omitted += 1;
        return None;
    }
    let mut row = json!({"path":path,"layer":layer,"reused":reuse,"source":source});
    if key != 0 { row["key"] = json!(format!("{key:032x}")); }
    for k in ["kind", "paths", "frozen", "step", "operand"] {
        if !a[k].is_null() { row[k] = a[k].clone(); }
    }
    if !a["pose"].is_null() {
        row["pose"] = json!(format!("{:032x}", digest(&a["pose"].to_string())));
    }
    let st = core.ctx.get::<Stage>();
    let mut m = Hash::default();
    for name in strs(&a["mats"]).iter().map(String::as_str).chain(a["mat"].as_str()) {
        m.text(name);
        m.text(&format!("{:?}{:?}", st.mats.digest_of(name), st.tiles.digest_of(name)));
    }
    row["material"] = json!(format!("{:032x}", m.end()));
    if !a["objs"].is_null() {
        let mut h = Hash::default();
        for name in strs(&a["objs"]) { h.text(&format!("{:?}", st.objs.digest_of(&name))); }
        row["inputs"] = json!(format!("{:032x}", h.end()));
    }
    local.rows.push(row);
    Some(local.rows.len() - 1)
}

pub(super) fn shape(core: &mut Core, a: &Value) -> Value {
    let id = a["id"].as_str().unwrap_or_default();
    let skip = if core.bare { Some("bare") } else if core.ctx.get::<Stage>().objs.contains_key(id) { Some("append") } else { a["skip"].as_str() };
    if let Some(why) = skip {
        record(core, a, "geometry", 0, why);
        return Value::Null;
    }
    let mut h = start(core, "geometry");
    h.text(a["desc"].as_str().unwrap_or_default());
    let key = h.end();
    link(core, key, true);
    let mat = a["mat"].as_str().unwrap_or("default");
    let mut source = "session";
    let found = core.units.local.shapes.get(&key).cloned().or_else(|| {
        let k = core.keep.as_ref()?;
        source = "memory";
        SHAPES.get(key).or_else(|| {
            source = "disk";
            let b = k.load(key, "g")?;
            let mesh = Arc::new(Mesh::get(&mut In(&b))?);
            SHAPES.put(key, mesh.clone());
            Some(mesh)
        })
    });
    if let Some(mesh) = found {
        let mut m = (*mesh).clone();
        m.mats.fill(mat.to_string());
        let nt = m.nt();
        core.ctx.get_mut::<Stage>().objs.insert(id.to_string(), Obj::new(m));
        core.units.local.shapes.insert(key, mesh);
        if let Some(i) = record(core, a, "geometry", key, source) { core.units.local.rows[i]["tris"] = json!(nt); }
        return json!(true);
    }
    let row = record(core, a, "geometry", key, "miss");
    core.units.local.pending.insert(id.to_string(), (key, mat.to_string(), Instant::now(), row));
    json!(false)
}

pub(super) fn freeze(core: &mut Core, a: &Value) -> Result<Value, ApiError> {
    let id = a["id"].as_str().unwrap_or_default();
    let Some((key, mat, t, row)) = core.units.local.pending.remove(id) else { return Ok(Value::Null) };
    let o = core.ctx.get::<Stage>().obj(id)?;
    if let Some(i) = row {
        let r = &mut core.units.local.rows[i];
        r["tris"] = json!(o.mesh.nt());
        r["ms"] = json!(t.elapsed().as_secs_f64() * 1000.0);
    }
    if o.xf != Xf::ID || !o.inst.is_empty() || o.mesh.mats.len() != 1 || o.mesh.mats[0] != mat || o.rig.is_some() || o.follow.is_some() || o.lod.is_some() || o.proto.is_some() {
        if let Some(i) = row { core.units.local.rows[i]["stored"] = json!(false); }
        return Ok(Value::Null);
    }
    let m = Arc::new(o.mesh.clone());
    if let Some(k) = &core.keep {
        if !cfg!(target_arch = "wasm32") {
            let mut b = Out::default();
            m.put(&mut b);
            k.save(key, "g", &b.0);
        }
        SHAPES.put(key, m.clone());
    }
    core.units.local.shapes.insert(key, m);
    Ok(Value::Null)
}

pub(super) fn edited(core: &mut Core, a: &Value) -> Value {
    core.units.local.edits.extend(a["edits"].as_array().into_iter().flatten().cloned());
    Value::Null
}

pub fn incremental(core: &Core, src: &str, success: bool) -> Value {
    let local = &core.units.local;
    let mut h = start(core, "history");
    h.text(&std::path::absolute(src).unwrap_or_else(|_| src.into()).to_string_lossy());
    let key = h.end();
    let history = core.keep.as_ref().and_then(|k| k.load(key, "inc")).and_then(|b| serde_json::from_slice::<Value>(&b).ok()).unwrap_or_default();
    let mut next = json!({});
    let mut counts = json!({});
    for k in ["unit", "geometry", "csg"] { counts[k] = json!({"hits":0,"rebuilt":0,"bypassed":0}); }
    for (k, [hits, builds, skips]) in &local.counts {
        counts[k] = json!({"hits":hits,"rebuilt":builds,"bypassed":skips});
    }
    let mut nodes = local.rows.clone();
    for row in &mut nodes {
        let id = json!([row["path"], row["layer"], row["step"], row["operand"]]).to_string();
        let was = &history[&id];
        let now = json!([row["key"],row["material"],row["pose"],row["inputs"]]);
        let changed: Vec<_> = ["key", "material", "pose", "inputs"].into_iter().enumerate().filter_map(|(i, k)| (was.is_array() && was[i] != now[i]).then_some(k)).collect();
        let reason = if row["reused"] == true {
            if changed.contains(&"key") { "variant-hit" } else if changed.contains(&"material") { "rebind" } else if changed.contains(&"pose") { "reposition" } else { "exact" }
        } else if row["source"] != "miss" { row["source"].as_str().unwrap_or_default() }
        else if !was.is_array() { "cold" }
        else if !changed.contains(&"key") { "not-resident" }
        else if changed.contains(&"inputs") { "input-changed" }
        else if row["layer"] == "geometry" { "recipe-changed" }
        else if changed.contains(&"material") { "material-changed" }
        else { "subtree-changed" };
        let why = json!(reason);
        row["reason"] = why;
        row["changed"] = json!(changed);
        next[&id] = now;
    }
    if success && let Some(k) = &core.keep {
        if let Some(previous) = history.as_object() {
            for (id, fields) in previous {
                if next.as_object().is_some_and(|x| x.len() >= LIMIT) { break; }
                if next[id].is_null() { next[id] = fields.clone(); }
            }
        }
        k.save(key, "inc", next.to_string().as_bytes());
    }
    json!({"counts":counts,"nodes":nodes,"omitted":local.omitted,"edits":local.edits})
}
