use crate::clip::{Chan, Clip, Track};
use crate::q;
use crate::glb_rig::read_rig;
use crate::rig::Rig;
use crate::stage::{Alpha, Mat, Obj, Tex};
use engine_api::{ApiError, Value};
use engine_assets::glb::Glb;
use engine_core_mesh::v::*;
use engine_core_mesh::Mesh;

pub struct Loaded {
    pub objs: Vec<(String, Obj)>,
    pub mats: Vec<(String, Mat)>,
    pub texs: Vec<(String, Tex)>,
    pub rigs: Vec<(String, Rig)>,
    pub clips: Vec<(String, Clip)>,
    pub notes: Vec<String>,
    pub extra: crate::glb_scene::Extra,
}

pub(crate) fn bad(e: impl Into<String>) -> ApiError {
    ApiError::new("bad_file", e)
}

fn f32s<const N: usize>(v: &Value, default: [f32; N]) -> [f32; N] {
    let mut out = default;
    if let Some(a) = v.as_array() {
        for (i, x) in a.iter().take(N).enumerate() {
            out[i] = x.as_f64().unwrap_or(default[i] as f64) as f32;
        }
    }
    out
}

pub(crate) fn local(n: &Value) -> Xf {
    if n["matrix"].is_array() {
        let m = f32s(&n["matrix"], [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]);
        return Xf { x: [m[0], m[1], m[2]], y: [m[4], m[5], m[6]], z: [m[8], m[9], m[10]], t: [m[12], m[13], m[14]] };
    }
    q::compose(f32s(&n["translation"], [0.0; 3]), f32s(&n["rotation"], [0.0, 0.0, 0.0, 1.0]), f32s(&n["scale"], [1.0; 3]))
}

pub(crate) fn flip(m: Xf) -> Xf {
    Xf { x: [m.x[0], -m.x[1], -m.x[2]], y: [-m.y[0], m.y[1], m.y[2]], z: [-m.z[0], m.z[1], m.z[2]], t: [-m.t[0], m.t[1], m.t[2]] }
}


