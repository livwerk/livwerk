use crate::mmdzip::Zip;
use crate::model::{Image, Material, MeshPart, Model, MorphTarget, Node, Skin};
use crate::pmx_read::{Pmx, read};
use glam::{Mat4, Quat, Vec3};
use std::collections::HashMap;

pub const UNIT: f32 = 0.08;

pub fn is_mmd(bytes: &[u8]) -> bool {
    crate::pmx_read::is_pmx(bytes) || crate::mmdzip::is_zip(bytes)
}

fn pos(p: [f32; 3]) -> Vec3 {
    Vec3::new(-p[0] * UNIT, p[1] * UNIT, -p[2] * UNIT)
}

fn kind_of(name: &str) -> &'static str {
    let n = name.to_lowercase();
    let has = |keys: &[&str]| keys.iter().any(|k| n.contains(k));
    if has(&["目", "眼", "瞳", "眉", "睫", "齿", "歯", "牙", "舌", "口", "eye", "brow", "lash", "teeth", "tongue", "mouth", "二重", "照れ", "表情", "星"]) {
        "generic"
    } else if has(&["面", "脸", "臉", "顔", "颜", "face"]) {
        "face"
    } else if has(&["首", "肌", "皮肤", "皮膚", "体", "skin", "body", "手", "足", "腿", "脚"]) {
        "skin"
    } else if has(&["发", "髪", "髮", "hair"]) {
        "hair"
    } else {
        "cloth"
    }
}

