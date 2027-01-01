use crate::clip::{Chan, Clip, MTrack, Track};
use crate::glb_in::Loaded;
use crate::rig::{Bone, Rig};
use crate::stage::{Alpha, Mat, Obj, Tex};
use engine_api::ApiError;
use engine_assets::{ChannelPath, Model};
use engine_core_mesh::chan::{Attr, Morph};
use engine_core_mesh::v::*;
use engine_core_mesh::Mesh;

fn xf_of(m: [f32; 16]) -> Xf {
    Xf { x: [m[0], m[1], m[2]], y: [m[4], m[5], m[6]], z: [m[8], m[9], m[10]], t: [m[12], m[13], m[14]] }
}

fn rig_of(m: &Model) -> (Rig, Vec<u16>) {
    let mut map = vec![0u16; m.nodes.len()];
    let mut rig = Rig::default();
    for &n in &m.order {
        let nd = &m.nodes[n];
        let parent = if nd.parent >= 0 { map[nd.parent as usize] as i32 } else { -1 };
        map[n] = rig.bones.len() as u16;
        rig.bones.push(Bone { name: nd.name.clone(), parent, t: nd.t.to_array(), r: nd.r.to_array(), s: nd.s.to_array(), tail: [f32::NAN; 3] });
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
    (rig, map)
}

pub fn read(m: &Model, name: &str, split: bool) -> Result<Loaded, ApiError> {
    let mut out = Loaded { objs: Vec::new(), mats: Vec::new(), texs: Vec::new(), rigs: Vec::new(), clips: Vec::new(), notes: m.notes.clone(), extra: Default::default() };
    for (i, im) in m.images.iter().enumerate() {
        match engine_assets::img::decode(&im.bytes) {
            Ok(d) => out.texs.push((format!("{name}.tex{i}"), Tex { w: d.width, h: d.height, px: d.data, srgb: true })),
            Err(e) => out.notes.push(format!("Cannot decode image {i} ({}): {e}", im.name)),
        }
    }
    let mat_name = |i: i32| if i >= 0 { format!("{name}.{}", m.materials[i as usize].name) } else { "default".into() };
    for (i, mt) in m.materials.iter().enumerate() {
        out.mats.push((mat_name(i as i32), Mat {
            base: mt.base_color,
            base_tex: (mt.base_image >= 0).then(|| format!("{name}.tex{}", mt.base_image)),
            two_sided: mt.double_sided,
            alpha: match mt.alpha_mode.as_str() { "MASK" => Alpha::Mask(0.5), "BLEND" => Alpha::Blend, _ => Alpha::Opaque },
            ..Mat::default()
        }));
    }
    let (rig, map) = rig_of(m);
    let rn = format!("{name}.rig");
    let rest = rig.rest_world();
    let any_skin = m.parts.iter().any(|p| p.skin >= 0);
    let mut merged = Mesh::new();
    for p in &m.parts {
        let mut part = Mesh::new();
        let mi = part.mat(&mat_name(p.material));
        let nv = p.positions.len();
        let fix: Vec<Xf> = if p.skin >= 0 {
            let sk = &m.skins[p.skin as usize];
            sk.joints.iter().zip(&sk.inverse_bind).map(|(j, ib)| rest[map[*j] as usize].mul(xf_of(ib.to_cols_array()))).collect()
        } else {
            vec![rest[map[p.node] as usize]]
        };
        let mut lin: Vec<Xf> = Vec::with_capacity(nv);
        for v in 0..nv {
            let (pp, nn) = (p.positions[v], p.normals.get(v).copied().unwrap_or(Y));
            let uv = p.uvs.get(v).copied().unwrap_or([0.0; 2]);
            let (q, n, l) = if p.skin >= 0 {
                let (j, w) = (p.joints[v], p.weights[v]);
                let (mut q, mut n) = ([0f32; 3], [0f32; 3]);
                let mut l = Xf { x: [0.0; 3], y: [0.0; 3], z: [0.0; 3], t: [0.0; 3] };
                for k in 0..4 {
                    if let Some(f) = fix.get(j[k] as usize).filter(|_| w[k] > 0.0) {
                        q = madd(q, f.point(pp), w[k]);
                        n = madd(n, f.normal(nn), w[k]);
                        l = Xf { x: madd(l.x, f.x, w[k]), y: madd(l.y, f.y, w[k]), z: madd(l.z, f.z, w[k]), t: [0.0; 3] };
                    }
                }
                (q, norm_or(n, nn), l)
            } else {
                (fix[0].point(pp), fix[0].normal(nn), fix[0])
            };
            part.push(q, n, uv, [255; 4]);
            lin.push(l);
        }
        if p.skin >= 0 {
            let sk = &m.skins[p.skin as usize];
            part.joints = p.joints.iter().map(|j| j.map(|x| sk.joints.get(x as usize).map(|n| map[*n]).unwrap_or(0))).collect();
            part.weights = p.weights.clone();
        } else if any_skin {
            part.joints = vec![[map[p.node], 0, 0, 0]; nv];
            part.weights = vec![[1.0, 0.0, 0.0, 0.0]; nv];
        }
        for t in p.indices.chunks_exact(3) {
            part.push_tri(t[0], t[1], t[2], mi);
        }
        for (k, mt) in p.morphs.iter().enumerate() {
            let mut mo = Morph::new(&mt.name, nv);
            mo.weight = p.morph_default.get(k).copied().unwrap_or(0.0);
            if !mt.normals.is_empty() {
                mo.dnrm = vec![[0.0; 3]; nv];
            }
            for (s, &vi) in mt.indices.iter().enumerate() {
                let vi = vi as usize;
                mo.dpos[vi] = lin[vi].dir(mt.deltas[s]);
                if let Some(d) = mt.normals.get(s) {
                    mo.dnrm[vi] = lin[vi].dir(*d);
                }
            }
            part.morphs.push(mo);
        }
        if !p.dirs.is_empty() {
            part.attrs.push(Attr { name: "_DIR".into(), dim: 3, dir: true, vals: (0..nv).map(|v| { let d = norm_or(lin[v].dir(p.dirs[v]), [0.0; 3]); [d[0], d[1], d[2], 0.0] }).collect() });
        }
        if split {
            let mut o = Obj::new(part);
            o.rig = o.mesh.skinned().then(|| rn.clone());
            out.objs.push((format!("{name}.{}", p.name), o));
        } else {
            merged.append(&part, Xf::ID);
        }
    }
    if !split {
        let mut o = Obj::new(merged);
        o.rig = o.mesh.skinned().then(|| rn.clone());
        out.objs.push((name.to_string(), o));
    }
    for c in &m.clips {
        let mut clip = Clip { rig: rn.clone(), duration: c.duration, ..Clip::default() };
        for ch in &c.channels {
            let Some(&b) = map.get(ch.node) else { continue };
            let chan = match ch.path { ChannelPath::Translation => Chan::T, ChannelPath::Rotation => Chan::R, ChannelPath::Scale => Chan::S };
            clip.tracks.push(Track { bone: rig.bones[b as usize].name.clone(), chan, times: ch.times.clone(), vals: ch.values.clone(), step: ch.step });
        }
        for w in &c.weights {
            clip.morph.push(MTrack { obj: name.to_string(), names: w.names.clone(), times: w.times.clone(), vals: w.values.clone(), step: w.step });
        }
        out.clips.push((format!("{name}.{}", c.name), clip));
    }
    if !m.nodes.is_empty() {
        out.rigs.push((rn, rig));
    }
    if out.objs.iter().all(|o| o.1.mesh.nt() == 0) {
        return Err(ApiError::new("bad_file", "The file has no mesh"));
    }
    Ok(out)
}
