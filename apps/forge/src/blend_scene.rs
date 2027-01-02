use crate::blend::Blend;
use crate::blend_assets::{slots, to_engine};
use crate::blend_mat::Mats;
use crate::blend_mesh::{M4, apply, world};
use crate::blend_smesh::SMesh;
use crate::cmd_blend::id_name;
use crate::glb_in::Loaded;
use crate::stage::Obj;
use engine_api::ApiError;
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, normals};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::rc::Rc;

pub struct Opts<'a> {
    pub split: bool,
    pub only: &'a [String],
    pub tex_max: u32,
    pub dir: Option<&'a Path>,
    pub hidden: bool,
    pub sides: bool,
    pub bones: bool,
    pub solve: bool,
    pub baked: Option<&'a Path>,
}

fn build(sm: &SMesh, m: &M4, mats: &[String], drop: &[bool], fallback: &str, auto_deg: Option<f32>) -> (Mesh, Vec<u32>, f32) {
    let det = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[1][0] * (m[0][1] * m[2][2] - m[0][2] * m[2][1]) + m[2][0] * (m[0][1] * m[1][2] - m[0][2] * m[1][1]);
    let mirrored = det < 0.0;
    let wpos: Vec<V3> = sm.pos.iter().map(|p| to_engine(apply(m, *p))).collect();
    let mut out = Mesh::new();
    let mut seen: HashMap<(u32, u32, u32), u32> = HashMap::new();
    let mut ids: Vec<u32> = Vec::new();
    let mut src: Vec<u32> = Vec::new();
    for (f, &(ls, tl)) in sm.faces.iter().enumerate() {
        if tl < 3 || drop.get(sm.mat[f] as usize).copied().unwrap_or(false) {
            continue;
        }
        let mi = out.mat(mats.get(sm.mat[f] as usize).map_or(fallback, String::as_str));
        ids.clear();
        for c in ls as usize..(ls + tl) as usize {
            let v = sm.cv[c];
            let uv = sm.uv.as_ref().map_or([0.0, 0.0], |u| u[c]);
            ids.push(*seen.entry((v, uv[0].to_bits(), uv[1].to_bits())).or_insert_with(|| {
                src.push(v);
                out.push(wpos[v as usize], Y, [uv[0], 1.0 - uv[1]], [255; 4])
            }));
        }
        let n = ids.len();
        for k in 1..n - 1 {
            if mirrored {
                out.push_tri(ids[0], ids[k], ids[k + 1], mi);
            } else {
                out.push_tri(ids[0], ids[n - k], ids[n - k - 1], mi);
            }
        }
    }
    let smooth = sm.smooth.iter().filter(|s| **s).count();
    let crease = if smooth * 2 < sm.smooth.len() { 0.0 } else { auto_deg.unwrap_or(180.0) };
    (out, src, crease)
}

