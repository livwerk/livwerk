pub(crate) mod reuse;
use crate::clip::Chan;
use crate::glb_inst::{Group, Quant};
use crate::q;
use crate::stage::Stage;
use engine_api::{ApiError, Value, json};
use engine_core_mesh::{Mesh, Xf};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(crate) struct Out {
    pub(crate) bin: Vec<u8>,
    pub(crate) views: Vec<Value>,
    pub(crate) accs: Vec<Value>,
}

impl Out {
    pub(crate) fn view(&mut self, bytes: &[u8], target: Option<u32>) -> usize {
        while self.bin.len() % 4 != 0 {
            self.bin.push(0);
        }
        let mut v = json!({"buffer": 0, "byteOffset": self.bin.len(), "byteLength": bytes.len()});
        if let Some(t) = target {
            v["target"] = json!(t);
        }
        self.bin.extend_from_slice(bytes);
        self.views.push(v);
        self.views.len() - 1
    }
    pub(crate) fn floats(&mut self, data: &[f32], ty: &str, comp: usize, minmax: bool, target: Option<u32>) -> usize {
        let bytes: Vec<u8> = data.iter().flat_map(|x| x.to_le_bytes()).collect();
        let view = self.view(&bytes, target);
        let mut a = json!({"bufferView": view, "componentType": 5126, "count": data.len() / comp, "type": ty});
        if minmax && !data.is_empty() {
            let (mut lo, mut hi) = (vec![f32::INFINITY; comp], vec![f32::NEG_INFINITY; comp]);
            for c in data.chunks_exact(comp) {
                for k in 0..comp {
                    lo[k] = lo[k].min(c[k]);
                    hi[k] = hi[k].max(c[k]);
                }
            }
            a["min"] = json!(lo);
            a["max"] = json!(hi);
        }
        self.accs.push(a);
        self.accs.len() - 1
    }
    pub(crate) fn packed(&mut self, bytes: &[u8], stride: usize, mut acc: Value) -> usize {
        let view = self.view(bytes, Some(34962));
        self.views[view]["byteStride"] = json!(stride);
        acc["bufferView"] = json!(view);
        self.accs.push(acc);
        self.accs.len() - 1
    }
    pub(crate) fn indices(&mut self, idx: &[u32], nv: usize) -> usize {
        let (bytes, ct): (Vec<u8>, u32) = if nv <= 65535 { (idx.iter().flat_map(|i| (*i as u16).to_le_bytes()).collect(), 5123) } else { (idx.iter().flat_map(|i| i.to_le_bytes()).collect(), 5125) };
        let view = self.view(&bytes, Some(34963));
        self.accs.push(json!({"bufferView": view, "componentType": ct, "count": idx.len(), "type": "SCALAR"}));
        self.accs.len() - 1
    }
    fn bytes4(&mut self, data: &[[u8; 4]]) -> usize {
        let view = self.view(&data.concat(), Some(34962));
        self.accs.push(json!({"bufferView": view, "componentType": 5121, "normalized": true, "count": data.len(), "type": "VEC4"}));
        self.accs.len() - 1
    }
    fn shorts4(&mut self, data: &[[u16; 4]]) -> usize {
        let bytes: Vec<u8> = data.iter().flatten().flat_map(|x| x.to_le_bytes()).collect();
        let view = self.view(&bytes, Some(34962));
        self.accs.push(json!({"bufferView": view, "componentType": 5123, "count": data.len(), "type": "VEC4"}));
        self.accs.len() - 1
    }
}

fn flip_mat(m: Xf) -> [f32; 16] {
    [m.x[0], -m.x[1], -m.x[2], 0.0, -m.y[0], m.y[1], m.y[2], 0.0, -m.z[0], m.z[1], m.z[2], 0.0, -m.t[0], m.t[1], m.t[2], 1.0]
}

pub(crate) fn place(node: &mut Value, m: Xf) {
    if m == Xf::ID {
        return;
    }
    match q::decompose(m) {
        Some((t, r, s)) => {
            node["translation"] = json!([-t[0], t[1], t[2]]);
            node["rotation"] = json!([r[0], -r[1], -r[2], r[3]]);
            node["scale"] = json!(s);
        }
        None => node["matrix"] = json!(flip_mat(m)),
    }
}