pub fn read(bytes: &[u8], name: &str, split: bool) -> Result<Loaded, ApiError> {
    let g = Glb::parse(bytes).map_err(bad)?;
    let mut out = Loaded { objs: Vec::new(), mats: Vec::new(), texs: Vec::new(), rigs: Vec::new(), clips: Vec::new(), notes: Vec::new(), extra: Default::default() };
    let ntex = g.arr("textures").len();
    let mut srgb = vec![false; ntex];
    let tex_of = |info: &Value| -> Option<usize> { info["index"].as_u64().map(|i| i as usize).filter(|i| *i < ntex) };
    let mut spaces = Vec::new();
    for m in g.arr("materials") {
        for t in [&m["pbrMetallicRoughness"]["baseColorTexture"], &m["emissiveTexture"]] {
            if let Some(i) = tex_of(t) {
                srgb[i] = true;
            }
        }
    }
    let tex_name = |i: usize| format!("{name}.tex{i}");
    for (i, t) in g.arr("textures").iter().enumerate() {
        let src = t["source"].as_u64().or_else(|| t["extensions"]["KHR_texture_basisu"]["source"].as_u64());
        let img = src.and_then(|s| g.arr("images").get(s as usize)).ok_or_else(|| bad(format!("Texture {i} has no image")))?;
        let view = img["bufferView"].as_u64().ok_or_else(|| bad(format!("The image of texture {i} is not in the file (only embedded images are supported)")))?;
        let (data, _) = g.view(view as usize).map_err(bad)?;
        let im = engine_assets::img::decode(data).map_err(|e| bad(format!("Texture {i}: {e}")))?;
        out.texs.push((tex_name(i), Tex { w: im.width, h: im.height, px: im.data, srgb: srgb[i] }));
    }
    let mat_name = |i: usize| -> String {
        let m = &g.arr("materials")[i];
        format!("{name}.{}", m["name"].as_str().map(str::to_string).unwrap_or_else(|| format!("mat{i}")))
    };
    for (i, m) in g.arr("materials").iter().enumerate() {
        let pbr = &m["pbrMetallicRoughness"];
        let strength = m["extensions"]["KHR_materials_emissive_strength"]["emissiveStrength"].as_f64().unwrap_or(1.0) as f32;
        let crate::glb_uv::Used { space, names: [base_tex, normal_tex, mr_tex, emit_tex, ao_tex], ao_uv2 } = crate::glb_uv::material(&g, i, m, name, &mut out.texs, &mut out.notes);
        spaces.push(space);
        let (rough, metal) = (pbr["roughnessFactor"].as_f64().unwrap_or(1.0) as f32, pbr["metallicFactor"].as_f64().unwrap_or(1.0) as f32);
        let mut mat = Mat {
            base: f32s(&pbr["baseColorFactor"], [1.0; 4]),
            base_tex,
            normal_tex,
            emit_tex,
            alpha: match m["alphaMode"].as_str() {
                Some("MASK") => Alpha::Mask(m["alphaCutoff"].as_f64().unwrap_or(0.5) as f32),
                Some("BLEND") => Alpha::Blend,
                _ => Alpha::Opaque,
            },
            two_sided: m["doubleSided"].as_bool().unwrap_or(false),
            ao_tex,
            ao_uv2,
            ..Mat::default()
        };
        let mr = mr_tex.and_then(|t| out.texs.iter().find(|x| x.0 == t).map(|x| x.1.clone()));
        let way = tex_of(&m["extensions"]["KHR_materials_anisotropy"]["anisotropyTexture"]).and_then(|i| out.texs.iter().find(|x| x.0 == tex_name(i)).map(|x| x.1.clone()));
        match mr {
            Some(mt) => {
                let ao = mat.ao_tex.as_ref().filter(|_| !mat.ao_uv2).and_then(|n| out.texs.iter().find(|x| &x.0 == n)).map(|x| x.1.clone());
                let pack = engine_assets::datamap::DataPacker::new(rough, metal, if ao.is_some() { m["occlusionTexture"]["strength"].as_f64().unwrap_or(1.0) as f32 } else { 0.0 });
                let mut d = Tex::new(mt.w, mt.h, false);
                for y in 0..mt.h {
                    for x in 0..mt.w {
                        let o = ao.as_ref().map(|a| a.at(x * a.w / mt.w.max(1), y * a.h / mt.h.max(1))[0]);
                        let w = way.as_ref().map(|t| { let p = t.at(x * t.w / mt.w.max(1), y * t.h / mt.h.max(1)); if p[1] <= 128 { p[0] } else { 255 - p[0] } });
                        d.put(x, y, pack.texel(Some(mt.at(x, y)), o, w));
                    }
                }
                if ao.is_some() {
                    mat.ao_tex = None;
                }
                let dn = format!("{name}.data{i}");
                out.texs.push((dn.clone(), d));
                mat.data_tex = Some(dn);
                mat.put("surf.rough_map", 1.0);
                mat.put("surf.metal", 1.0);
                if way.is_some() {
                    mat.put("surf.aniso_map", 1.0);
                }
            }
            None => {
                mat.put("surf.rough", rough);
                mat.put("surf.metal", metal);
            }
        }
        if mat.normal_tex.is_some() {
            mat.put("surf.normal", m["normalTexture"]["scale"].as_f64().unwrap_or(1.0) as f32);
        }
        let e = mul(f32s(&m["emissiveFactor"], [0.0; 3]), strength);
        if e.iter().any(|x| *x > 0.0) {
            let _ = mat.set("surf.emit_rgb", &e);
        }
        crate::glb_mat_ext::read(m, &mut mat);
        out.mats.push((mat_name(i), mat));
    }
    let nodes = g.arr("nodes");
    let mut parent = vec![usize::MAX; nodes.len()];
    for (i, n) in nodes.iter().enumerate() {
        for c in n["children"].as_array().into_iter().flatten() {
            if let Some(c) = c.as_u64().map(|c| c as usize).filter(|c| *c < nodes.len()) {
                parent[c] = i;
            }
        }
    }
    let world = |mut i: usize| -> Xf {
        let mut m = local(&nodes[i]);
        let mut guard = 0;
        while parent[i] != usize::MAX && guard < 1000 {
            i = parent[i];
            m = local(&nodes[i]).mul(m);
            guard += 1;
        }
        m
    };
    let mut rig_data: Vec<(String, Vec<u16>, Vec<Xf>, Vec<usize>)> = Vec::new();
    for (si, skin) in g.arr("skins").iter().enumerate() {
        let (rig, map, fix, nodes_of) = read_rig(&g, skin, &world, &parent, &mut out.notes)?;
        let rn = format!("{name}.rig{si}");
        out.rigs.push((rn.clone(), rig));
        rig_data.push((rn, map, fix, nodes_of));
    }
    let used: std::collections::BTreeSet<usize> = nodes.iter().filter(|n| n["mesh"].is_u64()).filter_map(|n| n["skin"].as_u64().map(|s| s as usize)).filter(|s| *s < rig_data.len()).collect();
    if !split && used.len() > 1 {
        let mut union: Vec<usize> = Vec::new();
        for s in 0..rig_data.len() {
            for n in &rig_data[s].3 {
                if !union.contains(n) {
                    union.push(*n);
                }
            }
        }
        let (mrig, _, _, mnodes) = read_rig(&g, &serde_json::json!({"joints": union}), &world, &parent, &mut out.notes)?;
        for d in rig_data.iter_mut() {
            let remap: Vec<u16> = d.3.iter().map(|n| mnodes.iter().position(|m| m == n).unwrap_or(0) as u16).collect();
            d.1 = d.1.iter().map(|b| remap[*b as usize]).collect();
        }
        rig_data[0].3 = mnodes;
        out.rigs[0].1 = mrig;
        for d in rig_data.iter_mut().skip(1) {
            d.0 = format!("{name}.rig0");
        }
    }
    let mut merged = Mesh::new();
    let mut merged_rig: Option<String> = None;
    for (ni, n) in nodes.iter().enumerate() {
        let Some(mesh) = n["mesh"].as_u64().and_then(|m| g.arr("meshes").get(m as usize)) else { continue };
        let skin_of = n["skin"].as_u64().map(|s| s as usize).filter(|s| *s < rig_data.len());
        let inst = crate::glb_inst::read(&g, n).map_err(bad)?;
        let w = if skin_of.is_some() || !inst.is_empty() { Xf::ID } else { world(ni) };
        let spots: Vec<Xf> = inst.iter().map(|i| flip(world(ni).mul(*i))).collect();
        let mut part = Mesh::new();
        for (pi, prim) in mesh["primitives"].as_array().into_iter().flatten().enumerate() {
            if engine_assets::gltf_splat::is_splat(prim) {
                continue;
            }
            if prim["mode"].as_u64().unwrap_or(4) != 4 {
                return Err(bad(format!("Node {ni}: mesh part {} is not a triangle list", pi + 1)));
            }
            let at = &prim["attributes"];
            let acc = |key: &str| at[key].as_u64().map(|i| i as usize);
            let (_, pos) = g.floats(acc("POSITION").ok_or_else(|| bad("The mesh has no POSITION"))?).map_err(bad)?;
            let nv = pos.len() / 3;
            let nrm = match acc("NORMAL") {
                Some(i) => Some(g.floats(i).map_err(bad)?.1),
                None => None,
            };
            let space = prim["material"].as_u64().and_then(|m| spaces.get(m as usize)).copied().unwrap_or(crate::glb_uv::PLAIN);
            let uv = match acc(&format!("TEXCOORD_{}", space.set)).or_else(|| acc("TEXCOORD_0")) {
                Some(i) => Some(g.floats(i).map_err(bad)?.1),
                None => None,
            };
            let col = match acc("COLOR_0") {
                Some(i) => Some(g.floats(i).map_err(bad)?).filter(|c| c.0 >= 3 && c.1.len() == nv * c.0),
                None => None,
            };
            let skin = match (acc("JOINTS_0"), acc("WEIGHTS_0")) {
                (Some(j), Some(wt)) => Some((g.uints(j).map_err(bad)?.1, g.floats(wt).map_err(bad)?.1)),
                _ => None,
            };
            let idx: Vec<u32> = match prim["indices"].as_u64() {
                Some(i) => g.uints(i as usize).map_err(bad)?.1,
                None => (0..nv as u32).collect(),
            };
            if idx.iter().any(|i| *i as usize >= nv) {
                return Err(bad("Mesh index out of range"));
            }
            let mat = part.mat(&prim["material"].as_u64().map(|i| mat_name(i as usize)).unwrap_or_else(|| "default".into()));
            let base = part.nv() as u32;
            if skin.is_some() && !part.skinned() {
                part.joints = vec![[0; 4]; part.nv()];
                part.weights = vec![[1.0, 0.0, 0.0, 0.0]; part.nv()];
            }
            let need = prim["targets"].is_array() || at.as_object().is_some_and(|o| o.keys().any(|k| k.starts_with('_')));
            let mut lin: Vec<Xf> = Vec::with_capacity(if need { nv } else { 0 });
            for v in 0..nv {
                let (mut p, mut n0) = ([pos[v * 3], pos[v * 3 + 1], pos[v * 3 + 2]], nrm.as_ref().map(|n| [n[v * 3], n[v * 3 + 1], n[v * 3 + 2]]).unwrap_or(Y));
                let mut l = if skin.is_some() { Xf::ID } else { w };
                let mut bound: Option<([u16; 4], [f32; 4])> = None;
                if let Some((j, wt)) = &skin {
                    let s: f32 = (0..4).map(|k| wt[v * 4 + k]).sum();
                    let wn: [f32; 4] = if s > 1e-8 { core::array::from_fn(|k| wt[v * 4 + k] / s) } else { [1.0, 0.0, 0.0, 0.0] };
                    let mut jn: [u16; 4] = core::array::from_fn(|k| j[v * 4 + k] as u16);
                    if let Some((_, map, fix, _)) = skin_of.map(|s| &rig_data[s]) {
                        let (mut sp, mut sn) = ([0f32; 3], [0f32; 3]);
                        let mut la = Xf { x: [0.0; 3], y: [0.0; 3], z: [0.0; 3], t: [0.0; 3] };
                        for k in 0..4 {
                            if let Some(m) = fix.get(jn[k] as usize).filter(|_| wn[k] > 0.0) {
                                sp = madd(sp, m.point(p), wn[k]);
                                sn = madd(sn, m.normal(n0), wn[k]);
                                la = Xf { x: madd(la.x, m.x, wn[k]), y: madd(la.y, m.y, wn[k]), z: madd(la.z, m.z, wn[k]), t: [0.0; 3] };
                            }
                        }
                        (p, n0) = (sp, norm_or(sn, n0));
                        if la.det() != 0.0 {
                            l = la;
                        }
                        jn = jn.map(|x| map.get(x as usize).copied().unwrap_or(0));
                    }
                    bound = Some((jn, wn));
                } else {
                    (p, n0) = (w.point(p), w.normal(n0));
                }
                let t = uv.as_ref().map(|u| engine_assets::load_tex::apply(&space.xf, [u[v * 2], u[v * 2 + 1]])).unwrap_or([0.0; 2]);
                let c = col.as_ref().map_or([255; 4], |(k, c)| [0, 1, 2, 3].map(|i| if i < *k { (c[v * k + i].clamp(0.0, 1.0) * 255.0 + 0.5) as u8 } else { 255 }));
                let id = part.push([-p[0], p[1], p[2]], [-n0[0], n0[1], n0[2]], t, c) as usize;
                if let Some((jn, wn)) = bound {
                    part.joints.resize(id + 1, [0; 4]);
                    part.weights.resize(id + 1, [1.0, 0.0, 0.0, 0.0]);
                    part.joints[id] = jn;
                    part.weights[id] = wn;
                }
                if need {
                    lin.push(l);
                }
            }
            if !need {
                lin = vec![Xf::ID; nv];
            }
            crate::glb_chan::read_prim(&g, mesh, prim, &mut part, base as usize, &lin)?;
            let swap = w.det() >= 0.0;
            for t in idx.chunks_exact(3) {
                let (a, b, c) = (t[0] + base, t[1] + base, t[2] + base);
                if swap { part.push_tri(a, c, b, mat) } else { part.push_tri(a, b, c, mat) }
            }
            if nrm.is_none() {
                engine_core_mesh::normals::auto(&mut part, 40.0);
            }
        }
        let rig_name = skin_of.filter(|_| part.skinned()).map(|s| rig_data[s].0.clone());
        if split {
            let nn = n["name"].as_str().map(str::to_string).unwrap_or_else(|| format!("node{ni}"));
            let mut o = Obj::new(part);
            o.rig = rig_name;
            o.inst = spots;
            out.objs.push((format!("{name}.{nn}"), o));
        } else {
            if rig_name.is_some() && merged_rig.is_some() && merged_rig != rig_name {
                out.notes.push("The file has several skeletons. Merged into one object, only the first is used; split keeps them apart".into());
            }
            merged_rig = merged_rig.or(rig_name);
            if spots.is_empty() { merged.append(&part, Xf::ID) } else { spots.into_iter().for_each(|x| merged.append(&part, x)) }
        }
    }
    if !split {
        let mut o = Obj::new(merged);
        o.rig = merged_rig.filter(|_| o.mesh.skinned());
        out.objs.push((name.to_string(), o));
    }
    for (ai, anim) in g.arr("animations").iter().enumerate() {
        let an = anim["name"].as_str().map(str::to_string).unwrap_or_else(|| format!("clip{ai}"));
        for si in 0..g.arr("skins").len() {
            let rig = &out.rigs[si].1;
            let mut clip = Clip { rig: out.rigs[si].0.clone(), ..Clip::default() };
            for ch in anim["channels"].as_array().into_iter().flatten() {
                let Some(b) = ch["target"]["node"].as_u64().and_then(|n| rig_data[si].3.iter().position(|j| *j == n as usize)) else { continue };
                let chan = match ch["target"]["path"].as_str() {
                    Some("translation") => Chan::T,
                    Some("rotation") => Chan::R,
                    Some("scale") => Chan::S,
                    _ => continue,
                };
                let Some(sm) = ch["sampler"].as_u64().and_then(|s| anim["samplers"].as_array()?.get(s as usize)) else { continue };
                let (Some(i), Some(o)) = (sm["input"].as_u64(), sm["output"].as_u64()) else { continue };
                let (times, (nc, mut vals)) = (g.floats(i as usize).map_err(bad)?.1, g.floats(o as usize).map_err(bad)?);
                if sm["interpolation"].as_str() == Some("CUBICSPLINE") {
                    vals = vals.chunks_exact(nc * 3).flat_map(|c| c[nc..nc * 2].to_vec()).collect();
                }
                if times.is_empty() || vals.len() != times.len() * nc {
                    continue;
                }
                for v in vals.chunks_exact_mut(nc) {
                    match chan {
                        Chan::T => v[0] = -v[0],
                        Chan::R => (v[1], v[2]) = (-v[1], -v[2]),
                        Chan::S => {}
                    }
                }
                clip.duration = clip.duration.max(times[times.len() - 1]);
                let bone = rig.bones[b].name.clone();
                clip.tracks.push(Track { bone, chan, times, vals, step: sm["interpolation"].as_str() == Some("STEP") });
            }
            if !clip.tracks.is_empty() {
                out.clips.push((if g.arr("skins").len() > 1 { format!("{name}.{an}.{si}") } else { format!("{name}.{an}") }, clip));
            }
        }
        let node_obj = |n: usize| -> Option<(String, Vec<String>)> {
            let mesh = nodes.get(n)?["mesh"].as_u64().and_then(|m| g.arr("meshes").get(m as usize))?;
            let obj = if split { format!("{name}.{}", nodes[n]["name"].as_str().map(str::to_string).unwrap_or_else(|| format!("node{n}"))) } else { name.to_string() };
            let k = mesh["primitives"][0]["targets"].as_array()?.len();
            Some((obj, (0..k).map(|i| mesh["extras"]["targetNames"][i].as_str().map(str::to_string).unwrap_or_else(|| format!("target{i}"))).collect()))
        };
        let morph = crate::glb_chan::read_weight_tracks(&g, anim, &node_obj)?;
        if !morph.is_empty() {
            let dur = morph.iter().map(|t| *t.times.last().unwrap_or(&0.0)).fold(0f32, f32::max);
            let cn = format!("{name}.{an}");
            match out.clips.iter_mut().find(|c| c.0 == cn || c.0.starts_with(&format!("{cn}."))) {
                Some(c) => {
                    c.1.duration = c.1.duration.max(dur);
                    c.1.morph = morph;
                }
                None => out.clips.push((cn, Clip { duration: dur, morph, ..Clip::default() })),
            }
        }
    }
    out.objs.retain(|o| o.1.mesh.nt() > 0 || !o.1.mesh.pos.is_empty());
    out.extra = crate::glb_scene::read(&g, name, split, &world, &mut out.notes)?;
    if out.objs.iter().all(|o| o.1.mesh.nt() == 0) && out.extra.clouds.is_empty() {
        return Err(bad("The file has no mesh"));
    }
    Ok(out)
}
