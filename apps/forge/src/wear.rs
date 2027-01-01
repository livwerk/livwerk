use crate::args;
use crate::digest::{Hash, In, Out, Pack, Sink};
use crate::stage::{Mat, Obj, Stage, Tex, stage};
use crate::wear_size::{Eye, fit, look};
use engine_api::{ApiError, Registry, Value, json};
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, Xf};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const TEMP: &str = "\u{1}wear";
pub const OWN: &str = "·旧";
pub const SPOT: &str = "_SPOT";

fn places(v: &Value, some: f32, seed: u32) -> Vec<Value> {
    let n = |k: &str| v[k].as_f64().map(|x| x as f32);
    let cosine = |d: f32| engine_core_base::fm::cosf(rad(d.clamp(0.0, 180.0)));
    let mut out = Vec::new();
    if let Some(d) = n("top") {
        out.push(if d > 90.0 { json!({"kind": "down", "lo": -cosine(d - 14.0), "hi": -cosine(d + 14.0)}) } else { json!({"kind": "up", "lo": cosine(d + 14.0), "hi": cosine(d - 14.0)}) });
    }
    if let Some(x) = n("foot") {
        out.push(json!({"kind": "foot", "lo": 0.0, "hi": x / 1000.0, "seed": seed}));
    }
    if let Some(x) = n("hollow") {
        out.push(json!({"kind": "hole", "lo": x / 1000.0, "hi": x * 0.00015}));
    }
    if let Some(x) = n("edge") {
        out.push(json!({"kind": "chip", "hi": x / 1000.0, "lo": some, "seed": seed}));
    }
    out
}

fn cloud(size: [f32; 2], some: f32, seed: u32) -> Value {
    let e = (0.5 - some) * 1.8;
    json!({"kind": "noise", "scale": [1000.0 / size[0], 1000.0 / size[1], 1000.0 / size[0]], "lo": 0.5 + 0.41 * (e - 0.28), "hi": 0.5 + 0.41 * (e + 0.28), "seed": seed})
}

fn plan(v: &Value, base: &str) -> Value {
    let size = args::floats(v, "size");
    let a = size.first().copied().unwrap_or(5.0);
    let (some, seed) = (args::f(v, "amount", 0.5).clamp(0.0, 1.0), args::u(v, "seed", 1));
    let mut masks = places(v, some, seed);
    let mut out = match (v["mat"].as_str(), v["color"].is_null()) {
        (Some(m), _) => json!({"mat": m, "uv": true, "vary": 0}),
        (None, false) => json!({"color": v["color"], "tint": true, "only": true}),
        _ => json!({"mat": base, "uv": true, "vary": 0, "tint": true, "only": true}),
    };
    match v["shape"].as_str() {
        Some("drip") => masks.push(json!({"kind": "trail"})),
        Some("noise") if v["mat"].is_null() => masks.push(cloud([a, size.get(1).copied().unwrap_or(a)], some, seed)),
        Some(_) => {}
        None => {
            if v["edge"].is_null() && v["amount"].is_number() {
                let wide = v["foot"].as_f64().map(|x| x * 0.3).or(v["hollow"].as_f64().map(|x| x * 5.0)).unwrap_or(70.0) as f32;
                masks.push(cloud([wide; 2], some, seed));
            }
        }
    }
    for k in ["rough", "metal", "mix"] {
        if v[k].is_number() {
            out[k] = v[k].clone();
        }
    }
    out["mask"] = Value::Array(masks);
    out
}

fn swap(whole: &Mesh, k: u16, new: &Mesh) -> Mesh {
    let (mut out, from) = (whole.clone(), whole.nt());
    out.append(new, Xf::ID);
    let (old, mats) = (out.idx.clone(), out.tri_mat.clone());
    let mut next = from;
    let same = whole.tri_mat.iter().filter(|m| **m == k).count() == new.nt();
    let mut order: Vec<usize> = (0..from).filter_map(|t| {
        if whole.tri_mat[t] != k { return Some(t) }
        next += 1;
        same.then_some(next - 1)
    }).collect();
    if !same {
        order.extend(from..mats.len());
    }
    out.idx = order.iter().flat_map(|t| old[t * 3..t * 3 + 3].to_vec()).collect();
    out.tri_mat = order.iter().map(|t| mats[*t]).collect();
    out.compact();
    out
}

