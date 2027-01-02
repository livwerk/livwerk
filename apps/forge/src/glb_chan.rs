use crate::clip::{Clip, MTrack};
use crate::glb_out::Out;
use crate::stage::Stage;
use engine_api::{ApiError, Value, json};
use engine_assets::glb::Glb;
use engine_core_mesh::chan::{Attr, Morph};
use engine_core_mesh::v::*;
use engine_core_mesh::Mesh;
use std::collections::BTreeMap;

fn fx(v: V3) -> V3 {
    [-v[0], v[1], v[2]]
}

impl Out {
    fn vec3s(&mut self, data: &[V3], minmax: bool) -> usize {
        let nz: Vec<u32> = (0..data.len() as u32).filter(|i| data[*i as usize] != [0.0; 3]).collect();
        if nz.len() * 3 >= data.len() {
            let flat: Vec<f32> = data.iter().flatten().copied().collect();
            return self.floats(&flat, "VEC3", 3, minmax, Some(34962));
        }
        let nz = if nz.is_empty() { vec![0u32] } else { nz };
        let ib: Vec<u8> = nz.iter().flat_map(|i| i.to_le_bytes()).collect();
        let iv = self.view(&ib, None);
        let vb: Vec<u8> = nz.iter().flat_map(|i| data[*i as usize]).flat_map(|x| x.to_le_bytes()).collect();
        let vv = self.view(&vb, None);
        let mut a = json!({"componentType": 5126, "count": data.len(), "type": "VEC3", "sparse": {"count": nz.len(), "indices": {"bufferView": iv, "componentType": 5125}, "values": {"bufferView": vv}}});
        if minmax {
            let (mut lo, mut hi) = ([0f32; 3], [0f32; 3]);
            for d in data {
                lo = vmin(lo, *d);
                hi = vmax(hi, *d);
            }
            a["min"] = json!(lo);
            a["max"] = json!(hi);
        }
        self.accs.push(a);
        self.accs.len() - 1
    }
}

pub(crate) fn write_attrs(o: &mut Out, m: &Mesh, verts: &[usize], attrs: &mut Value) {
    if !m.uv2.is_empty() {
        let uv: Vec<f32> = verts.iter().flat_map(|v| m.uv2[*v]).collect();
        attrs["TEXCOORD_1"] = json!(o.floats(&uv, "VEC2", 2, false, Some(34962)));
    }
    for a in &m.attrs {
        let dim = a.dim.clamp(1, 4) as usize;
        let ty = ["SCALAR", "VEC2", "VEC3", "VEC4"][dim - 1];
        let d: Vec<f32> = verts.iter().flat_map(|v| {
            let x = a.vals[*v];
            let x = if a.dir { [-x[0], x[1], x[2], x[3]] } else { x };
            x.into_iter().take(dim)
        }).collect();
        let name = if a.name.starts_with('_') { a.name.clone() } else { format!("_{}", a.name) };
        attrs[name] = json!(o.floats(&d, ty, dim, false, Some(34962)));
    }
}

pub(crate) fn write_targets(o: &mut Out, m: &Mesh, verts: &[usize]) -> Option<Value> {
    if m.morphs.is_empty() {
        return None;
    }
    let mut out = Vec::new();
    for mo in &m.morphs {
        let d: Vec<V3> = verts.iter().map(|v| fx(mo.dpos[*v])).collect();
        let mut t = json!({"POSITION": o.vec3s(&d, true)});
        if !mo.dnrm.is_empty() {
            let n: Vec<V3> = verts.iter().map(|v| fx(mo.dnrm[*v])).collect();
            t["NORMAL"] = json!(o.vec3s(&n, false));
        }
        out.push(t);
    }
    Some(Value::Array(out))
}

pub(crate) fn write_mesh_extras(m: &Mesh, mesh: &mut Value) {
    if !m.morphs.is_empty() {
        mesh["weights"] = json!(m.morphs.iter().map(|x| x.weight).collect::<Vec<_>>());
        mesh["extras"] = json!({"targetNames": m.morphs.iter().map(|x| x.name.as_str()).collect::<Vec<_>>()});
    }
}

pub(crate) fn write_weight_channels(o: &mut Out, st: &Stage, clip: &Clip, obj_node: &BTreeMap<String, usize>, samplers: &mut Vec<Value>, channels: &mut Vec<Value>) {
    for tr in &clip.morph {
        let (Some(node), Some(ob)) = (obj_node.get(&tr.obj), st.objs.get(&tr.obj)) else { continue };
        let ms = &ob.mesh.morphs;
        if ms.is_empty() || tr.times.is_empty() {
            continue;
        }
        let col: Vec<Option<usize>> = ms.iter().map(|m| tr.names.iter().position(|n| *n == m.name)).collect();
        let w = tr.names.len();
        let mut vals = Vec::with_capacity(tr.times.len() * ms.len());
        for k in 0..tr.times.len() {
            for (mi, c) in col.iter().enumerate() {
                vals.push(c.map(|c| tr.vals[k * w + c]).unwrap_or(ms[mi].weight));
            }
        }
        let input = o.floats(&tr.times, "SCALAR", 1, true, None);
        let output = o.floats(&vals, "SCALAR", 1, false, None);
        samplers.push(json!({"input": input, "output": output, "interpolation": if tr.step { "STEP" } else { "LINEAR" }}));
        channels.push(json!({"sampler": samplers.len() - 1, "target": {"node": node, "path": "weights"}}));
    }
}

