use crate::glb::Glb;
use crate::model::*;
use glam::{Mat4, Quat, Vec3};
use serde_json::Value;

fn idx(v: &Value) -> Option<usize> {
    v.as_u64().map(|x| x as usize)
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

fn name_of(v: &Value, fallback: String) -> String {
    v["name"].as_str().map(str::to_string).unwrap_or(fallback)
}

fn flip_mat(m: &[f32]) -> Mat4 {
    let mut a = [0f32; 16];
    a.copy_from_slice(&m[..16]);
    for c in 0..4 {
        for r in 0..4 {
            if (c == 0) != (r == 0) {
                a[c * 4 + r] = -a[c * 4 + r];
            }
        }
    }
    Mat4::from_cols_array(&a)
}

fn nodes(g: &Glb) -> Result<(Vec<Node>, Vec<usize>), String> {
    let src = g.arr("nodes");
    let mut out: Vec<Node> = src
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let (mut t, mut r, mut s) = (f32s(&n["translation"], [0.0; 3]), f32s(&n["rotation"], [0.0, 0.0, 0.0, 1.0]), f32s(&n["scale"], [1.0; 3]));
            if n["matrix"].is_array() {
                let (ms, mr, mt) = Mat4::from_cols_array(&f32s(&n["matrix"], [0.0; 16])).to_scale_rotation_translation();
                (t, r, s) = (mt.to_array(), mr.to_array(), ms.to_array());
            }
            Node { name: name_of(n, format!("node{i}")), parent: -1, t: Vec3::new(-t[0], t[1], t[2]), r: Quat::from_xyzw(r[0], -r[1], -r[2], r[3]), s: Vec3::from(s) }
        })
        .collect();
    for (i, n) in src.iter().enumerate() {
        for c in n["children"].as_array().map(|v| v.as_slice()).unwrap_or(&[]) {
            let c = idx(c).filter(|c| *c < out.len()).ok_or("Node children out of range")?;
            out[c].parent = i as i32;
        }
    }
    let order = crate::model::node_order(&out.iter().map(|n| n.parent).collect::<Vec<_>>());
    Ok((out, order))
}