pub(crate) fn part(m: &Mesh, k: u16) -> Mesh {
    let mut out = m.clone();
    let keep: Vec<usize> = (0..m.nt()).filter(|t| m.tri_mat[*t] == k).collect();
    out.idx = keep.iter().flat_map(|t| m.idx[t * 3..t * 3 + 3].to_vec()).collect();
    out.tri_mat = vec![0; keep.len()];
    out.mats = vec![m.mats[k as usize].clone()];
    out.compact();
    out
}

struct Site {
    id: String,
    x: Xf,
    lo: V3,
    hi: V3,
}

fn root(id: &str) -> &str {
    id.split('.').next().unwrap_or_default()
}

fn homes(st: &Stage) -> HashMap<(&str, usize), &str> {
    st.names.iter().filter_map(|(k, v)| Some(((k.split('|').next()?, k.rsplit('#').next()?.parse().ok()?), root(v)))).collect()
}

fn sites(st: &Stage) -> HashMap<String, Vec<Site>> {
    let (all, home): (Vec<(&String, &Obj)>, _) = (st.objs.iter().filter(|(id, _)| id.as_str() != TEMP).collect(), homes(st));
    let boxed = crate::par::rows(all.len() as u32, &|i| {
        let (lo, hi) = all[i as usize].1.mesh.bounds();
        all[i as usize].1.places().into_iter().take(1024).map(|x| (x, (0..8).map(|k| x.point([0, 1, 2].map(|i| if k >> i & 1 == 0 { lo[i] } else { hi[i] }))).fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| (vmin(l, p), vmax(h, p))))).collect::<Vec<_>>()
    });
    let mut out: HashMap<String, Vec<Site>> = HashMap::new();
    for ((id, _), l) in all.iter().zip(boxed) {
        for (n, (x, (lo, hi))) in l.into_iter().enumerate() {
            out.entry(home.get(&(id.as_str(), n)).unwrap_or(&root(id)).to_string()).or_default().push(Site { id: id.to_string(), x, lo, hi });
        }
    }
    out
}

fn around(st: &Stage, all: &HashMap<String, Vec<Site>>, (own, home): (&str, &str), m: &Mesh, from: &[String]) -> Vec<[V3; 3]> {
    let (lo, hi) = m.bounds();
    let far = dist(lo, hi) * 0.05;
    let inside = |p: &[V3; 3]| (0..3).all(|k| p.iter().any(|p| p[k] > lo[k] - far) && p.iter().any(|p| p[k] < hi[k] + far));
    let mut out = Vec::new();
    for s in all.get(home).into_iter().flatten().filter(|s| s.id != own && (0..3).all(|k| s.hi[k] > lo[k] - far && s.lo[k] < hi[k] + far) && (from.is_empty() || s.id.split('.').any(|q| from.iter().any(|f| q.split('#').next() == Some(f))))) {
        let Some(o) = st.objs.peek(&s.id) else { continue };
        out.extend((0..o.mesh.nt()).map(|t| o.mesh.tri_pos(t).map(|p| s.x.point(p))).filter(inside));
    }
    let skip = out.len().div_ceil(300_000).max(1);
    out.into_iter().step_by(skip).collect()
}

fn mine(o: &Obj, mat: &str) -> Option<Mesh> {
    let k = o.mesh.mats.iter().position(|m| m == mat)? as u16;
    Some(part(&o.mesh, k)).filter(|x| x.nt() > 0)
}

pub(crate) struct Job {
    pub ids: Vec<String>,
    mat: String,
    into: String,
    pub own: Mesh,
    xf: Xf,
    layers: Vec<Value>,
    pub size: u32,
    pub fixed: Option<u32>,
    pub want: f32,
    pub near: f32,
    others: Vec<Vec<[V3; 3]>>,
    key: u128,
}

