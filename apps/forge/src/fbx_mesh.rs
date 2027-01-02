use crate::clip::{Chan, Clip, Track};
use crate::fbx::{Scene, trs, v3};
use crate::fbx_node::Node;
use crate::q;
use crate::rig::Rig;
use engine_core_mesh::chan::Morph;
use engine_core_mesh::v::*;
use engine_core_mesh::Mesh;
use std::collections::HashMap;

const TICKS: f64 = 46_186_158_000.0;

struct Layer {
    data: Vec<f64>,
    idx: Vec<i64>,
    mapping: String,
    direct: bool,
}

fn layer(g: &Node, elem: &str, data: &str, index: &str) -> Option<Layer> {
    let le = g.kid(elem)?;
    let d = le.val(data)?.floats();
    let mapping = le.val("MappingInformationType").map(|p| p.str().to_string()).unwrap_or_default();
    let direct = le.val("ReferenceInformationType").map(|p| p.str()) != Some("IndexToDirect");
    let idx = if direct { Vec::new() } else { le.val(index).map(|p| p.ints()).unwrap_or_default() };
    Some(Layer { data: d, idx, mapping, direct })
}

impl Layer {
    fn at(&self, corner: usize, cp: usize, poly: usize) -> Option<usize> {
        let k = match self.mapping.as_str() {
            "ByPolygonVertex" => corner,
            "ByPolygon" => poly,
            "AllSame" => 0,
            _ => cp,
        };
        if self.direct { Some(k) } else { self.idx.get(k).and_then(|x| (*x >= 0).then_some(*x as usize)) }
    }
}

pub fn build(g: &Node, mats: &[String], weld: bool) -> Result<(Mesh, Vec<u32>, bool), String> {
    let pts = g.val("Vertices").map(|p| p.floats()).unwrap_or_default();
    let pvi = g.val("PolygonVertexIndex").map(|p| p.ints()).unwrap_or_default();
    let ncp = pts.len() / 3;
    let nl = layer(g, "LayerElementNormal", "Normals", "NormalsIndex");
    let ul = layer(g, "LayerElementUV", "UV", "UVIndex");
    let ml = g.kid("LayerElementMaterial").map(|le| (le.val("Materials").map(|p| p.ints()).unwrap_or_default(), le.val("MappingInformationType").map(|p| p.str().to_string()).unwrap_or_default()));
    let mut m = Mesh::new();
    let ids: Vec<u16> = if mats.is_empty() { vec![m.mat("default")] } else { mats.iter().map(|n| m.mat(n)).collect() };
    let mut cps: Vec<u32> = Vec::new();
    let mut key: HashMap<(usize, [u32; 3], [u32; 2]), u32> = HashMap::new();
    let (mut poly, mut corner) = (0usize, 0usize);
    let mut cur: Vec<u32> = Vec::new();
    for &raw in &pvi {
        let (cp, end) = if raw < 0 { ((-raw - 1) as usize, true) } else { (raw as usize, false) };
        if cp >= ncp {
            return Err(format!("An FBX polygon uses control point {cp}, which does not exist"));
        }
        let ni = nl.as_ref().and_then(|l| l.at(corner, cp, poly)).filter(|i| nl.as_ref().is_some_and(|l| l.data.len() >= i * 3 + 3));
        let ui = ul.as_ref().and_then(|l| l.at(corner, cp, poly)).filter(|i| ul.as_ref().is_some_and(|l| l.data.len() >= i * 2 + 2));
        let nk = match (ni, weld) {
            (Some(i), true) => { let d = &nl.as_ref().unwrap().data; [(d[i * 3] as f32).to_bits(), (d[i * 3 + 1] as f32).to_bits(), (d[i * 3 + 2] as f32).to_bits()] }
            (Some(i), false) => [i as u32, (i as u64 >> 32) as u32, 1],
            (None, _) => [u32::MAX, 0, 2],
        };
        let uk = match (ui, weld) {
            (Some(i), true) => { let d = &ul.as_ref().unwrap().data; [(d[i * 2] as f32).to_bits(), (d[i * 2 + 1] as f32).to_bits()] }
            (Some(i), false) => [i as u32, 1],
            (None, _) => [u32::MAX, 2],
        };
        let k = (cp, nk, uk);
        let id = *key.entry(k).or_insert_with(|| {
            let p = [pts[cp * 3] as f32, pts[cp * 3 + 1] as f32, pts[cp * 3 + 2] as f32];
            let n = ni.map(|i| { let d = &nl.as_ref().unwrap().data; [d[i * 3] as f32, d[i * 3 + 1] as f32, d[i * 3 + 2] as f32] }).unwrap_or(Y);
            let uv = ui.map(|i| { let d = &ul.as_ref().unwrap().data; [d[i * 2] as f32, 1.0 - d[i * 2 + 1] as f32] }).unwrap_or([0.0; 2]);
            cps.push(cp as u32);
            m.push(p, n, uv, [255; 4])
        });
        cur.push(id);
        corner += 1;
        if end {
            let mi = match &ml {
                Some((l, map)) if map == "ByPolygon" => l.get(poly).copied().unwrap_or(0),
                Some((l, _)) => l.first().copied().unwrap_or(0),
                None => 0,
            };
            let mat = ids.get(mi.max(0) as usize).copied().unwrap_or(ids[0]);
            for k in 1..cur.len().saturating_sub(1) {
                m.push_tri(cur[0], cur[k], cur[k + 1], mat);
            }
            cur.clear();
            poly += 1;
        }
    }
    Ok((m, cps, nl.is_some()))
}