fn part(g: &Glb, mesh: &Value, prim: &Value, node: usize, skin: i32, name: String) -> Result<(MeshPart, Vec<[f32; 2]>, Vec<u16>), String> {
    if prim["mode"].as_u64().unwrap_or(4) != 4 {
        return Err(format!("Mesh {name}: only triangle lists are supported"));
    }
    let at = &prim["attributes"];
    let (_, pos) = g.floats(idx(&at["POSITION"]).ok_or_else(|| format!("Mesh {name} has no POSITION"))?)?;
    let n = pos.len() / 3;
    let v3 = |d: &[f32]| -> Vec<[f32; 3]> { d.chunks_exact(3).map(|c| [-c[0], c[1], c[2]]).collect() };
    let positions = v3(&pos);
    let mut indices: Vec<u32> = match idx(&prim["indices"]) {
        Some(i) => g.uints(i)?.1,
        None => (0..n as u32).collect(),
    };
    for t in indices.chunks_exact_mut(3) {
        t.swap(1, 2);
    }
    if indices.iter().any(|i| *i as usize >= n) {
        return Err(format!("Mesh {name}: index out of range"));
    }
    let normals = match idx(&at["NORMAL"]) {
        Some(i) => mend(v3(&g.floats(i)?.1), &positions, &indices),
        None => face_normals(&positions, &indices),
    };
    let uvs: Vec<[f32; 2]> = match idx(&at["TEXCOORD_0"]) {
        Some(i) => g.floats(i)?.1.chunks_exact(2).map(|c| [c[0], c[1]]).collect(),
        None => vec![[0.0; 2]; n],
    };
    let uv1: Vec<[f32; 2]> = match idx(&at["TEXCOORD_1"]) {
        Some(i) => g.floats(i)?.1.chunks_exact(2).map(|c| [c[0], c[1]]).collect(),
        None => Vec::new(),
    };
    if !uv1.is_empty() && uv1.len() != n {
        return Err(format!("Mesh {name}: TEXCOORD_1 and the vertices differ in number"));
    }
    let (mut joints, mut weights) = (vec![[0u16; 4]; n], vec![[1.0, 0.0, 0.0, 0.0]; n]);
    if let (Some(j), Some(w)) = (idx(&at["JOINTS_0"]), idx(&at["WEIGHTS_0"])) {
        joints = g.uints(j)?.1.chunks_exact(4).map(|c| [c[0] as u16, c[1] as u16, c[2] as u16, c[3] as u16]).collect();
        weights = g.floats(w)?.1.chunks_exact(4).map(|c| {
            let s = c[0] + c[1] + c[2] + c[3];
            if s > 1e-8 { [c[0] / s, c[1] / s, c[2] / s, c[3] / s] } else { [1.0, 0.0, 0.0, 0.0] }
        }).collect();
    }
    if normals.len() != n || uvs.len() != n || joints.len() != n || weights.len() != n {
        return Err(format!("Mesh {name}: vertex attributes differ in number"));
    }
    let names = mesh["extras"]["targetNames"].as_array();
    let mut morphs = Vec::new();
    for (k, t) in prim["targets"].as_array().map(|v| v.as_slice()).unwrap_or(&[]).iter().enumerate() {
        let mut m = MorphTarget { name: names.and_then(|a| a.get(k)).and_then(|v| v.as_str()).map(str::to_string).unwrap_or_else(|| format!("target{k}")), indices: Vec::new(), deltas: Vec::new(), normals: Vec::new() };
        let read3 = |key: &str| -> Result<Option<Vec<f32>>, String> {
            let Some(i) = idx(&t[key]) else { return Ok(None) };
            let (_, d) = g.floats(i)?;
            if d.len() != n * 3 {
                return Err(format!("Mesh {name}: shape key {} has the wrong number of vertices in {key}", m.name));
            }
            Ok(Some(d))
        };
        let dp = read3("POSITION")?;
        let dn = read3("NORMAL")?;
        let at = |d: &Option<Vec<f32>>, vi: usize| d.as_ref().map_or([0.0; 3], |d| [-d[vi * 3], d[vi * 3 + 1], d[vi * 3 + 2]]);
        for vi in 0..n {
            let (p, q) = (at(&dp, vi), at(&dn, vi));
            if p.iter().chain(&q).any(|x| *x != 0.0) {
                m.indices.push(vi as u32);
                m.deltas.push(p);
                if dn.is_some() {
                    m.normals.push(q);
                }
            }
        }
        morphs.push(m);
    }
    let dirs: Vec<[f32; 3]> = match idx(&at["_DIR"]) {
        Some(i) => {
            let d = g.floats(i)?;
            if d.0 >= 3 && d.1.len() == n * d.0 {
                d.1.chunks_exact(d.0).map(|c| { let v = [-c[0], c[1], c[2]]; let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt(); if l > 1e-12 { [v[0] / l, v[1] / l, v[2] / l] } else { [0.0; 3] } }).collect()
            } else {
                Vec::new()
            }
        }
        None => Vec::new(),
    };
    let colors: Vec<[u8; 4]> = match idx(&at["COLOR_0"]) {
        Some(i) => {
            let (k, d) = g.floats(i)?;
            let enc = engine_core_base::srgb::to_byte;
            if (k == 3 || k == 4) && d.len() == n * k { d.chunks_exact(k).map(|c| [enc(c[0]), enc(c[1]), enc(c[2]), if k == 4 { (c[3].clamp(0.0, 1.0) * 255.0 + 0.5) as u8 } else { 255 }]).collect() } else { Vec::new() }
        }
        None => Vec::new(),
    };
    let bend: Vec<u16> = match idx(&at["_SWAY"]) {
        Some(i) => {
            let (k, d) = g.floats(i)?;
            if k != 3 || d.len() != n * 3 || d.iter().any(|x| !x.is_finite()) {
                return Err(format!("Mesh {name}: _SWAY needs three finite numbers per vertex (branch, leaf, phase)"));
            }
            d.chunks_exact(3).map(|c| crate::scenery_sway::bits(c[0], c[1], c[2])).collect()
        }
        None => Vec::new(),
    };
    let mut morph_default = vec![0f32; morphs.len()];
    for (i, w) in mesh["weights"].as_array().map(|v| v.as_slice()).unwrap_or(&[]).iter().take(morphs.len()).enumerate() {
        morph_default[i] = w.as_f64().unwrap_or(0.0) as f32;
    }
    Ok((MeshPart { name, node, material: idx(&prim["material"]).map(|m| m as i32).unwrap_or(-1), skin, positions, normals, uvs, joints, weights, indices, morphs, morph_default, dirs, colors }, uv1, bend))
}