struct Made {
    mesh: Mesh,
    mat: Mat,
    texs: Vec<(String, Arc<Tex>)>,
}

fn drips(l: &[Value]) -> impl Iterator<Item = (usize, &Value)> {
    l.iter().enumerate().filter(|(_, l)| l["shape"] == "drip")
}

fn turned(xf: Xf, h: &mut Hash) {
    [xf.x, xf.y, xf.z].iter().flatten().for_each(|x| h.word(((x * 1e4).round() as i32) as u32));
}

fn jobs(st: &Stage, w: &Value) -> Vec<Job> {
    let mat = args::s(w, "mat", "");
    let layers = w["layers"].as_array().cloned().unwrap_or_default();
    let mut at: HashMap<u128, usize> = HashMap::new();
    let mut out: Vec<Job> = Vec::new();
    for (id, o) in st.objs.iter() {
        let Some(own) = mine(o, mat) else { continue };
        let whole = o.places()[0];
        let xf = Xf { t: [0.0; 3], ..whole };
        let mut h = Hash::default();
        own.put(&mut h);
        turned(xf, &mut h);
        let next = out.len();
        let k = *at.entry(h.end()).or_insert(next);
        if k < next {
            out[k].ids.push(id.clone());
            continue;
        }
        let into = if next == 0 { format!("{mat}{OWN}") } else { format!("{mat}{OWN}{}", next + 1) };
        out.push(Job { ids: vec![id.clone()], mat: mat.into(), into, own, xf, layers: layers.clone(), size: 0, fixed: w["size"].as_u64().map(|x| x as u32), want: 0.0, near: 0.0, others: Vec::new(), key: 0 });
    }
    out
}

fn sealed(st: &Stage, all: &mut [Job]) {
    let table = if all.iter().any(|j| drips(&j.layers).next().is_some()) { sites(st) } else { HashMap::new() };
    let home = homes(st);
    let met = crate::par::rows(all.len() as u32, &|i| {
        let j = &all[i as usize];
        let id = j.ids[0].as_str();
        let Some(whole) = st.objs.peek(&j.ids[0]).map(|o| o.places()[0]) else { return Vec::new() };
        let mut world = j.own.clone();
        world.transform(whole);
        drips(&j.layers).map(|(_, l)| around(st, &table, (id, home.get(&(id, 0)).copied().unwrap_or(root(id))), &world, &args::strs(l, "from")).into_iter().map(|q| q.map(|p| sub(p, whole.t))).collect()).collect()
    });
    all.iter_mut().zip(met).for_each(|(j, m)| j.others = m);
    for j in all {
        let mut h = Hash::default();
        j.own.put(&mut h);
        turned(j.xf, &mut h);
        h.text(&format!("{}{:?}", j.size, j.layers));
        for l in &j.others {
            h.word(l.len() as u32);
            l.iter().flatten().flatten().for_each(|x| h.word(((x * 1e4).round() as i32) as u32));
        }
        for m in skins(j) {
            h.text(&format!("{m}{:?}{:?}{:?}", st.mats.digest_of(&m), st.tiles.digest_of(&m), pictures(st, &m).iter().map(|t| st.texs.digest_of(t)).collect::<Vec<_>>()));
        }
        j.key = h.end();
    }
}

fn skins(j: &Job) -> Vec<String> {
    std::iter::once(j.mat.clone()).chain(j.layers.iter().filter_map(|l| l["mat"].as_str().map(str::to_string))).collect()
}

fn pictures(st: &Stage, mat: &str) -> Vec<String> {
    let m = st.mat(mat);
    let more = |k: &str| m.base_tex.as_deref().and_then(|t| t.strip_suffix(".base")).map(|t| format!("{t}.{k}"));
    let (high, brick) = (more("height"), more("brick"));
    [m.base_tex, m.normal_tex, m.data_tex, m.emit_tex, high, brick].into_iter().flatten().collect()
}