pub fn blendshapes(shapes: &[(String, f32, &Node)], cps: &[u32], m: &mut Mesh, conv: &dyn Fn(usize, V3) -> V3) {
    for (name, w, sh) in shapes {
        let idx = sh.val("Indexes").map(|p| p.ints()).unwrap_or_default();
        let d = sh.val("Vertices").map(|p| p.floats()).unwrap_or_default();
        let mut by_cp: HashMap<u32, V3> = HashMap::new();
        for (k, i) in idx.iter().enumerate() {
            if d.len() >= k * 3 + 3 {
                by_cp.insert(*i as u32, [d[k * 3] as f32, d[k * 3 + 1] as f32, d[k * 3 + 2] as f32]);
            }
        }
        let mut mo = Morph::new(name, m.nv());
        mo.weight = *w;
        for v in 0..m.nv() {
            if let Some(dd) = by_cp.get(&cps[v]) {
                mo.dpos[v] = conv(v, *dd);
            }
        }
        m.morphs.push(mo);
    }
}

fn curve_at(times: &[f64], vals: &[f64], t: f64, d: f64) -> f64 {
    if times.is_empty() || vals.len() != times.len() {
        return d;
    }
    let i = times.partition_point(|x| *x <= t);
    if i == 0 {
        return vals[0];
    }
    if i >= times.len() {
        return vals[vals.len() - 1];
    }
    let s = times[i] - times[i - 1];
    if s <= 0.0 { vals[i] } else { vals[i - 1] + (vals[i] - vals[i - 1]) * (t - times[i - 1]) / s }
}

