use crate::glb_out::Out;
use crate::q;
use crate::stage::{Obj, Stage};
use engine_api::{ApiError, Value, json};
use engine_assets::glb::Glb;
use engine_assets::gltf_phys::{self, Physics, Shape};
use engine_assets::gltf_splat::{self, Cloud};
use engine_core_base::{fm, srgb};
use engine_core_mesh::v::*;
use std::collections::{BTreeMap, BTreeSet};
use std::f32::consts::PI;
use std::sync::Arc;

pub const PHYS: &str = "KHR_physics_rigid_bodies";
pub const SHAPES: &str = "KHR_implicit_shapes";
const LIGHTS: &str = "KHR_lights_punctual";
const SPLAT: &str = "KHR_gaussian_splatting";

#[derive(Clone)]
pub struct Splat {
    pub cloud: Arc<Cloud>,
    pub xf: Xf,
}

#[derive(Clone, Default)]
pub struct Extra {
    pub clouds: Vec<(String, Splat)>,
    pub phys: Vec<(String, Value)>,
    pub lamps: Vec<[f32; 13]>,
    pub sun: Option<[f32; 6]>,
}

pub fn fx(v: V3) -> V3 {
    [-v[0], v[1], v[2]]
}

fn lights(g: &Glb, world: &dyn Fn(usize) -> Xf, out: &mut Extra) {
    let all = &g.json["extensions"][LIGHTS]["lights"];
    let f = |v: &Value, d: f32| v.as_f64().map_or(d, |x| x as f32);
    for (ni, n) in g.arr("nodes").iter().enumerate() {
        let Some(l) = n["extensions"][LIGHTS]["light"].as_u64().map(|i| &all[i as usize]).filter(|l| l.is_object()) else { continue };
        let w = world(ni);
        let (at, axis) = (fx(w.t), fx(norm_or(mul(w.z, -1.0), [0.0, -1.0, 0.0])));
        let c: [f32; 3] = std::array::from_fn(|k| f(&l["color"][k], 1.0));
        let power = f(&l["intensity"], 1.0) / PI;
        if l["type"].as_str() == Some("directional") {
            let from = mul(axis, -1.0);
            let flat = fm::sqrtf(from[0] * from[0] + from[2] * from[2]);
            out.sun.get_or_insert([fm::atan2f(from[0], from[2]).to_degrees(), fm::atan2f(from[1], flat).to_degrees(), c[0], c[1], c[2], power]);
            continue;
        }
        let cone = if l["type"].as_str() == Some("spot") { f(&l["spot"]["outerConeAngle"], PI / 4.0).to_degrees().min(75.0) } else { 0.0 };
        let range = f(&l["range"], fm::sqrtf(power / 0.004)).clamp(0.3, 100.0);
        out.lamps.push([at[0], at[1], at[2], c[0], c[1], c[2], power, range, 0.05, cone, axis[0], axis[1], axis[2]]);
    }
}

fn bodies(g: &Glb, p: &Physics, name: &str, out: &mut Extra) {
    let nodes = g.arr("nodes");
    let mut parent = vec![usize::MAX; nodes.len()];
    for (i, n) in nodes.iter().enumerate() {
        n["children"].as_array().into_iter().flatten().filter_map(Value::as_u64).filter(|c| (*c as usize) < nodes.len()).for_each(|c| parent[c as usize] = i);
    }
    let above = |mut n: usize| (0..1000).find_map(|_| {
        if p.motions.iter().any(|m| m.node == n) {
            return Some(Some(n));
        }
        n = parent[n];
        (n == usize::MAX).then_some(None)
    }).flatten();
    for (ni, n) in nodes.iter().enumerate().filter(|(_, n)| n["mesh"].is_u64()) {
        let body = above(ni);
        let Some(c) = p.colliders.iter().find(|c| if body.is_some() { above(c.node) == body } else { c.node == ni }) else { continue };
        let shape = match &c.shape {
            Shape::Box(_) | Shape::Plane { .. } => "box",
            Shape::Sphere(_) => "sphere",
            Shape::Capsule { .. } => "capsule",
            Shape::Cylinder { .. } => "cylinder",
            Shape::Mesh { convex: true, .. } => "hull",
            Shape::Mesh { .. } => "mesh",
        };
        let m = body.and_then(|b| p.motions.iter().find(|m| m.node == b));
        let mut v = json!({"shape": shape, "kind": if c.trigger { "trigger" } else if m.is_some() { "dynamic" } else { "static" }, "friction": c.friction, "bounce": c.bounce});
        if let Some(x) = m.and_then(|m| m.mass) {
            v["mass"] = json!(x);
        }
        let nn = n["name"].as_str().map(str::to_string).unwrap_or_else(|| format!("node{ni}"));
        out.phys.push((format!("{name}.{nn}"), v));
    }
}