fn bench(st: &Stage, j: &Job) -> Stage {
    let mut out = Stage::default();
    for m in skins(j) {
        pictures(st, &m).into_iter().for_each(|t| if let Some(x) = st.texs.get(&t) { out.texs.insert(t, x.clone()); });
        if let Some(t) = st.tiles.get(&m) {
            out.tiles.insert(m.clone(), *t);
        }
        out.mats.insert(m.clone(), st.mat(&m));
    }
    let mut t = Obj::new(j.own.clone());
    t.xf = j.xf;
    out.objs.insert(TEMP.into(), t);
    out
}

fn bake(mut st: Stage, j: &Job) -> Result<Made, ApiError> {
    let mut layers = vec![json!({"mat": j.mat, "uv": true, "vary": 0})];
    layers.extend(j.layers.iter().map(|l| plan(l, &j.mat)));
    let mut world = j.own.clone();
    world.transform(j.xf);
    let trails: Vec<_> = drips(&j.layers).zip(&j.others).map(|((i, l), others)| {
        let s = args::floats(l, "size");
        let wide = s.first().copied().unwrap_or(6.0) / 1000.0;
        let long = s.get(1).map_or(wide * 18.0, |x| x / 1000.0);
        (i + 1, wide, crate::drip::Trails::new(&world, others, &crate::drip::Ask { wide, long, amount: args::f(l, "amount", 0.5).clamp(0.0, 1.0), seed: args::u(l, "seed", 1) }))
    }).collect();
    crate::cmd_layers::run_with(&mut st, &json!({"id": TEMP, "into": TEMP, "size": j.size, "ao": false, "seams": j.layers.iter().any(|l| l["seams"] == true), "layers": layers}), &trails)?;
    let (from, mut mat) = (st.mat(&j.mat), st.mat(TEMP));
    from.params.iter().filter(|(k, _)| !["surf.rough_map", "surf.metal", "surf.normal", "surf.emit_rgb"].contains(&k.as_str())).for_each(|(k, v)| drop(mat.params.insert(k.clone(), v.clone())));
    mat.two_sided = from.two_sided;
    let texs = ["base", "normal", "data", "emit"].iter().filter_map(|k| Some((k.to_string(), st.texs.get(&format!("{TEMP}.{k}"))?.clone()))).collect();
    Ok(Made { mesh: st.obj(TEMP)?.mesh.clone(), mat, texs })
}

fn kept(b: &[u8]) -> Option<Made> {
    let mut r = In(b);
    let (mesh, mat, n) = (Pack::get(&mut r)?, Pack::get(&mut r)?, r.word()?);
    Some(Made { mesh, mat, texs: (0..n).map(|_| Some((r.text()?, Pack::get(&mut r)?))).collect::<Option<_>>()? })
}

fn made(st: &Stage, all: &[Job]) -> Result<Vec<Made>, ApiError> {
    let store = crate::keep::shared();
    let key = |j: &Job| store.as_ref().map(|s| { let mut h = Hash::default(); s.stamp(&mut h); h.text(&format!("{:x}", j.key)); h.end() });
    let benches: Vec<Mutex<Option<Stage>>> = all.iter().map(|j| Mutex::new(Some(bench(st, j)))).collect();
    crate::par::rows(all.len() as u32, &|i| {
        let j = &all[i as usize];
        if let Some(x) = key(j).and_then(|k| store.as_ref()?.load(k, "w")).and_then(|b| kept(&b)) {
            return Ok(x);
        }
        let own = benches[i as usize].lock().ok().and_then(|mut b| b.take()).unwrap_or_default();
        let x = bake(own, j)?;
        if let (Some(s), Some(k)) = (&store, key(j)) {
            let mut o = Out::default();
            x.mesh.put(&mut o);
            Pack::put(&x.mat, &mut o);
            o.word(x.texs.len() as u32);
            x.texs.iter().for_each(|(k, t)| { o.text(k); t.put(&mut o) });
            s.save(k, "w", &o.0);
        }
        Ok(x)
    }).into_iter().collect()
}

