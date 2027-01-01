use crate::budget_draw::{draws, free};
use crate::stage::{Obj, Stage};
use engine_api::{Value, json};
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use std::collections::{BTreeMap, BTreeSet};

const SHEET: f64 = 16.0 * 1024.0 * 1024.0;

fn list<'a>(gear: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    gear[key].as_array().into_iter().flatten()
}

fn names(v: &Value) -> impl Iterator<Item = &str> {
    v.as_array().into_iter().flatten().filter_map(Value::as_str)
}

pub fn geared(st: &Stage) -> BTreeSet<String> {
    let own = crate::glb_act::busy(st).into_iter().chain(list(&st.gear, "solids").filter_map(|s| s["id"].as_str().map(str::to_string)));
    own.chain(list(&st.gear, "joints").flat_map(|j| names(&j["ids"]).chain(j["with"].as_str()).map(str::to_string).collect::<Vec<_>>())).collect()
}

fn rename(v: &mut Value, to: &dyn Fn(&str) -> String) {
    match v {
        Value::Array(l) => l.iter_mut().for_each(|x| rename(x, to)),
        Value::Object(m) => for (k, x) in m.iter_mut() {
            if k != "ids" { rename(x, to); continue; }
            let mut l: Vec<String> = Vec::new();
            names(x).map(to).for_each(|n| if !l.contains(&n) { l.push(n) });
            *x = json!(l);
        },
        _ => {}
    }
}

fn swings(st: &Stage) -> BTreeMap<String, String> {
    let mut out: BTreeMap<String, String> = BTreeMap::new();
    for (k, j) in list(&st.gear, "joints").enumerate() {
        names(&j["ids"]).for_each(|i| out.entry(i.to_string()).or_default().push_str(&format!("{k},")));
    }
    crate::glb_act::busy(st).into_iter().for_each(|i| { let own = format!("{i},"); out.entry(i).or_default().push_str(&own); });
    out
}

fn used(o: &Obj) -> BTreeSet<String> {
    o.mesh.tri_mat.iter().map(|k| o.mesh.mats[*k as usize].clone()).collect()
}

fn drawn(st: &Stage, m: &str) -> bool {
    let m = st.mat(m);
    [&m.normal_tex, &m.data_tex, &m.emit_tex, &m.ao_tex].iter().any(|t| t.is_some()) && !m.base_tex.as_deref().is_some_and(|t| t.starts_with("colors")) || m.base_tex.as_deref().is_some_and(|t| !t.starts_with("colors")) || !m.layers().is_empty()
}

fn blockish(o: &Obj, x: Xf) -> Value {
    let (lo, hi) = o.mesh.bounds();
    let slack = dist(lo, hi) * 0.06;
    let corner = |k: usize| [0, 1, 2].map(|a| if k >> a & 1 == 0 { lo[a] } else { hi[a] });
    if (0..8).all(|k| o.mesh.pos.iter().any(|p| dist(*p, corner(k)) < slack)) {
        return json!({"shape": "box", "lo": lo, "hi": hi, "at": [x.x, x.y, x.z, x.t]});
    }
    let mut far: Vec<V3> = Vec::new();
    for k in 0..27usize {
        let d = [k % 3, k / 3 % 3, k / 9].map(|v| v as f32 - 1.0);
        if d == [0.0; 3] {
            continue;
        }
        let p = o.mesh.pos.iter().map(|p| x.point(*p)).max_by(|a, b| dot(*a, d).total_cmp(&dot(*b, d))).unwrap_or(x.t);
        if !far.iter().any(|q| dist(*q, p) < slack * 0.2) {
            far.push(p);
        }
    }
    json!({"shape": "hull", "points": far})
}