pub fn read(g: &Glb, name: &str, split: bool, world: &dyn Fn(usize) -> Xf, notes: &mut Vec<String>) -> Result<Extra, ApiError> {
    let mut out = Extra::default();
    for (ni, n) in g.arr("nodes").iter().enumerate() {
        let Some(mesh) = n["mesh"].as_u64().and_then(|m| g.arr("meshes").get(m as usize)) else { continue };
        for prim in mesh["primitives"].as_array().into_iter().flatten().filter(|p| gltf_splat::is_splat(p)) {
            let cloud = Arc::new(gltf_splat::read(g, prim).map_err(crate::glb_in::bad)?);
            let nn = n["name"].as_str().map(str::to_string).unwrap_or_else(|| format!("splat{ni}"));
            let mut id = format!("{name}.{nn}");
            while out.clouds.iter().any(|c| c.0 == id) {
                id.push('+');
            }
            out.clouds.push((id, Splat { cloud, xf: world(ni) }));
        }
    }
    lights(g, world, &mut out);
    if let Some(p) = gltf_phys::read(g, notes) {
        if split {
            bodies(g, &p, name, &mut out);
            notes.push(format!("Has {} rigid bodies: their shapes follow the bounding box or mesh of the object; joints and collision groups were left out", p.motions.len()));
        } else {
            notes.push("The file has rigid bodies, which are lost when merging into one object. Use split: true to keep them".into());
        }
    }
    Ok(out)
}

pub fn put(node: &mut Value, m: Xf) {
    match q::decompose(m) {
        Some((t, r, s)) => (node["translation"], node["rotation"], node["scale"]) = (json!(t), json!(r), json!(s)),
        None => node["matrix"] = json!([m.x[0], m.x[1], m.x[2], 0.0, m.y[0], m.y[1], m.y[2], 0.0, m.z[0], m.z[1], m.z[2], 0.0, m.t[0], m.t[1], m.t[2], 1.0]),
    }
}