fn bad(e: impl Into<String>) -> ApiError {
    ApiError::new("bad_file", e)
}

pub(crate) fn read_prim(g: &Glb, mesh: &Value, prim: &Value, part: &mut Mesh, base: usize, lin: &[Xf]) -> Result<(), ApiError> {
    let nv = lin.len();
    let at = &prim["attributes"];
    let fl = |i: u64| g.floats(i as usize).map_err(bad);
    if let Some(i) = at["TEXCOORD_1"].as_u64() {
        let (_, u) = fl(i)?;
        if u.len() != nv * 2 {
            return Err(bad("TEXCOORD_1 and the vertices differ in number"));
        }
        part.uv2.resize(base, [0.0; 2]);
        part.uv2.extend(u.chunks_exact(2).map(|c| [c[0], c[1]]));
    } else if !part.uv2.is_empty() {
        part.uv2.resize(base + nv, [0.0; 2]);
    }
    for (key, acc) in at.as_object().into_iter().flatten().filter(|(k, _)| k.starts_with('_')) {
        let Some(i) = acc.as_u64() else { continue };
        let (nc, d) = fl(i)?;
        if nc == 0 || nc > 4 || d.len() != nv * nc {
            return Err(bad(format!("Attribute {key} and the vertices differ in number")));
        }
        let ai = match part.attr(key) {
            Some(ai) => ai,
            None => {
                part.attrs.push(Attr { name: key.clone(), dim: nc as u8, dir: key.ends_with("DIR") && nc >= 3, vals: vec![[0.0; 4]; part.nv()] });
                part.attrs.len() - 1
            }
        };
        let a = &mut part.attrs[ai];
        for v in 0..nv {
            let mut x = [0f32; 4];
            x[..nc].copy_from_slice(&d[v * nc..v * nc + nc]);
            if a.dir {
                let q = fx(norm_or(lin[v].dir([x[0], x[1], x[2]]), [0.0; 3]));
                x = [q[0], q[1], q[2], x[3]];
            }
            a.vals[base + v] = x;
        }
    }
    let names = mesh["extras"]["targetNames"].as_array();
    let defaults = mesh["weights"].as_array();
    for (k, t) in prim["targets"].as_array().into_iter().flatten().enumerate() {
        let name = names.and_then(|a| a.get(k)).and_then(|v| v.as_str()).map(str::to_string).unwrap_or_else(|| format!("target{k}"));
        let mi = match part.morph(&name) {
            Some(mi) => mi,
            None => {
                let weight = defaults.and_then(|a| a.get(k)).and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                part.morphs.push(Morph { weight, ..Morph::new(&name, part.nv()) });
                part.morphs.len() - 1
            }
        };
        if let Some(i) = t["POSITION"].as_u64() {
            let (_, d) = fl(i)?;
            if d.len() != nv * 3 {
                return Err(bad(format!("Shape key {name} has the wrong number of vertices")));
            }
            for v in 0..nv {
                part.morphs[mi].dpos[base + v] = fx(lin[v].dir([d[v * 3], d[v * 3 + 1], d[v * 3 + 2]]));
            }
        }
        if let Some(i) = t["NORMAL"].as_u64() {
            let (_, d) = fl(i)?;
            if d.len() != nv * 3 {
                return Err(bad(format!("Shape key {name} has the wrong number of normal offsets")));
            }
            let total = part.nv();
            let m = &mut part.morphs[mi];
            m.dnrm.resize(total, [0.0; 3]);
            for v in 0..nv {
                m.dnrm[base + v] = fx(lin[v].dir([d[v * 3], d[v * 3 + 1], d[v * 3 + 2]]));
            }
        }
    }
    Ok(())
}

pub(crate) fn read_weight_tracks(g: &Glb, anim: &Value, node_obj: &dyn Fn(usize) -> Option<(String, Vec<String>)>) -> Result<Vec<MTrack>, ApiError> {
    let mut out = Vec::new();
    for ch in anim["channels"].as_array().into_iter().flatten().filter(|c| c["target"]["path"].as_str() == Some("weights")) {
        let Some((obj, names)) = ch["target"]["node"].as_u64().and_then(|n| node_obj(n as usize)) else { continue };
        let Some(sm) = ch["sampler"].as_u64().and_then(|s| anim["samplers"].as_array()?.get(s as usize)) else { continue };
        let (Some(i), Some(o)) = (sm["input"].as_u64(), sm["output"].as_u64()) else { continue };
        let times = g.floats(i as usize).map_err(bad)?.1;
        let mut vals = g.floats(o as usize).map_err(bad)?.1;
        let w = names.len();
        if sm["interpolation"].as_str() == Some("CUBICSPLINE") {
            vals = vals.chunks_exact(w * 3).flat_map(|c| c[w..w * 2].to_vec()).collect();
        }
        if w == 0 || times.is_empty() || vals.len() != times.len() * w {
            continue;
        }
        out.push(MTrack { obj, names, times, vals, step: sm["interpolation"].as_str() == Some("STEP") });
    }
    Ok(out)
}
