use crate::fbx_node::{Node, parse};
use crate::glb_in::Loaded;
use crate::q;
use crate::rig::{Bone, Rig};
use crate::stage::{Mat, Obj};
use engine_api::ApiError;
use engine_core_mesh::mesh::mix_skin;
use engine_core_mesh::v::*;
use engine_core_mesh::Mesh;
use std::collections::{BTreeMap, HashMap};

fn bad(e: impl Into<String>) -> ApiError {
    ApiError::new("bad_file", e)
}

fn xf16(m: &[f64]) -> Xf {
    let f = |i: usize| m.get(i).copied().unwrap_or(0.0) as f32;
    Xf { x: [f(0), f(1), f(2)], y: [f(4), f(5), f(6)], z: [f(8), f(9), f(10)], t: [f(12), f(13), f(14)] }
}

pub(crate) fn v3(v: Option<Vec<f64>>, d: V3) -> V3 {
    match v {
        Some(v) if v.len() >= 3 => [v[0] as f32, v[1] as f32, v[2] as f32],
        _ => d,
    }
}

pub(crate) fn trs(t: V3, pre: V3, r: V3, post: V3, s: V3) -> Xf {
    let inv_post = Xf::euler(post).inverse().unwrap_or(Xf::ID);
    Xf::translate(t).mul(Xf::euler(pre)).mul(Xf::euler(r)).mul(inv_post).mul(Xf::scale(s))
}

fn objects(root: &Node) -> HashMap<i64, (&Node, String, String)> {
    let mut out = HashMap::new();
    for o in root.kid("Objects").map(|o| o.kids.as_slice()).unwrap_or(&[]) {
        let Some(id) = o.props.first().and_then(|p| p.int()) else { continue };
        let full = o.props.get(1).map(|p| p.str().to_string()).unwrap_or_default();
        let name = full.split("\u{0}\u{1}").next().unwrap_or("").split("::").last().unwrap_or("").to_string();
        let class = o.props.get(2).map(|p| p.str().to_string()).unwrap_or_default();
        out.insert(id, (o, name, class));
    }
    out
}

pub(crate) struct Scene<'a> {
    pub(crate) objs: HashMap<i64, (&'a Node, String, String)>,
    pub(crate) links: Vec<(i64, i64, String)>,
}

impl Scene<'_> {
    pub(crate) fn kids_of(&self, parent: i64, kind: &str) -> Vec<i64> {
        self.links.iter().filter(|l| l.1 == parent && self.objs.get(&l.0).is_some_and(|o| o.0.name == kind)).map(|l| l.0).collect()
    }
    pub(crate) fn parents_of(&self, child: i64, kind: &str) -> Vec<i64> {
        self.links.iter().filter(|l| l.0 == child && self.objs.get(&l.1).is_some_and(|o| o.0.name == kind)).map(|l| l.1).collect()
    }
}