fn cloud(o: &mut Out, c: &Cloud, pack: bool) -> Value {
    let n = c.pos.len();
    let loose = |o: &mut Out, d: &[[f32; 3]], bits: i32| -> usize {
        let flat = d.as_flattened();
        if !pack {
            return o.floats(flat, "VEC3", 3, false, Some(34962));
        }
        let i = o.packed(&crate::glb_pack::rough(flat, bits), 12, json!({"componentType": 5126, "count": n, "type": "VEC3"}));
        let v = o.accs[i]["bufferView"].as_u64().unwrap_or(0) as usize;
        o.views[v]["@filter"] = json!("EXPONENTIAL");
        i
    };
    let mut at = json!({});
    at[format!("{SPLAT}:SCALE")] = json!(loose(o, &c.scale, 12));
    for (k, s) in c.sh.iter().enumerate() {
        let l = [0, 1, 1, 1, 2, 2, 2, 2, 2, 3, 3, 3, 3, 3, 3, 3][k];
        at[format!("{SPLAT}:SH_DEGREE_{l}_COEF_{}", k - l * l)] = json!(loose(o, s, if l == 0 { 12 } else { 8 }));
    }
    at["POSITION"] = json!(o.floats(c.pos.as_flattened(), "VEC3", 3, true, Some(34962)));
    if pack {
        let r: Vec<u8> = c.rot.iter().flatten().flat_map(|x| ((x * 32767.0).round().clamp(-32767.0, 32767.0) as i16).to_le_bytes()).collect();
        at[format!("{SPLAT}:ROTATION")] = json!(o.packed(&r, 8, json!({"componentType": 5122, "normalized": true, "count": n, "type": "VEC4"})));
    } else {
        at[format!("{SPLAT}:ROTATION")] = json!(o.floats(c.rot.as_flattened(), "VEC4", 4, false, Some(34962)));
    }
    at[format!("{SPLAT}:OPACITY")] = json!(o.floats(&c.opacity, "SCALAR", 1, false, Some(34962)));
    let col: Vec<u8> = (0..n).flat_map(|i| {
        let v = c.sh[0][i].map(|x| (0.5 + 0.282_094_8 * x).clamp(0.0, 1.0));
        let l = v.map(|x| if c.linear { x } else { srgb::to_linear((x * 255.0 + 0.5) as u8) });
        [l[0], l[1], l[2], c.opacity[i]].map(|x| (x * 255.0 + 0.5) as u8)
    }).collect();
    at["COLOR_0"] = json!(o.packed(&col, 4, json!({"componentType": 5121, "normalized": true, "count": n, "type": "VEC4"})));
    let mut prim = json!({"mode": 0, "attributes": at});
    prim["extensions"][SPLAT] = json!({"kernel": "ellipse", "colorSpace": if c.linear { "lin_rec709_display" } else { "srgb_rec709_display" }});
    prim
}

pub struct Doc<'a> {
    pub nodes: &'a mut Vec<Value>,
    pub roots: &'a mut Vec<usize>,
    pub meshes: &'a mut Vec<Value>,
    pub of: &'a BTreeMap<String, usize>,
    pub used: &'a mut BTreeSet<&'static str>,
    pub top: Value,
}