fn merge(st: &mut Stage, ids: &mut Vec<String>, set: &[String], base: &str) -> String {
    let gone: BTreeSet<&String> = set.iter().collect();
    let mut name = base.to_string();
    while st.objs.contains_key(&name) && !gone.contains(&name) {
        name.push('+');
    }
    let mut gear = st.gear.clone();
    if !gear.is_null() {
        let mut solids: Vec<Value> = Vec::new();
        for s in list(&st.gear, "solids") {
            let id = s["id"].as_str().unwrap_or_default();
            match gone.get(&id.to_string()) {
                Some(_) if st.objs[id].inst.len() > 1 => {}
                Some(_) => {
                    let mut v = blockish(&st.objs[id], st.objs[id].places()[0]);
                    v["id"] = json!(name);
                    solids.push(v);
                }
                None => solids.push(s.clone()),
            }
        }
        gear["solids"] = json!(solids);
        let to = |x: &str| if gone.contains(&x.to_string()) { name.clone() } else { x.to_string() };
        for j in gear["joints"].as_array_mut().into_iter().flatten() {
            let mut l: Vec<String> = Vec::new();
            names(&j["ids"]).map(to).for_each(|n| if !l.contains(&n) { l.push(n) });
            j["ids"] = json!(l);
            j["with"] = j["with"].as_str().map_or(Value::Null, |w| json!(to(w)));
        }
        if !gear["interact"].is_null() {
            rename(&mut gear["interact"], &to);
        }
    }
    let mut whole = Mesh::new();
    let mut parts: Vec<Value> = Vec::new();
    for i in set {
        let o = st.objs.remove(i).expect("刚数过");
        o.places().into_iter().for_each(|x| whole.append(&o.mesh, x));
        parts.extend(st.notes.remove(i).map(|mut n| { if let Some(m) = n.as_object_mut() { m.remove("ids"); m.remove("colliders"); } n }).filter(|n| n.as_object().is_some_and(|m| !m.is_empty())));
    }
    ids.retain(|i| !gone.contains(i));
    st.gear = gear;
    st.objs.insert(name.clone(), Obj::new(whole));
    if !parts.is_empty() {
        st.notes.insert(name.clone(), if parts.len() == 1 { parts.remove(0) } else { json!({"parts": parts}) });
    }
    ids.push(name.clone());
    name
}

pub struct Group {
    pub name: String,
    pub set: Vec<String>,
    pub sheet: bool,
}

pub fn join(st: &mut Stage, ids: &mut Vec<String>, most: usize, tris: f64, px: f64) -> Vec<Group> {
    let swing = swings(st);
    let mut out: Vec<Group> = Vec::new();
    let mut groups: BTreeMap<(bool, String), Vec<(usize, String)>> = BTreeMap::new();
    for i in ids.iter().filter(|i| free(st, i)) {
        let o = &st.objs[i];
        let by = swing.get(i).cloned().unwrap_or_default();
        let rich = by.is_empty() && used(o).iter().any(|m| drawn(st, m));
        let (each, n) = (o.mesh.nt(), o.inst.len());
        if n > 1 && (!by.is_empty() || (n * each.min(40)) as f64 > tris.min(3e6) * 0.05 || n * each > 400_000) {
            continue;
        }
        groups.entry((rich, by)).or_default().push((o.mesh.nt() * o.copies(), i.clone()));
    }
    let mut now: usize = ids.iter().map(|i| draws(&st.objs[i])).sum();
    for ((rich, by), mut l) in groups.into_iter().filter(|g| g.1.len() > 1) {
        if now <= most {
            break;
        }
        l.sort();
        let (mut have, mut n) = (BTreeSet::new(), 0);
        for (_, i) in &l {
            if now <= most && n != 1 {
                break;
            }
            let own = used(&st.objs[i]);
            now = now - draws(&st.objs[i]) + if rich { 0 } else { own.iter().filter(|m| !have.contains(*m)).count() };
            have.extend(own);
            n += 1;
        }
        if n < 2 {
            continue;
        }
        let mut set: Vec<String> = l[..n].iter().map(|x| x.1.clone()).collect();
        if !rich {
            let name = merge(st, ids, &set, if by.is_empty() { "merged" } else { &l[n - 1].1 });
            out.push(Group { name, set, sheet: false });
            continue;
        }
        let sheets = ((px / 3.0 / SHEET).round() as usize).clamp(1, 8).min(n);
        let mid = |i: &String| { let (a, b) = st.objs[i].bounds(); a[0] + b[0] + (a[2] + b[2]) * 0.01 };
        set.sort_by(|a, b| mid(a).total_cmp(&mid(b)).then(a.cmp(b)));
        for part in set.chunks(n.div_ceil(sheets)) {
            let name = merge(st, ids, part, "sheet");
            now += draws(&st.objs[&name]).min(1 + crate::budget_tris::alone(st, &name));
            out.push(Group { name, set: part.to_vec(), sheet: true });
        }
    }
    out
}