fn wear(st: &mut Stage, a: &Value) -> Result<Value, ApiError> {
    crate::voice::lap("旧化:之前");
    let eyes: Vec<Eye> = a["eyes"].as_array().into_iter().flatten().map(|e| [0, 1, 2, 3, 4, 5, 6, 7].map(|k| e[k].as_f64().unwrap_or(1.0) as f32)).collect();
    let mut all: Vec<Job> = a["worn"].as_array().into_iter().flatten().flat_map(|w| jobs(st, w)).collect();
    crate::voice::lap("旧化:拆件");
    look(st, &mut all, &eyes, a["fine"].as_f64().unwrap_or(0.0) as f32);
    crate::voice::lap("旧化:看镜头");
    let told = fit(&mut all, crate::wear_size::most(st));
    sealed(st, &mut all);
    crate::voice::lap("旧化:排贴图");
    if crate::setting("CLOCK").is_some() {
        let mut by: std::collections::BTreeMap<u32, usize> = Default::default();
        all.iter().for_each(|j| *by.entry(j.size).or_default() += 1);
        crate::voice::err(format!("旧化贴图 {by:?} {told:?}"));
    }
    let done = made(st, &all)?;
    crate::mip::clear();
    crate::voice::lap("旧化:烘好");
    for (j, x) in all.iter().zip(done) {
        let mut mat = x.mat;
        for t in [&mut mat.base_tex, &mut mat.normal_tex, &mut mat.data_tex, &mut mat.emit_tex] {
            *t = t.as_ref().and_then(|t| t.rsplit_once('.')).map(|(_, k)| format!("{}.{k}", j.into));
        }
        x.texs.into_iter().for_each(|(k, t)| drop(st.texs.insert(format!("{}.{k}", j.into), t)));
        st.mats.insert(j.into.clone(), mat);
        let mut mesh = x.mesh;
        mesh.mats = vec![j.into.clone()];
        mesh.attrs.retain(|a| a.name != SPOT);
        for id in &j.ids {
            let whole = st.obj(id)?.mesh.clone();
            if let Some(k) = whole.mats.iter().position(|m| *m == j.mat) {
                st.obj_mut(id)?.mesh = swap(&whole, k as u16, &mesh);
            }
        }
    }
    let marked: Vec<String> = st.objs.iter().filter(|(_, o)| o.mesh.attr(SPOT).is_some()).map(|(k, _)| k.clone()).collect();
    for k in marked {
        st.obj_mut(&k)?.mesh.attrs.retain(|a| a.name != SPOT);
    }
    Ok(json!({"told": told, "mats": all.iter().map(|j| &j.into).collect::<Vec<_>>()}))
}

pub fn register(reg: &mut Registry) {
    reg.command("uv.course", "砖缝绕过墙角:同一种 grid 料的立面按实际尺寸排砖,转角两面是同一块砖的头和身", |ctx, a| crate::course::lay(stage(ctx), a)).open().inner();
    reg.command("stage.spot", "记下每个顶点离这一整件脚底多远(foot 那几层用)", |ctx, a| {
        let ob = stage(ctx).obj_mut(args::s(a, "id", ""))?;
        let (from, x) = (args::v3(a, "from", [0.0; 3])?, ob.xf);
        let vals = ob.mesh.pos.iter().map(|p| { let q = sub(x.point(*p), from); [q[0], q[1], q[2], 0.0] }).collect();
        ob.mesh.attrs.retain(|a| a.name != SPOT);
        ob.mesh.attrs.push(engine_core_mesh::chan::Attr { name: SPOT.into(), dim: 3, dir: false, vals });
        Ok(Value::Null)
    }).open().inner();
    reg.command("stage.wear", "把和形状有关的几层(往下淌的痕、磨亮的棱、只盖一部分的)烘进物体自己的一套贴图:一样的物体共用一套", |ctx, a| wear(stage(ctx), a)).open().inner();
}