impl Doc<'_> {
    fn root(&mut self, node: Value) {
        self.nodes.push(node);
        self.roots.push(self.nodes.len() - 1);
    }

    pub fn clouds<'s>(&mut self, o: &mut Out, list: impl Iterator<Item = (&'s String, &'s Splat)>, pack: bool) {
        for (id, s) in list {
            self.meshes.push(json!({"name": id, "primitives": [cloud(o, &s.cloud, pack)]}));
            let mut node = json!({"name": id, "mesh": self.meshes.len() - 1});
            put(&mut node, s.xf);
            self.root(node);
            self.used.insert(SPLAT);
        }
    }

    pub fn lamps(&mut self, rows: &[[f32; 13]], sun: Option<[f32; 6]>) {
        let mut list = Vec::new();
        let mut add = |doc: &mut Self, at: V3, axis: V3, l: Value| {
            let (a, h) = (fx(axis), norm_or(add(fx(axis), [0.0, 0.0, -1.0]), Y));
            let r = if a[2] > 0.9999 { [0.0, 1.0, 0.0, 0.0] } else { let c = cross([0.0, 0.0, -1.0], h); [c[0], c[1], c[2], dot([0.0, 0.0, -1.0], h)] };
            let mut node = json!({"name": format!("light.{}", list.len()), "translation": fx(at), "rotation": r});
            node["extensions"][LIGHTS] = json!({"light": list.len()});
            list.push(l);
            doc.root(node);
        };
        if let Some([yaw, pitch, r, g, b, k]) = sun {
            let (y, p) = (yaw.to_radians(), pitch.to_radians());
            let from = [fm::sinf(y) * fm::cosf(p), fm::sinf(p), fm::cosf(y) * fm::cosf(p)];
            add(self, [0.0; 3], mul(from, -1.0), json!({"type": "directional", "color": [r, g, b], "intensity": k * PI}));
        }
        for r in rows {
            let mut l = json!({"type": if r[9] > 0.0 { "spot" } else { "point" }, "color": [r[3], r[4], r[5]], "intensity": r[6] * PI, "range": r[7]});
            if r[9] > 0.0 {
                l["spot"] = json!({"innerConeAngle": r[9].to_radians() * 0.8, "outerConeAngle": r[9].to_radians()});
            }
            add(self, [r[0], r[1], r[2]], [r[10], r[11], r[12]], l);
        }
        if !list.is_empty() {
            self.top[LIGHTS] = json!({"lights": list});
            self.used.insert(LIGHTS);
        }
    }

    pub fn bodies(&mut self, st: &Stage, warn: &mut Vec<String>) {
        let (mut shapes, mut mats) = (Vec::new(), Vec::new());
        for (id, v) in &st.phys {
            let (Some(&node), Some(ob)) = (self.of.get(id), st.objs.get(id)) else { continue };
            if ob.rig.is_some() || ob.follow.is_some() || ob.inst.len() > 1 {
                warn.push(format!("{id}: skinned objects, objects that follow a bone and instances carry no rigid body"));
                continue;
            }
            let kind = v["kind"].as_str().unwrap_or("dynamic");
            mats.push(json!({"staticFriction": v["friction"].as_f64().unwrap_or(0.6), "dynamicFriction": v["friction"].as_f64().unwrap_or(0.6), "restitution": v["bounce"].as_f64().unwrap_or(0.0)}));
            let (geometry, on) = self.geometry(ob, node, v["shape"].as_str().unwrap_or("hull"), &mut shapes);
            let mut body = json!({"geometry": geometry});
            if kind != "trigger" {
                body["physicsMaterial"] = json!(mats.len() - 1);
            }
            self.nodes[on]["extensions"][PHYS][if kind == "trigger" { "trigger" } else { "collider" }] = body;
            if kind == "dynamic" {
                self.nodes[node]["extensions"][PHYS]["motion"] = if v["mass"].is_number() { json!({"mass": v["mass"]}) } else { json!({}) };
            }
        }
        if !mats.is_empty() {
            self.top[PHYS] = json!({"physicsMaterials": mats});
            self.used.insert(PHYS);
        }
        if !shapes.is_empty() {
            self.top[SHAPES] = json!({"shapes": shapes});
            self.used.insert(SHAPES);
        }
    }

    pub fn geometry(&mut self, ob: &Obj, node: usize, shape: &str, shapes: &mut Vec<Value>) -> (Value, usize) {
        if shape == "hull" || shape == "mesh" {
            let on = if self.nodes[node]["mesh"].is_u64() { node } else { self.nodes[node]["children"][0].as_u64().map_or(node, |c| c as usize) };
            return (json!({"mesh": self.nodes[on]["mesh"], "convexHull": shape == "hull"}), on);
        }
        let (lo, hi) = ob.mesh.bounds();
        let s = sub(hi, lo);
        let r = s[0].max(s[2]) * 0.5;
        shapes.push(match shape {
            "sphere" => json!({"type": "sphere", "sphere": {"radius": s[0].max(s[1]).max(s[2]) * 0.5}}),
            "capsule" => json!({"type": "capsule", "capsule": {"height": (s[1] - 2.0 * r).max(1e-4), "radiusTop": r, "radiusBottom": r}}),
            "cylinder" => json!({"type": "cylinder", "cylinder": {"height": s[1].max(1e-4), "radiusTop": r, "radiusBottom": r}}),
            _ => json!({"type": "box", "box": {"size": s.map(|x| x.max(1e-4))}}),
        });
        self.nodes.push(json!({"name": "collider", "translation": fx(mul(add(lo, hi), 0.5))}));
        let on = self.nodes.len() - 1;
        match self.nodes[node]["children"].as_array_mut() {
            Some(c) => c.push(json!(on)),
            None => self.nodes[node]["children"] = json!([on]),
        }
        (json!({"shape": shapes.len() - 1}), on)
    }
}