pub(crate) fn prim_arrays(m: &Mesh, mi: usize) -> (Vec<usize>, Vec<u32>) {
    let mut map = vec![u32::MAX; m.nv()];
    let (mut verts, mut idx): (Vec<usize>, Vec<u32>) = (Vec::new(), Vec::new());
    for t in (0..m.nt()).filter(|t| m.tri_mat[*t] as usize == mi) {
        let [a, b, c] = m.tri(t);
        for v in [a, c, b] {
            if map[v] == u32::MAX {
                map[v] = verts.len() as u32;
                verts.push(v);
            }
            idx.push(map[v]);
        }
    }
    (verts, idx)
}

pub(crate) fn prims(o: &mut Out, m: &Mesh, lod: Option<&str>, quant: Option<Quant>, pack: bool, mat_id: &mut dyn FnMut(&str) -> usize) -> Vec<Value> {
    let mut out = Vec::new();
    let colored = m.col.iter().any(|c| *c != [255; 4]);
    for (mi, name) in m.mats.iter().enumerate() {
        let (verts, idx) = prim_arrays(m, mi);
        if idx.is_empty() {
            continue;
        }
        let own = lod.and_then(|l| crate::low::parted(l, m, mi, &idx));
        let (verts, idx) = if pack && own.is_none() { crate::glb_pack::order(idx, verts) } else { (verts, idx) };
        let (idx, own) = own.map_or((idx, None), |(base, more)| (base, Some(more)));
        let mut attrs = match quant {
            Some(q) => q.attrs(o, m, &verts),
            None => {
                let pos: Vec<f32> = verts.iter().flat_map(|v| [-m.pos[*v][0], m.pos[*v][1], m.pos[*v][2]]).collect();
                let nrm: Vec<f32> = verts.iter().flat_map(|v| [-m.nrm[*v][0], m.nrm[*v][1], m.nrm[*v][2]]).collect();
                let uv: Vec<f32> = verts.iter().flat_map(|v| m.uv[*v]).collect();
                json!({"POSITION": o.floats(&pos, "VEC3", 3, true, Some(34962)), "NORMAL": o.floats(&nrm, "VEC3", 3, false, Some(34962)), "TEXCOORD_0": o.floats(&uv, "VEC2", 2, false, Some(34962))})
            }
        };
        if colored {
            attrs["COLOR_0"] = json!(o.bytes4(&verts.iter().map(|v| m.col[*v]).collect::<Vec<_>>()));
        }
        if m.skinned() {
            attrs["JOINTS_0"] = json!(o.shorts4(&verts.iter().map(|v| m.joints[*v]).collect::<Vec<_>>()));
            let w: Vec<f32> = verts.iter().flat_map(|v| m.weights[*v]).collect();
            attrs["WEIGHTS_0"] = json!(o.floats(&w, "VEC4", 4, false, Some(34962)));
        }
        crate::glb_chan::write_attrs(o, m, &verts, &mut attrs);
        let mut p = json!({"attributes": attrs, "indices": o.indices(&idx, verts.len()), "material": mat_id(name), "mode": 4});
        if let Some(t) = crate::glb_chan::write_targets(o, m, &verts) {
            p["targets"] = t;
        }
        if let Some(method) = lod {
            let levels: Vec<Value> = own.unwrap_or_else(|| crate::lodgen::levels(m, &verts, &idx, method)).iter().map(|(ix, err)| json!({"indices": o.indices(ix, verts.len()), "error": err})).collect();
            if !levels.is_empty() {
                p["extras"] = json!({"lods": levels});
            }
        }
        out.push(p);
    }
    out
}

use crate::glb_pic::Pic;

pub struct Save {
    pub pic: Pic,
    pub cover: bool,
    pub loose: bool,
    pub instancing: bool,
    pub compact: bool,
    pub pack: bool,
    pub still: bool,
    pub sun: Option<[f32; 6]>,
    pub lamps: Vec<[f32; 13]>,
}