pub fn read(b: &Blend, id: &str, o: &Opts) -> Result<Loaded, ApiError> {
    let want: Vec<String> = o.only.iter().map(|w| w.to_lowercase()).filter(|w| !w.is_empty()).collect();
    let mut out = Loaded { objs: Vec::new(), mats: Vec::new(), texs: Vec::new(), rigs: Vec::new(), clips: Vec::new(), notes: Vec::new(), extra: Default::default() };
    let mut mats = Mats::new(id, o.tex_max, o.dir, o.sides);
    let mut auto_mods = 0usize;
    let mut key_stats = (0usize, 0usize, 0usize, 0usize, 0usize);
    let mut meshes: HashMap<u64, Option<Rc<SMesh>>> = HashMap::new();
    let mut merged = Mesh::new();
    let mut skipped: BTreeMap<String, usize> = BTreeMap::new();
    let (mut mods, mut mixed, mut custom) = (BTreeMap::<String, usize>::new(), 0usize, 0usize);
    let mut names: HashMap<String, usize> = HashMap::new();
    let fallback = format!("{id}.default");
    let hidden = if o.hidden { None } else { crate::blend_vis::hidden(b)? };
    let mut bones = if o.bones { Some(crate::blend_bones::Bones::new(b, id, o.solve, o.baked)?) } else { None };
    for k in b.blocks.iter().filter(|k| &k.code == b"OB\0\0") {
        let ob = b.view(k, 0)?;
        let data = ob.ptr("data")?;
        if b.block_at(data).map(|d| &d.code[..2]) != Some(b"ME") {
            continue;
        }
        let name = id_name(&ob)?;
        if !want.is_empty() && !want.iter().any(|w| name.to_lowercase().contains(w.as_str())) {
            continue;
        }
        let off = match &hidden {
            Some(h) => h.get(&k.old).cloned(),
            None if o.hidden => None,
            None => ob.pick(&["visibility_flag", "restrictflag"]).map(|f| ob.int(f)).transpose()?.is_some_and(|f| f & 4 != 0).then(|| "the object is off for renders".to_string()),
        };
        if let Some(why) = off {
            *skipped.entry(format!("hidden in renders ({why})")).or_default() += 1;
            continue;
        }
        let Some(me) = b.view_as(data, "Mesh")? else { continue };
        let sm = meshes.entry(data).or_insert_with(|| match crate::blend_smesh::read(&me) {
            Ok(m) => Some(Rc::new(m)),
            Err(e) => {
                *skipped.entry(format!("cannot read its mesh: {}", e.msg)).or_default() += 1;
                None
            }
        });
        let Some(sm) = sm.clone() else {
            *skipped.entry("its mesh cannot be read (see above)".into()).or_default() += 1;
            continue;
        };
        if sm.faces.is_empty() {
            *skipped.entry("no faces".into()).or_default() += 1;
            continue;
        }
        let mut sm = sm;
        let mut keys = None;
        if o.bones {
            let (k, absolute) = crate::blend_keys::read(b, &me, sm.pos.len())?;
            key_stats.2 += absolute as usize;
            if let Some(k) = k.filter(|k| !k.usable().is_empty()) {
                let dv = crate::blend_skin::dverts(&me)?;
                let (base, layers) = k.layers(&crate::blend_skin::groups(&ob, &me)?, dv.as_deref());
                sm = Rc::new(SMesh { pos: base, cv: sm.cv.clone(), faces: sm.faces.clone(), uv: sm.uv.clone(), mat: sm.mat.clone(), smooth: sm.smooth.clone(), auto_deg: sm.auto_deg, keys: layers, notes: sm.notes.clone() });
                keys = Some(k);
            }
        }
        let (mut origin, mut mirrors) = (None::<Vec<(u32, u8)>>, 0usize);
        if o.bones {
            for md in crate::blend_skin::mirrors_before_armature(&ob)? {
                match crate::blend_mirror::mirror_smesh(&sm, &ob, &md) {
                    Ok((m2, og)) => {
                        origin = Some(match origin {
                            Some(prev) => og.iter().map(|(v, f)| (prev[*v as usize].0, crate::blend_mirror::vgroup_mix(prev[*v as usize].1, *f))).collect(),
                            None => og,
                        });
                        sm = Rc::new(m2);
                        mirrors += 1;
                    }
                    Err(e) => out.notes.push(format!("Object {name}: mirror modifier not applied: {}", e.msg)),
                }
            }
        }
        let follow = match bones.as_mut() {
            Some(bz) => bz.follow(&ob)?,
            None => None,
        };
        let m = match (&follow, world(&ob)) {
            (Some(f), _) => f.0,
            (None, Ok(m)) => m,
            (None, Err(e)) => {
                *skipped.entry(e.msg.clone()).or_default() += 1;
                continue;
            }
        };
        let mut auto_deg = sm.auto_deg;
        let mut mirror_seen = 0usize;
        for (st, md) in ob.list_at("modifiers", "ModifierData", 1000)? {
            if st == "NodesModifierData" && md.int("mode")? & 2 != 0 {
                if let Some((group, ps)) = crate::blend_idprop::nodes_modifier(&md)? {
                    let angle = ps.iter().filter(|(k, _)| !k.ends_with("_use_attribute") && !k.ends_with("_attribute_name")).find_map(|(_, v)| v.as_f64().filter(|_| v.is_f64()));
                    if let (true, Some(a)) = (group == "Auto Smooth" || group == "Smooth by Angle", angle) {
                        auto_deg = Some((a as f32).to_degrees().clamp(0.0, 180.0));
                        auto_mods += 1;
                        continue;
                    }
                }
            }
            if st == "MirrorModifierData" && mirror_seen < mirrors && md.int("mode")? & 3 != 0 {
                mirror_seen += 1;
                continue;
            }
            if !(o.bones && st == "ArmatureModifierData") {
                *mods.entry(st.strip_suffix("ModifierData").unwrap_or(st).to_string()).or_default() += 1;
            }
        }
        let (ns, nf) = (sm.smooth.iter().filter(|s| **s).count(), sm.smooth.len());
        mixed += (ns != 0 && ns != nf) as usize;
        custom += (!sm.notes.is_empty()) as usize;
        let slot_names: Vec<String> = slots(&ob, &me)?.into_iter().map(|addr| mats.name(b, addr, &mut out)).collect::<Result<_, ApiError>>()?;
        let drop: Vec<bool> = slot_names.iter().map(|n| mats.volume(n)).collect();
        let (mut mesh, src, crease) = build(&sm, &m, &slot_names, &drop, &fallback, auto_deg);
        if mesh.nt() == 0 {
            *skipped.entry(if drop.iter().any(|d| *d) { "only a volume material (fog), no surface" } else { "no triangles (every face has fewer than three corners)" }.into()).or_default() += 1;
            continue;
        }
        let skin = match bones.as_mut() {
            Some(bz) => bz.skin(&ob, &me, &name, &src, origin.as_deref(), mirrors, &sm.pos, &m)?,
            None => None,
        };
        let rig = skin.map(|(rn, joints, weights)| {
            (mesh.joints, mesh.weights) = (joints, weights);
            rn
        });
        if let Some(k) = &keys {
            for (layer, kb) in sm.keys.iter().zip(k.usable()) {
                let dpos = src.iter().map(|v| sub(to_engine(apply(&m, layer[*v as usize])), to_engine(apply(&m, sm.pos[*v as usize])))).collect();
                mesh.morphs.push(engine_core_mesh::chan::Morph { name: k.blocks[kb].name.clone(), dpos, dnrm: Vec::new(), weight: k.blocks[kb].value });
            }
            key_stats.0 += 1;
            key_stats.1 += mesh.morphs.len();
        }
        normals::auto(&mut mesh, crease);
        if o.split || rig.is_some() || follow.is_some() || keys.is_some() {
            let n = names.entry(name.clone()).or_default();
            *n += 1;
            let key = if *n == 1 { format!("{id}.{name}") } else { format!("{id}.{name}#{n}") };
            if let (Some(k), Some(bz)) = (&keys, bones.as_mut()) {
                if let Some((act, f0, track)) = k.track(&bz.acts, &key, bz.fps) {
                    bz.morph_tracks.push((rig.clone(), act, f0, track));
                }
                let (kd, skipped) = crate::blend_keys::drivers(b, &me, &bz.arms, &key, k)?;
                key_stats.3 += skipped;
                key_stats.4 += kd.len();
                bz.key_drivers.extend(kd);
            }
            let mut obj = Obj::new(mesh);
            obj.rig = rig;
            obj.follow = follow.map(|f| (f.1, f.2));
            out.objs.push((key, obj));
        } else {
            merged.append(&mesh, Xf::ID);
        }
    }
    if !o.split && merged.nt() > 0 {
        out.objs.push((id.to_string(), Obj::new(merged)));
    }
    if let (true, Some(bz)) = (out.objs.is_empty(), bones.as_mut()) {
        bz.sticks(&mut out);
    }
    if out.objs.is_empty() {
        return Err(ApiError::new("bad_file", "No readable mesh object in the .blend file (or objects filtered out all of them)").with("skipped", format!("{skipped:?}")));
    }
    for (why, n) in skipped {
        out.notes.push(format!("Skipped {n} objects: {why}"));
    }
    if key_stats.0 + key_stats.2 > 0 {
        let mut s = format!("Shape keys: {} objects, {} keys (default weight = the saved value)", key_stats.0, key_stats.1);
        if key_stats.4 > 0 {
            s += &format!("; {} keys are driven by the skeleton: in clips they follow it frame by frame (kept in the shape key tracks of each clip)", key_stats.4);
        }
        if key_stats.3 > 0 {
            s += &format!("; {} drivers were not evaluated (they do not read the skeleton, need Python, or drive unused keys). Those keys keep the saved values", key_stats.3);
        }
        if key_stats.2 > 0 {
            s += &format!("; {} more objects use absolute shape keys (arranged in time), which were not read", key_stats.2);
        }
        out.notes.push(s);
    }
    if !mods.is_empty() {
        out.notes.push(format!("Modifiers not applied: {}", mods.iter().map(|(k, n)| format!("{k} × {n}")).collect::<Vec<_>>().join("、")));
    }
    if auto_mods > 0 {
        out.notes.push(format!("{auto_mods} objects get auto smooth from a geometry nodes modifier (Auto Smooth / Smooth by Angle): the angle was used"));
    }
    if mixed > 0 {
        out.notes.push(format!("{mixed} objects mix flat and smooth faces. Normals follow the majority"));
    }
    if custom > 0 {
        out.notes.push(format!("{custom} objects have custom normals, which were ignored (recomputed from smoothing and angle)"));
    }
    out.notes.extend(mats.notes());
    if let Some(bz) = bones {
        bz.finish(b, &mut out);
    }
    Ok(out)
}