fn mend(mut normals: Vec<[f32; 3]>, pos: &[[f32; 3]], indices: &[u32]) -> Vec<[f32; 3]> {
    let blank = |n: &[f32; 3]| n.iter().map(|x| x.abs()).sum::<f32>() < 1e-6;
    if normals.len() == pos.len() && normals.iter().any(blank) {
        let faces = face_normals(pos, indices);
        normals.iter_mut().zip(faces).filter(|(n, _)| blank(n)).for_each(|(n, f)| *n = f);
    }
    normals
}

fn face_normals(pos: &[[f32; 3]], indices: &[u32]) -> Vec<[f32; 3]> {
    let mut acc = vec![Vec3::ZERO; pos.len()];
    for t in indices.chunks_exact(3) {
        let (a, b, c) = (Vec3::from(pos[t[0] as usize]), Vec3::from(pos[t[1] as usize]), Vec3::from(pos[t[2] as usize]));
        let n = (b - a).cross(c - a);
        for i in t {
            acc[*i as usize] += n;
        }
    }
    acc.iter().map(|n| n.normalize_or(Vec3::Y).to_array()).collect()
}

const CROWD: usize = 64 << 20;

fn crowd<T: Send>(bytes: usize, n: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    if bytes < CROWD { (0..n).map(f).collect() } else { crate::crew::ordered(n, f) }
}