pub(crate) fn clips(sc: &Scene, bone_of: &HashMap<i64, usize>, rig: &Rig, rn: &str, id: &str, to_engine: &dyn Fn(Xf) -> Xf) -> Vec<(String, Clip)> {
    let mut out = Vec::new();
    let mut stacks: Vec<i64> = sc.objs.iter().filter(|(_, o)| o.0.name == "AnimationStack").map(|(k, _)| *k).collect();
    stacks.sort_unstable();
    for st in stacks {
        let mut anim: HashMap<i64, HashMap<String, [(Vec<f64>, Vec<f64>); 3]>> = HashMap::new();
        let (mut t0, mut t1) = (f64::INFINITY, f64::NEG_INFINITY);
        for layer in sc.kids_of(st, "AnimationLayer") {
            for cn in sc.kids_of(layer, "AnimationCurveNode") {
                let Some((model, prop)) = sc.links.iter().find(|l| l.0 == cn && sc.objs.get(&l.1).is_some_and(|o| o.0.name == "Model")).map(|l| (l.1, l.2.clone())) else { continue };
                let entry = anim.entry(model).or_default().entry(prop).or_insert_with(Default::default);
                for l in sc.links.iter().filter(|l| l.1 == cn && sc.objs.get(&l.0).is_some_and(|o| o.0.name == "AnimationCurve")) {
                    let k = match l.2.as_str() { "d|X" => 0, "d|Y" => 1, "d|Z" => 2, _ => continue };
                    let c = sc.objs[&l.0].0;
                    let times: Vec<f64> = c.val("KeyTime").map(|p| p.ints()).unwrap_or_default().iter().map(|x| *x as f64 / TICKS).collect();
                    let vals = c.val("KeyValueFloat").map(|p| p.floats()).unwrap_or_default();
                    if let (Some(a), Some(b)) = (times.first(), times.last()) {
                        t0 = t0.min(*a);
                        t1 = t1.max(*b);
                    }
                    entry[k] = (times, vals);
                }
            }
        }
        if anim.is_empty() || !t0.is_finite() {
            continue;
        }
        let dur = (t1 - t0).max(1.0 / 30.0);
        let n = (dur * 30.0).round().max(1.0) as usize;
        let times: Vec<f32> = (0..=n).map(|k| (dur * k as f64 / n as f64) as f32).collect();
        let mut clip = Clip { rig: rn.to_string(), duration: dur as f32, ..Clip::default() };
        let mut models: Vec<&i64> = anim.keys().collect();
        models.sort_unstable();
        for m in models {
            let Some(&b) = bone_of.get(m) else { continue };
            let node = sc.objs[m].0;
            let props = &anim[m];
            let comp = |p: &str, k: usize, t: f64, d: V3| -> f32 { props.get(p).map(|c| curve_at(&c[k].0, &c[k].1, t, d[k] as f64) as f32).unwrap_or(d[k]) };
            let (st0, sr0, ss0) = (v3(node.p70("Lcl Translation"), [0.0; 3]), v3(node.p70("Lcl Rotation"), [0.0; 3]), v3(node.p70("Lcl Scaling"), [1.0; 3]));
            let (pre, post) = (v3(node.p70("PreRotation"), [0.0; 3]), v3(node.p70("PostRotation"), [0.0; 3]));
            let (mut tv, mut rv, mut sv) = (Vec::new(), Vec::new(), Vec::new());
            let mut prev = q::QID;
            for t in &times {
                let tt = t0 + *t as f64;
                let tr = [0, 1, 2].map(|k| comp("Lcl Translation", k, tt, st0));
                let rr = [0, 1, 2].map(|k| comp("Lcl Rotation", k, tt, sr0));
                let ss = [0, 1, 2].map(|k| comp("Lcl Scaling", k, tt, ss0));
                let (t, mut r, s) = q::decompose(to_engine(trs(tr, pre, rr, post, ss))).unwrap_or((rig.bones[b].t, rig.bones[b].r, rig.bones[b].s));
                if r[0] * prev[0] + r[1] * prev[1] + r[2] * prev[2] + r[3] * prev[3] < 0.0 {
                    r = [-r[0], -r[1], -r[2], -r[3]];
                }
                prev = r;
                tv.extend_from_slice(&t);
                rv.extend_from_slice(&r);
                sv.extend_from_slice(&s);
            }
            let bone = rig.bones[b].name.clone();
            for (chan, vals, key) in [(Chan::T, tv, "Lcl Translation"), (Chan::R, rv, "Lcl Rotation"), (Chan::S, sv, "Lcl Scaling")] {
                if props.contains_key(key) || chan == Chan::R {
                    clip.tracks.push(Track { bone: bone.clone(), chan, times: times.clone(), vals, step: false });
                }
            }
        }
        let name = sc.objs[&st].1.clone();
        out.push((format!("{id}.{}", if name.is_empty() { "anim".to_string() } else { name }), clip));
    }
    out
}