pub fn write_opts(st: &Stage, ids: &[String], save: &Save, warn: &mut Vec<String>) -> Result<Vec<u8>, ApiError> {
    let dressed = crate::glb_act::dress(st, warn)?;
    let st = dressed.as_ref().unwrap_or(st);
    let mut o = Out::default();
    let (mut nodes, mut roots, mut meshes, mut skins, mut anims): (Vec<Value>, Vec<usize>, Vec<Value>, Vec<Value>, Vec<Value>) = Default::default();
    let mut materials: Vec<Value> = Vec::new();
    let mut mat_ids: BTreeMap<String, usize> = BTreeMap::new();
    let mut tex_names: Vec<String> = Vec::new();
    let mut used: std::collections::BTreeSet<&'static str> = std::collections::BTreeSet::new();
    let mut rigs: BTreeSet<&str> = BTreeSet::new();
    for id in ids {
        let ob = st.obj(id)?;
        rigs.extend(ob.rig.as_deref());
        rigs.extend(ob.follow.as_ref().map(|f| f.0.as_str()));
    }
    let mut rig_base: BTreeMap<&str, usize> = BTreeMap::new();
    for &name in &rigs {
        let rig = st.rig(name)?;
        let base = nodes.len();
        rig_base.insert(name, base);
        let mut kids: Vec<Vec<usize>> = vec![Vec::new(); rig.bones.len()];
        for (i, b) in rig.bones.iter().enumerate() {
            nodes.push(json!({"name": b.name, "translation": [-b.t[0], b.t[1], b.t[2]], "rotation": [b.r[0], -b.r[1], -b.r[2], b.r[3]], "scale": b.s}));
            if b.parent >= 0 { kids[b.parent as usize].push(base + i) } else { roots.push(base + i) }
        }
        for (i, k) in kids.iter().enumerate().filter(|(_, k)| !k.is_empty()) {
            nodes[base + i]["children"] = json!(k);
        }
    }
    let mut skin_of: BTreeMap<&str, usize> = BTreeMap::new();
    let mut obj_node: BTreeMap<String, usize> = BTreeMap::new();
    let mut same: BTreeMap<String, usize> = BTreeMap::new();
    let mut count: BTreeMap<String, usize> = BTreeMap::new();
    let mut shapes = BTreeMap::new();
    let mut store = None;
    if save.instancing {
        for id in ids {
            if let Some(ob) = st.objs.get(id).filter(|o| o.inst.is_empty() && o.mesh.nt() > 0) {
                let key = crate::glb_same::whole(&ob.mesh);
                *count.entry(key.clone()).or_default() += 1;
                shapes.insert(id.as_str(), key);
            }
        }
    }
    let repeated: BTreeSet<String> = count.into_iter().filter(|x| x.1 > 1).map(|x| x.0).collect();
    for id in ids {
        let ob = st.obj(id)?;
        let groups = if ob.rig.is_some() || ob.follow.is_some() { vec![Group { mesh: ob.mesh.clone(), at: vec![ob.xf] }] } else { crate::glb_inst::groups(ob, save.instancing) };
        for (gi, Group { mut mesh, at }) in groups.into_iter().enumerate() {
        let mut node = json!({"name": if gi == 0 { id.clone() } else { format!("{id}.{gi}") }});
        let mut parent: Option<usize> = None;
        if let Some(rn) = ob.rig.as_deref() {
            let rig = st.rig(rn)?;
            mesh.transform(ob.xf);
            let base = rig_base[rn];
            let skin = match skin_of.get(rn) {
                Some(s) => *s,
                None => {
                    let ibm: Vec<f32> = rig.rest_world().iter().flat_map(|m| flip_mat(m.inverse().unwrap_or(Xf::ID))).collect();
                    skins.push(json!({"name": rn, "joints": (base..base + rig.bones.len()).collect::<Vec<_>>(), "inverseBindMatrices": o.floats(&ibm, "MAT4", 16, false, None)}));
                    skin_of.insert(rn, skins.len() - 1);
                    skins.len() - 1
                }
            };
            node["skin"] = json!(skin);
        } else if let Some((rn, bone)) = &ob.follow {
            let rig = st.rig(rn)?;
            let b = rig.find(bone).ok_or_else(|| ApiError::not_found(format!("Object {id} follows bone {bone}, which skeleton {rn} lacks")).with("bones", rig.bones.iter().map(|b| b.name.as_str()).collect::<Vec<_>>()))?;
            place(&mut node, rig.rest_world()[b].inverse().unwrap_or(Xf::ID).mul(ob.xf));
            parent = Some(rig_base[rn.as_str()] + b);
        } else if at.len() == 1 {
            place(&mut node, at[0]);
        }
        let still = ob.rig.is_none() && ob.follow.is_none() && ob.lod.is_none() && at.len() == 1 && mesh.nt() > 0 && !mesh.skinned() && mesh.morphs.is_empty();
        let shape = (save.instancing && still).then(|| shapes.get(id.as_str()).cloned().unwrap_or_else(|| crate::glb_same::whole(&mesh)));
        if let Some(m) = shape.as_ref().and_then(|key| same.get(key)) {
                let (lo, hi) = mesh.bounds();
                let home = Xf { t: engine_core_mesh::v::mul(engine_core_mesh::v::add(lo, hi), 0.5), ..Xf::ID };
                let mut leaf = json!({"mesh": m});
                let quant = if save.compact || save.pack { Quant::of(&mesh) } else { None };
                place(&mut leaf, quant.map_or(home, |q| q.xf()));
                nodes.push(leaf);
                node["children"] = json!([nodes.len() - 1]);
                if let Some(n) = st.notes.get(id) {
                    node["extras"]["livwerk"] = n.clone();
                }
                nodes.push(node);
                obj_node.entry(id.clone()).or_insert(nodes.len() - 1);
                roots.push(nodes.len() - 1);
                continue;
        }
        let mark = shape.filter(|key| repeated.contains(key));
        let twin = mark.as_ref().map(|_| {
            let (lo, hi) = mesh.bounds();
            engine_core_mesh::v::mul(engine_core_mesh::v::add(lo, hi), 0.5)
        });
        if let Some(c) = twin {
            mesh.transform(Xf::translate(engine_core_mesh::v::mul(c, -1.0)));
        }
        let mut mat_id = |name: &str| -> usize {
            if let Some(i) = mat_ids.get(name) {
                return *i;
            }
            materials.push(crate::glb_mat_ext::material(st, name, &mut tex_names, &mut used));
            mat_ids.insert(name.to_string(), materials.len() - 1);
            materials.len() - 1
        };
        let quant = if save.compact || save.pack { Quant::of(&mesh) } else { None };
        let ps = if still && !save.still && reuse::eligible(&mesh) && let Some(k) = store.get_or_insert_with(crate::keep::shared).as_ref() {
            reuse::append(k, &mut o, &mesh, quant, save.pack, &mut mat_id)
        } else {
            prims(&mut o, &mesh, ob.lod.as_deref(), quant, save.pack, &mut mat_id)
        };
        let inner = quant.map_or(Xf::ID, |q| q.xf());
        let inner = twin.map_or(inner, |c| Xf::translate(c).mul(inner));
        if quant.is_some() && !ps.is_empty() {
            used.insert("KHR_mesh_quantization");
        }
        if at.len() > 1 && !ps.is_empty() {
            crate::glb_inst::attach(&mut o, &mut node, &at, inner);
            used.insert("EXT_mesh_gpu_instancing");
        }
        if !ps.is_empty() {
            let mut mj = json!({"name": id, "primitives": ps});
            crate::glb_chan::write_mesh_extras(&mesh, &mut mj);
            meshes.push(mj);
            if let Some(k) = mark {
                same.insert(k, meshes.len() - 1);
            }
            if (quant.is_some() || twin.is_some()) && at.len() == 1 {
                let mut leaf = json!({"mesh": meshes.len() - 1});
                place(&mut leaf, inner);
                nodes.push(leaf);
                node["children"] = json!([nodes.len() - 1]);
            } else {
                node["mesh"] = json!(meshes.len() - 1);
            }
        }
        if let Some(n) = st.notes.get(id) {
            node["extras"]["livwerk"] = n.clone();
        }
        nodes.push(node);
        obj_node.entry(id.clone()).or_insert(nodes.len() - 1);
        match parent {
            Some(p) => {
                let n = nodes.len() - 1;
                match nodes[p]["children"].as_array_mut() {
                    Some(c) => c.push(json!(n)),
                    None => nodes[p]["children"] = json!([n]),
                }
            }
            None => roots.push(nodes.len() - 1),
        }
        }
    }
    for (name, clip) in st.clips.iter().filter(|(n, c)| !n.starts_with('~') && (rig_base.contains_key(c.rig.as_str()) || c.morph.iter().any(|t| obj_node.contains_key(&t.obj)))) {
        let (mut samplers, mut channels) = (Vec::new(), Vec::new());
        crate::glb_chan::write_weight_channels(&mut o, st, clip, &obj_node, &mut samplers, &mut channels);
        let Some(&base) = rig_base.get(clip.rig.as_str()) else {
            if !channels.is_empty() {
                anims.push(json!({"name": name, "samplers": samplers, "channels": channels}));
            }
            continue;
        };
        let rig = st.rig(&clip.rig)?;
        for tr in &clip.tracks {
            let Some(b) = rig.find(&tr.bone) else { continue };
            let (path, w) = match tr.chan {
                Chan::T => ("translation", 3),
                Chan::R => ("rotation", 4),
                Chan::S => ("scale", 3),
            };
            let mut vals = tr.vals.clone();
            for v in vals.chunks_exact_mut(w) {
                match tr.chan {
                    Chan::T => v[0] = -v[0],
                    Chan::R => (v[1], v[2]) = (-v[1], -v[2]),
                    Chan::S => {}
                }
            }
            let (input, output) = (o.floats(&tr.times, "SCALAR", 1, true, None), o.floats(&vals, if w == 4 { "VEC4" } else { "VEC3" }, w, false, None));
            samplers.push(json!({"input": input, "output": output, "interpolation": if tr.step { "STEP" } else { "LINEAR" }}));
            channels.push(json!({"sampler": samplers.len() - 1, "target": {"node": base + b, "path": path}}));
        }
        if !channels.is_empty() {
            anims.push(json!({"name": name, "samplers": samplers, "channels": channels}));
        }
    }
    let mut more = crate::glb_scene::Doc { nodes: &mut nodes, roots: &mut roots, meshes: &mut meshes, of: &obj_node, used: &mut used, top: json!({}) };
    if !save.still {
        more.bodies(st, warn);
        crate::glb_gear::gears(&mut more, &mut o, st, warn);
    }
    more.clouds(&mut o, st.clouds.iter(), save.pack);
    more.lamps(&[save.lamps.as_slice(), &crate::glb_act::lamps(st)].concat(), save.sun);
    anims.splice(0..0, if save.still { None } else { crate::glb_act::write(st, &mut more, &mut o, &mut crate::glb_act::Rigged { base: &rig_base, mats: &mat_ids, materials: &mut materials, first: save.lamps.len() + save.sun.is_some() as usize }, ids)? });
    let mut top = more.top;
    let interact = top.as_object_mut().and_then(|t| t.remove("interact"));
    let spare = if save.pack { crate::glb_pack::pack(&mut o.views, &o.accs, &mut o.bin) } else { None };
    let crate::glb_pic::Pictures { textures, images, end, data } = crate::glb_pic::write(st, &mut o, &tex_names, save, &mut used)?;
    let mut buffers = vec![json!({"byteLength": end})];
    if let Some(n) = spare {
        buffers.push(crate::glb_pack::fallback(n));
        used.insert("EXT_meshopt_compression");
    }
    let mut doc = json!({"asset": {"version": "2.0", "generator": "Livwerk"}, "scene": 0, "scenes": [{"nodes": roots}], "nodes": nodes, "buffers": buffers});
    if let Some(i) = interact {
        doc["scenes"][0]["extras"]["livwerk"]["interact"] = i;
    }
    if top.as_object().is_some_and(|t| !t.is_empty()) {
        doc["extensions"] = top;
    }
    let mut put = |key: &str, v: Vec<Value>| {
        if !v.is_empty() {
            doc[key] = Value::Array(v);
        }
    };
    put("meshes", meshes);
    put("materials", materials);
    if !textures.is_empty() {
        put("samplers", vec![json!({"magFilter": 9729, "minFilter": 9987, "wrapS": 10497, "wrapT": 10497})]);
    }
    put("textures", textures);
    put("images", images);
    put("skins", skins);
    put("animations", anims);
    put("accessors", core::mem::take(&mut o.accs));
    put("bufferViews", core::mem::take(&mut o.views));
    if !used.is_empty() {
        put("extensionsUsed", used.iter().map(|k| json!(k)).collect());
    }
    let must: Vec<Value> = ["EXT_mesh_gpu_instancing", "EXT_meshopt_compression", "KHR_mesh_quantization", "KHR_texture_basisu"].iter().filter(|k| used.contains(*k)).map(|k| json!(k)).collect();
    put("extensionsRequired", must);
    Ok(reuse::finish(doc, o.bin, data, end))
}