pub fn load_glb(bytes: &[u8]) -> Result<Model, String> {
    let g = Glb::parse(bytes)?;
    let (mut nodes, _) = nodes(&g)?;
    let mut skins = Vec::new();
    for s in g.arr("skins") {
        let joints: Vec<usize> = s["joints"].as_array().map(|v| v.iter().filter_map(idx).collect()).unwrap_or_default();
        if joints.iter().any(|j| *j >= nodes.len()) {
            return Err("Skin joints out of range".into());
        }
        let inverse_bind = match idx(&s["inverseBindMatrices"]) {
            Some(i) => g.floats(i)?.1.chunks_exact(16).map(flip_mat).collect(),
            None => vec![Mat4::IDENTITY; joints.len()],
        };
        if inverse_bind.len() != joints.len() {
            return Err("The skin has a different number of inverse bind matrices than joints".into());
        }
        skins.push(Skin { joints, inverse_bind });
    }
    let meshes = g.arr("meshes");
    let (mut parts, mut uv1, mut lods, mut inst, mut bends) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut images, mut notes) = (Vec::new(), Vec::new());
    let mut extras = crate::extras::Extras { lights: crate::extras::lights(&g), physics: crate::gltf_phys::read(&g, &mut notes).map(std::sync::Arc::new), ..Default::default() };
    let mut clouds = Vec::new();
    for (ni, n) in g.arr("nodes").iter().enumerate() {
        for prim in n["mesh"].as_u64().and_then(|m| meshes.get(m as usize)).and_then(|m| m["primitives"].as_array()).into_iter().flatten().filter(|p| crate::gltf_splat::is_splat(p)) {
            clouds.push((ni, crate::gltf_splat::read(&g, prim)?));
        }
    }
    if !clouds.is_empty() {
        let (hosts, head) = crate::gltf_splat::build(&clouds, &mut nodes);
        head.check()?;
        (uv1, lods, inst) = (vec![Vec::new(); hosts.len()], vec![Vec::new(); hosts.len()], vec![Vec::new(); hosts.len()]);
        bends = vec![Vec::new(); hosts.len()];
        (parts, extras.splat) = (hosts, Some(std::sync::Arc::new(head)));
    }
    drop(clouds);
    let order = crate::model::node_order(&nodes.iter().map(|n| n.parent).collect::<Vec<_>>());
    let mut jobs = Vec::new();
    for (ni, n) in g.arr("nodes").iter().enumerate() {
        let Some(mi) = idx(&n["mesh"]) else { continue };
        let mesh = meshes.get(mi).ok_or("Node mesh out of range")?;
        let skin = idx(&n["skin"]).filter(|s| *s < skins.len()).map(|s| s as i32).unwrap_or(-1);
        let prims = mesh["primitives"].as_array().map(|v| v.as_slice()).unwrap_or(&[]);
        let copies = if skin < 0 { crate::inst::read(&g, n)? } else { Vec::new() };
        for (pi, prim) in prims.iter().enumerate().filter(|(_, p)| !crate::gltf_splat::is_splat(p)) {
            let base = name_of(mesh, nodes[ni].name.clone());
            jobs.push((ni, mesh, prim, skin, if prims.len() > 1 { format!("{base}#{pi}") } else { base }, copies.clone()));
        }
    }
    let made = crowd(g.bin.len(), jobs.len(), |k| -> Result<_, String> {
        let (ni, mesh, prim, skin, name, _) = &jobs[k];
        let (p, u1, bend) = part(&g, mesh, prim, *ni, *skin, name.clone())?;
        if *skin >= 0 && p.joints.iter().flatten().any(|j| *j as usize >= skins[*skin as usize].joints.len()) {
            return Err(format!("Mesh {}: bone index out of range", p.name));
        }
        let levels = part_lods(&g, prim, p.positions.len())?;
        Ok((p, u1, levels, bend))
    });
    for (got, job) in made.into_iter().zip(jobs) {
        let (p, u1, levels, bend) = got?;
        lods.push(levels);
        bends.push(bend);
        parts.push(p);
        uv1.push(u1);
        inst.push(job.5);
    }
    let pictures = g.arr("images");
    let read = crowd(g.bin.len(), pictures.len(), |i| -> Result<(Image, Option<String>), String> {
        let im = &pictures[i];
        let bytes = match (idx(&im["bufferView"]), im["uri"].as_str()) {
            (Some(bv), _) => crate::shared::intern(g.view(bv)?.0.to_vec()),
            (None, Some(uri)) => crate::shared::get(uri).ok_or_else(|| format!("Image {uri} is not in the GLB and was not provided with scenery.share"))?,
            _ => return Err("Images must be embedded in the GLB (bufferView), or have a uri provided with scenery.share first".into()),
        };
        let (name, mut mime) = (name_of(im, format!("image{i}")), im["mimeType"].as_str().unwrap_or("").to_string());
        let mut note = None;
        if crate::ktx2::is_ktx2(&bytes) {
            mime = "image/ktx2".into();
            note = crate::ktx2::check(&bytes).err().map(|e| format!("Cannot read image {name} (KTX2): {e}"));
        }
        Ok((Image { name, mime, bytes }, note))
    });
    for got in read {
        let (image, note) = got?;
        images.push(image);
        notes.extend(note);
    }
    let mut mats = crate::load_mat::convert(&g, &mut images, &mut parts, &uv1);
    notes.append(&mut mats.notes);
    mats.notes = notes;
    let clips = crate::load_anim::clips(&g, g.arr("nodes").len())?;
    (extras.inst, extras.bend) = (inst, bends);
    Ok(Model { faces: Vec::new(), marks: Vec::new(), nodes, order, parts, skins, materials: mats.materials, images, maps: mats.maps, mat_params: mats.params, notes: mats.notes, clips, scenery: None, scenery_maps: Vec::new(), lods, uv2: mats.others, sway: None, rig: None, extras, bounds: Default::default(), digest: Default::default() })
}

fn part_lods(g: &Glb, prim: &Value, n: usize) -> Result<Vec<(Vec<u32>, f32)>, String> {
    let mut out = Vec::new();
    for l in prim["extras"]["lods"].as_array().map(|v| v.as_slice()).unwrap_or(&[]) {
        let Some(i) = idx(&l["indices"]) else { continue };
        let mut ix = g.uints(i)?.1;
        if ix.len() % 3 != 0 || ix.iter().any(|x| *x as usize >= n) {
            return Err("extras.lods of a primitive has a level with indices out of range".into());
        }
        for t in ix.chunks_exact_mut(3) {
            t.swap(1, 2);
        }
        out.push((ix, l["error"].as_f64().unwrap_or(0.0) as f32));
    }
    Ok(out)
}