fn sheer(im: &crate::img::Rgba, uvs: &[[f32; 2]], indices: &[u32]) -> bool {
    let alpha = |uv: [f32; 2]| {
        let f = |v: f32, n: u32| (((v - v.floor()) * n as f32) as u32).min(n - 1);
        im.data[((f(uv[1], im.height) * im.width + f(uv[0], im.width)) * 4 + 3) as usize]
    };
    let mid = |a: [f32; 2], b: [f32; 2]| [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
    let (mut low, mut all, mut sum) = (0usize, 0usize, 0usize);
    for t in indices.chunks_exact(3) {
        let (a, b, c) = (uvs[t[0] as usize], uvs[t[1] as usize], uvs[t[2] as usize]);
        for uv in [a, b, c, mid(a, b), mid(b, c), mid(c, a), [(a[0] + b[0] + c[0]) / 3.0, (a[1] + b[1] + c[1]) / 3.0]] {
            all += 1;
            let a = alpha(uv);
            low += (a < 204) as usize;
            sum += a as usize;
        }
    }
    low * 100 > all || (all > 0 && sum < all * 245)
}

pub const SKIN_SHARE: f32 = 0.5;

fn skin_share(im: &crate::img::Rgba, uvs: &[[f32; 2]], indices: &[u32]) -> Option<f32> {
    let px = |uv: [f32; 2]| {
        let f = |v: f32, n: u32| (((v - v.floor()) * n as f32) as u32).min(n - 1);
        let i = ((f(uv[1], im.height) * im.width + f(uv[0], im.width)) * 4) as usize;
        [im.data[i] as i32, im.data[i + 1] as i32, im.data[i + 2] as i32, im.data[i + 3] as i32]
    };
    let warm = |[r, g, b, _]: [i32; 4]| {
        let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
        hi >= 70 && hi == r && hi > lo && (hi - lo) * 1000 >= hi * 35 && (hi - lo) * 100 <= hi * 62 && (g - b) * 60 >= -10 * (hi - lo) && (g - b) * 60 <= 38 * (hi - lo)
    };
    let mid = |a: [f32; 2], b: [f32; 2]| [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
    let (mut hit, mut all) = (0usize, 0usize);
    for t in indices.chunks_exact(3) {
        let (a, b, c) = (uvs[t[0] as usize], uvs[t[1] as usize], uvs[t[2] as usize]);
        for uv in [a, b, c, mid(a, b), mid(b, c), mid(c, a), [(a[0] + b[0] + c[0]) / 3.0, (a[1] + b[1] + c[1]) / 3.0]] {
            let p = px(uv);
            if p[3] >= 128 {
                all += 1;
                hit += warm(p) as usize;
            }
        }
    }
    (all > 0).then(|| hit as f32 / all as f32)
}

pub fn load(bytes: &[u8]) -> Result<Model, String> {
    if !crate::mmdzip::is_zip(bytes) {
        return build(&read(bytes)?, None);
    }
    let zip = Zip::open(bytes)?;
    let pick = (0..zip.entries.len()).filter(|i| zip.entries[*i].name.to_lowercase().ends_with(".pmx")).max_by_key(|i| zip.read(*i).map_or(0, |b| b.len())).ok_or("The ZIP has no .pmx file")?;
    build(&read(&zip.read(pick)?)?, Some((&zip, pick)))
}

fn build(pmx: &Pmx, zip: Option<(&Zip, usize)>) -> Result<Model, String> {
    let nb = pmx.bones.len();
    if nb == 0 || nb > u16::MAX as usize {
        return Err(format!("The PMX has {nb} bones, which must be 1 to 65535"));
    }
    let bone_pos: Vec<Vec3> = pmx.bones.iter().map(|b| pos(b.pos)).collect();
    let nodes: Vec<Node> = pmx
        .bones
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let parent = if b.parent >= 0 && (b.parent as usize) < nb && b.parent as usize != i { b.parent } else { -1 };
            let t = if parent >= 0 { bone_pos[i] - bone_pos[parent as usize] } else { bone_pos[i] };
            Node { name: b.name.clone(), parent, t, r: Quat::IDENTITY, s: Vec3::ONE }
        })
        .collect();
    let mut notes = Vec::new();
    let rig = crate::pmx_rig::rig(pmx);
    let bone_at = |n: &str| pmx.bones.iter().position(|b| b.name == n).map(|i| bone_pos[i]);
    let eyes = rig.as_ref().and_then(|r| r.eyes.as_ref()).and_then(|e| Some([bone_at(&e.look[0])?, bone_at(&e.look[1])?]));
    let mut images: Vec<Image> = Vec::new();
    let mut image_of: HashMap<i32, i32> = HashMap::new();
    let mut image = |t: i32, images: &mut Vec<Image>, notes: &mut Vec<String>| -> i32 {
        if t < 0 || t as usize >= pmx.textures.len() {
            return -1;
        }
        *image_of.entry(t).or_insert_with(|| {
            let path = &pmx.textures[t as usize];
            let found = zip.and_then(|(z, base)| z.find_in(Some(base), path).and_then(|i| z.read(i).ok()));
            match found {
                Some(bytes) => {
                    let ext = path.rsplit('.').next().unwrap_or("").to_lowercase();
                    images.push(Image { name: path.clone(), mime: format!("image/{}", if ext == "jpg" { "jpeg" } else { ext.as_str() }), bytes: std::sync::Arc::new(bytes) });
                    images.len() as i32 - 1
                }
                None => {
                    notes.push(format!("Texture {path} is missing (only the .pmx was given, or the ZIP lacks it). Materials that use it have no texture"));
                    -1
                }
            }
        })
    };
    let mut decoded: HashMap<i32, Option<crate::img::Rgba>> = HashMap::new();
    let (mut parts, mut materials, mut maps, mut mat_params) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut local = vec![u32::MAX; pmx.verts.len()];
    let mut spheres: Vec<String> = Vec::new();
    let mut first = 0usize;
    for (mi, m) in pmx.mats.iter().enumerate() {
        let idx = pmx.indices.get(first..first + m.count).ok_or_else(|| format!("PMX material {}: faces beyond the index table", m.name))?;
        first += m.count;
        let mut part = MeshPart { name: m.name.clone(), node: 0, material: mi as i32, skin: 0, positions: Vec::new(), normals: Vec::new(), uvs: Vec::new(), joints: Vec::new(), weights: Vec::new(), indices: Vec::with_capacity(idx.len()), morphs: Vec::new(), morph_default: vec![0.0; pmx.morphs.len()], dirs: Vec::new(), colors: Vec::new() };
        let mut used: Vec<u32> = Vec::new();
        for &g in idx {
            let v = pmx.verts.get(g as usize).ok_or_else(|| format!("PMX material {}: vertex {g} out of range", m.name))?;
            if local[g as usize] == u32::MAX {
                local[g as usize] = part.positions.len() as u32;
                used.push(g);
                part.positions.push(pos(v.p).to_array());
                part.normals.push([-v.n[0], v.n[1], -v.n[2]]);
                part.uvs.push(v.uv);
                let (mut j, mut w) = ([0u16; 4], [0f32; 4]);
                for k in 0..4 {
                    if v.bones[k] >= 0 && (v.bones[k] as usize) < nb && v.w[k] > 0.0 {
                        (j[k], w[k]) = (v.bones[k] as u16, v.w[k]);
                    }
                }
                let sum: f32 = w.iter().sum();
                if sum > 0.0 {
                    w.iter_mut().for_each(|x| *x /= sum);
                } else {
                    w[0] = 1.0;
                }
                part.joints.push(j);
                part.weights.push(w);
            }
            part.indices.push(local[g as usize]);
        }
        for mo in &pmx.morphs {
            let hit: Vec<(u32, [f32; 3])> = mo.offsets.iter().filter(|(g, _)| local.get(*g as usize).is_some_and(|l| *l != u32::MAX)).map(|(g, d)| (local[*g as usize], [-d[0] * UNIT, d[1] * UNIT, -d[2] * UNIT])).collect();
            part.morphs.push(MorphTarget { name: mo.name.clone(), indices: hit.iter().map(|h| h.0).collect(), deltas: hit.iter().map(|h| h.1).collect(), normals: Vec::new() });
        }
        used.iter().for_each(|g| local[*g as usize] = u32::MAX);
        let base_image = image(m.tex, &mut images, &mut notes);
        let im = decoded.entry(base_image).or_insert_with(|| (base_image >= 0).then(|| crate::img::decode(&images[base_image as usize].bytes).ok()).flatten());
        let blend = m.diffuse[3] < 0.99 || im.as_ref().is_some_and(|im| sheer(im, &part.uvs, &part.indices));
        let mut kind = kind_of(&m.name);
        if matches!(kind, "skin" | "face")
            && let Some(share) = im.as_ref().and_then(|im| skin_share(im, &part.uvs, &part.indices)).filter(|s| *s < SKIN_SHARE)
        {
            notes.push(format!("Material {} is named like {}, but only {:.0}% of the texture it uses is skin-colored: treated as cloth (change it with kind in material.set)", m.name, if kind == "face" { "face" } else { "skin" }, share * 100.0));
            kind = "cloth";
        }
        let mut params: Vec<(String, Vec<f32>)> = vec![(format!("kind:{kind}"), Vec::new())];
        if m.flag & 16 == 0 {
            params.push(("outline.width".into(), vec![0.0]));
        }
        if blend {
            params.push(("blend.order".into(), vec![mi as f32]));
        }
        if m.sph_mode == 1 || m.sph_mode == 2 {
            params.push(("sphere.add".into(), vec![(m.sph_mode == 2) as u8 as f32]));
        }
        let mut map = Vec::new();
        for (name, t) in [("ramp", m.toon), ("sphere", if m.sph_mode == 1 || m.sph_mode == 2 { m.sph } else { -1 })] {
            let i = image(t, &mut images, &mut notes);
            if i >= 0 {
                map.push((name.to_string(), i as usize));
                if name == "sphere" {
                    spheres.push(format!("{}({},{})", m.name, images[i as usize].name, if m.sph_mode == 2 { "add" } else { "multiply" }));
                }
            }
        }
        if kind == "face" && !part.indices.is_empty() {
            params.push(("proxy.seam".into(), vec![0.004]));
            match crate::faceshade::bake(&part.positions, &part.uvs, &part.indices, 512, eyes).map(|im| crate::img::encode_png(&im)) {
                Some(Ok(bytes)) => {
                    images.push(Image { name: format!("{}.faceshade", m.name), mime: "image/png".into(), bytes: std::sync::Arc::new(bytes) });
                    map.push(("faceshade".to_string(), images.len() - 1));
                    notes.push(format!("Shadow map of face {}: {}", m.name, if eyes.is_some() { "shaped by the eye bones" } else { "no eye bones found, estimated from the size of the face" }));
                }
                _ => notes.push(format!("Face {}: cannot locate the nose tip and eyes, so no shadow map (shading uses smoothed normals)", m.name)),
            }
        }
        materials.push(Material { name: m.name.clone(), base_color: [1.0, 1.0, 1.0, m.diffuse[3].clamp(0.0, 1.0)], base_image, double_sided: m.flag & 1 != 0, alpha_mode: if blend { "BLEND" } else { "OPAQUE" }.to_string() });
        maps.push(map);
        mat_params.push(params);
        if !part.indices.is_empty() {
            parts.push(part);
        }
    }
    if !spheres.is_empty() {
        notes.push(format!("Sphere maps: {}", spheres.join("、")));
    }
    if pmx.other_morphs > 0 {
        notes.push(format!("{} shape keys that do not move vertices (bone, material, group …) were ignored", pmx.other_morphs));
    }
    notes.push("MMD IK chains run only after rigik.attach (needed by native VMD motions; for general motions use clips.attach with mode = \"retarget\", which gives the bone rotations directly)".into());
    if let Some(r) = &rig {
        notes.push(format!("Bone rules included: {} twist pairs, {} bones that turn with another bone (append); use pairs = \"asset\" in twist.attach and bones = \"asset\" in mimic.attach", r.twists.len(), r.mimics.len()));
    }
    let sway = crate::pmx_phys::sway(&pmx);
    match (&sway, &pmx.phys_note) {
        (Some(s), _) => notes.push(format!("Physics included: {} swinging chains, {} colliders, {} sideways links; use set = \"asset\" in jiggle.attach (the engine computes the swing and does not run MMD rigid bodies)", s.chains.len(), s.colliders.len(), s.links.len())),
        (None, Some(e)) => notes.push(format!("The rigid bodies and joints could not be read ({e}): no swinging chains")),
        (None, None) => {}
    }
    let mut model = Model::new(nodes, parts);
    model.skins = vec![Skin { joints: (0..nb).collect(), inverse_bind: bone_pos.iter().map(|p| Mat4::from_translation(-*p)).collect() }];
    (model.materials, model.images, model.maps, model.mat_params, model.notes) = (materials, images, maps, mat_params, notes);
    (model.sway, model.rig) = (sway.map(std::sync::Arc::new), rig.map(std::sync::Arc::new));
    Ok(model)
}