pub fn read(bytes: &[u8], id: &str, split: bool, o: &crate::fbx_tex::Opts) -> Result<Loaded, ApiError> {
    let (_ver, root) = parse(bytes).map_err(bad)?;
    let objs = objects(&root);
    let links = root.kid("Connections").map(|c| c.all("C").map(|c| (c.props.get(1).and_then(|p| p.int()).unwrap_or(0), c.props.get(2).and_then(|p| p.int()).unwrap_or(0), c.props.get(3).map(|p| p.str().to_string()).unwrap_or_default())).collect()).unwrap_or_default();
    let sc = Scene { objs, links };
    let mut out = Loaded { objs: Vec::new(), mats: Vec::new(), texs: Vec::new(), rigs: Vec::new(), clips: Vec::new(), notes: Vec::new(), extra: Default::default() };
    let gs = root.kid("GlobalSettings");
    let gi = |k: &str, d: i64| gs.and_then(|g| g.p70(k)).and_then(|v| v.first().map(|x| *x as i64)).unwrap_or(d);
    let (ua, us, fa, fs, ca, cs) = (gi("UpAxis", 1), gi("UpAxisSign", 1), gi("FrontAxis", 2), gi("FrontAxisSign", 1), gi("CoordAxis", 0), gi("CoordAxisSign", 1));
    let unit = gs.and_then(|g| g.p70("UnitScaleFactor")).and_then(|v| v.first().copied()).unwrap_or(1.0) as f32 * 0.01;
    let ax = |v: V3| -> V3 { [-(cs as f32) * v[ca.clamp(0, 2) as usize], us as f32 * v[ua.clamp(0, 2) as usize], fs as f32 * v[fa.clamp(0, 2) as usize]] };
    let c = Xf { x: ax(X), y: ax(Y), z: ax(Z), t: [0.0; 3] };
    let cinv = c.inverse().ok_or_else(|| bad("The axis settings of the FBX are invalid (two axes coincide)"))?;
    let to_engine = |m: Xf| -> Xf { let k = c.mul(m).mul(cinv); Xf { t: mul(k.t, unit), ..k } };
    if (ua, us, fa, fs) == (2, 1, 1, 1) {
        out.notes.push("This FBX was exported from Blender with its native axes (Z up, forward +Y). Converted by the axes the file declares, a figure facing −Y in Blender turns its back to +Z (the GLB of the same asset faces +Z). clip.retarget aligns the facing itself; in a scene, turn it half a circle".into());
    }
    let mut models: Vec<i64> = sc.objs.iter().filter(|(_, o)| o.0.name == "Model" && !["Camera", "Light"].contains(&o.2.as_str())).map(|(k, _)| *k).collect();
    models.sort_unstable();
    let parent_of = |m: i64| sc.parents_of(m, "Model").into_iter().next();
    let local = |m: i64| -> Xf {
        let n = sc.objs[&m].0;
        trs(v3(n.p70("Lcl Translation"), [0.0; 3]), v3(n.p70("PreRotation"), [0.0; 3]), v3(n.p70("Lcl Rotation"), [0.0; 3]), v3(n.p70("PostRotation"), [0.0; 3]), v3(n.p70("Lcl Scaling"), [1.0; 3]))
    };
    let depth = |mut m: i64| { let mut d = 0; while let Some(p) = parent_of(m) { m = p; d += 1; if d > 256 { break; } } d };
    models.sort_by_key(|m| (depth(*m), *m));
    let mut bone_of: HashMap<i64, usize> = HashMap::new();
    let mut rig = Rig::default();
    let mut world_file: Vec<Xf> = Vec::new();
    for &m in &models {
        let p = parent_of(m).and_then(|p| bone_of.get(&p).copied());
        let lf = local(m);
        world_file.push(match p { Some(p) => world_file[p].mul(lf), None => lf });
        let (t, r, s) = q::decompose(to_engine(lf)).unwrap_or_else(|| { out.notes.push(format!("Node {} is sheared. Only its translation was used", sc.objs[&m].1)); (to_engine(lf).t, q::QID, [1.0; 3]) });
        bone_of.insert(m, rig.bones.len());
        rig.bones.push(Bone { name: sc.objs[&m].1.clone(), parent: p.map(|p| p as i32).unwrap_or(-1), t, r, s, tail: [f32::NAN; 3] });
    }
    let off = |n: &Node, k: &str| n.p70(k).is_some_and(|v| v.iter().any(|x| x.abs() > 1e-4));
    let mut pivots: Vec<&str> = sc.objs.values().filter(|x| x.0.name == "Model" && (off(x.0, "RotationPivot") || off(x.0, "RotationOffset"))).map(|x| x.1.as_str()).collect();
    pivots.sort_unstable();
    if !pivots.is_empty() {
        out.notes.push(format!("{} nodes have rotation pivots or offsets (RotationPivot / RotationOffset), which are not supported: bake the pivots when exporting. For example {}", pivots.len(), pivots.iter().take(5).copied().collect::<Vec<_>>().join("、")));
    }
    let heads: Vec<V3> = rig.rest_world().iter().map(|w| w.t).collect();
    for i in 0..rig.bones.len() {
        let child = rig.bones.iter().position(|b| b.parent == i as i32);
        rig.bones[i].tail = match (child, rig.bones[i].parent) {
            (Some(c), _) => heads[c],
            (None, p) if p >= 0 => madd(heads[i], sub(heads[i], heads[p as usize]), 0.5),
            _ => add(heads[i], [0.0, 0.05, 0.0]),
        };
    }
    let rn = format!("{id}.rig");
    let mut merged = Mesh::new();
    let mut any_skin = false;
    let mut tcache = crate::fbx_tex::Cache::default();
    let mut geoms: Vec<i64> = sc.objs.iter().filter(|(_, o)| o.0.name == "Geometry" && o.2 == "Mesh").map(|(k, _)| *k).collect();
    geoms.sort_unstable();
    for g in geoms {
        let Some(&model) = sc.parents_of(g, "Model").first() else { continue };
        let (gn, mname) = (sc.objs[&g].0, sc.objs[&model].1.clone());
        let mn = sc.objs[&model].0;
        let geo = trs(v3(mn.p70("GeometricTranslation"), [0.0; 3]), [0.0; 3], v3(mn.p70("GeometricRotation"), [0.0; 3]), [0.0; 3], v3(mn.p70("GeometricScaling"), [1.0; 3]));
        let mut mats: Vec<i64> = sc.kids_of(model, "Material");
        mats.dedup();
        let (mut m, cps, has_n) = crate::fbx_mesh::build(gn, &mats.iter().map(|m| format!("{id}.{}", sc.objs[m].1)).collect::<Vec<_>>(), o.t.weld).map_err(bad)?;
        let ncp = gn.val("Vertices").map(|v| v.floats().len() / 3).unwrap_or(0);
        let mut per_cp: Vec<Vec<(u16, f32)>> = vec![Vec::new(); ncp];
        let mut fix: BTreeMap<u16, Xf> = BTreeMap::new();
        let mesh_world = world_file[bone_of[&model]];
        let gap = |a: Xf, b: Xf| -> f32 { [sub(a.x, b.x), sub(a.y, b.y), sub(a.z, b.z), sub(a.t, b.t)].iter().map(|d| len(*d)).sum() };
        for skin in sc.kids_of(g, "Deformer").into_iter().filter(|d| sc.objs[d].2 == "Skin") {
            for cl in sc.kids_of(skin, "Deformer").into_iter().filter(|d| sc.objs[d].2 == "Cluster") {
                let Some(&bone) = sc.kids_of(cl, "Model").first().and_then(|b| bone_of.get(b)) else { continue };
                let cn = sc.objs[&cl].0;
                let (idx, w) = (cn.val("Indexes").map(|p| p.ints()).unwrap_or_default(), cn.val("Weights").map(|p| p.floats()).unwrap_or_default());
                let (t, tl) = (xf16(&cn.val("Transform").map(|p| p.floats()).unwrap_or_default()), xf16(&cn.val("TransformLink").map(|p| p.floats()).unwrap_or_default()));
                let to_bone = if gap(tl.mul(t), mesh_world) < gap(t, mesh_world) { t } else { tl.inverse().unwrap_or(Xf::ID).mul(t) };
                fix.insert(bone as u16, world_file[bone].mul(to_bone));
                for (i, ww) in idx.iter().zip(&w) {
                    if let Some(l) = per_cp.get_mut(*i as usize) {
                        l.push((bone as u16, *ww as f32));
                    }
                }
            }
        }
        let skinned = per_cp.iter().any(|l| !l.is_empty());
        let world = world_file[bone_of[&model]].mul(geo);
        let base: Vec<V3> = m.pos.clone();
        let mut lin: Vec<Xf> = Vec::with_capacity(m.nv());
        if skinned {
            any_skin = true;
            m.joints = Vec::with_capacity(m.nv());
            m.weights = Vec::with_capacity(m.nv());
            for v in 0..m.nv() {
                let l = &per_cp[cps[v] as usize];
                let (j, w) = if l.is_empty() { ([bone_of[&model] as u16, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]) } else { mix_skin(l.iter().map(|(b, w)| ([*b, 0, 0, 0], [1.0, 0.0, 0.0, 0.0], *w))) };
                let mut acc = Xf { x: [0.0; 3], y: [0.0; 3], z: [0.0; 3], t: [0.0; 3] };
                for k in 0..4 {
                    if w[k] > 0.0 {
                        let f = fix.get(&j[k]).copied().unwrap_or(world).mul(geo);
                        acc = Xf { x: madd(acc.x, f.x, w[k]), y: madd(acc.y, f.y, w[k]), z: madd(acc.z, f.z, w[k]), t: madd(acc.t, f.t, w[k]) };
                    }
                }
                m.joints.push(j);
                m.weights.push(w);
                lin.push(acc);
            }
        } else {
            lin = vec![world; m.nv()];
        }
        for v in 0..m.nv() {
            m.pos[v] = mul(c.dir(lin[v].point(base[v])), unit);
            m.nrm[v] = norm_or(c.dir(lin[v].normal(m.nrm[v])), Y);
        }
        for t in m.idx.chunks_exact_mut(3) {
            t.swap(1, 2);
        }
        let mut shapes: Vec<(String, f32, &Node)> = Vec::new();
        for bs in sc.kids_of(g, "Deformer").into_iter().filter(|d| sc.objs[d].2 == "BlendShape") {
            for ch in sc.kids_of(bs, "Deformer").into_iter().filter(|d| sc.objs[d].2 == "BlendShapeChannel") {
                let w = sc.objs[&ch].0.val("DeformPercent").and_then(|p| p.num()).unwrap_or(0.0) as f32 / 100.0;
                if let Some(sh) = sc.kids_of(ch, "Geometry").into_iter().find(|x| sc.objs[x].2 == "Shape") {
                    shapes.push((sc.objs[&ch].1.clone(), w, sc.objs[&sh].0));
                }
            }
        }
        crate::fbx_mesh::blendshapes(&shapes, &cps, &mut m, &|v, d| mul(c.dir(lin[v].dir(d)), unit));
        if !has_n {
            engine_core_mesh::normals::auto(&mut m, 40.0);
        }
        for mi in &mats {
            let mn = sc.objs[mi].0;
            let col = v3(mn.p70("DiffuseColor"), [0.8; 3]);
            let k = mn.p70("DiffuseFactor").and_then(|v| v.first().copied()).unwrap_or(1.0) as f32;
            let name = format!("{id}.{}", sc.objs[mi].1);
            if !out.mats.iter().any(|x| x.0 == name) {
                let mut mat = Mat { base: [col[0] * k, col[1] * k, col[2] * k, 1.0], ..Mat::default() };
                crate::fbx_tex::attach(&sc, *mi, &name, id, &mut mat, o, &mut tcache, &mut out);
                out.mats.push((name, mat));
            }
        }
        if split {
            let mut o = Obj::new(m);
            o.rig = skinned.then(|| rn.clone());
            out.objs.push((format!("{id}.{mname}"), o));
        } else {
            if any_skin && !skinned {
                m.joints = vec![[bone_of[&model] as u16, 0, 0, 0]; m.nv()];
                m.weights = vec![[1.0, 0.0, 0.0, 0.0]; m.nv()];
            }
            merged.append(&m, Xf::ID);
        }
    }
    if !split {
        let mut o = Obj::new(merged);
        o.rig = (any_skin && o.mesh.skinned()).then(|| rn.clone());
        out.objs.push((id.to_string(), o));
    }
    out.clips = crate::fbx_mesh::clips(&sc, &bone_of, &rig, &rn, id, &to_engine);
    out.rigs.push((rn, rig));
    if out.objs.iter().all(|o| o.1.mesh.nt() == 0) {
        return Err(bad("The FBX has no mesh"));
    }
    Ok(out)
}
