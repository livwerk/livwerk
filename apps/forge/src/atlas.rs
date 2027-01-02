use crate::scene::sample;
use crate::stage::{Alpha, Mat, Stage, Tex};
use engine_api::ApiError;
use engine_core_mesh::Mesh;
use std::collections::{BTreeMap, HashMap};

pub struct Packed {
    pub mesh: Mesh,
    pub mats: Vec<(String, Mat)>,
    pub texs: Vec<(String, Tex)>,
    pub draws_before: usize,
    pub draws_after: usize,
    pub fill: Vec<f32>,
    pub kept: Vec<String>,
}

fn key(m: &Mat) -> String {
    format!("{}{:?}{:?}{}", m.kind, m.params, m.alpha, m.two_sided)
}

fn shelves(sizes: &[(u32, u32)], size: u32, pad: u32) -> Option<Vec<(u32, u32)>> {
    let mut order: Vec<usize> = (0..sizes.len()).collect();
    order.sort_by(|a, b| sizes[*b].1.cmp(&sizes[*a].1).then(a.cmp(b)));
    let mut at = vec![(0, 0); sizes.len()];
    let (mut x, mut y, mut row) = (0u32, 0u32, 0u32);
    for i in order {
        let (w, h) = (sizes[i].0 + 2 * pad, sizes[i].1 + 2 * pad);
        if w > size {
            return None;
        }
        if x + w > size {
            x = 0;
            y += row;
            row = 0;
        }
        if y + h > size {
            return None;
        }
        at[i] = (x + pad, y + pad);
        x += w;
        row = row.max(h);
    }
    Some(at)
}

pub fn pack(st: &Stage, ids: &[String], id: &str, size: u32) -> Result<Packed, ApiError> {
    let mut all = Mesh::new();
    let mut draws_before = 0;
    for i in ids {
        let o = st.obj(i)?;
        if o.rig.is_some() || o.follow.is_some() {
            return Err(ApiError::bad_args(format!("Object {i} has a skeleton. Only still objects can be batched")));
        }
        draws_before += (0..o.mesh.mats.len()).filter(|mi| o.mesh.tri_mat.iter().any(|t| *t as usize == *mi)).count();
        all.append(&o.mesh, o.xf);
    }
    let mut out_of_range = vec![false; all.mats.len()];
    for t in 0..all.nt() {
        if all.tri(t).iter().any(|v| all.uv[*v].iter().any(|x| *x < -1e-3 || *x > 1.0 + 1e-3)) {
            out_of_range[all.tri_mat[t] as usize] = true;
        }
    }
    let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let mut kept = Vec::new();
    for (mi, name) in all.mats.iter().enumerate() {
        let m = st.mat(name);
        if m.normal_tex.is_some() || m.data_tex.is_some() || m.emit_tex.is_some() || m.ao_tex.is_some() || !m.layers().is_empty() || out_of_range[mi] || m.alpha == Alpha::Blend {
            kept.push(name.clone());
        } else {
            groups.entry(key(&m)).or_default().push(mi);
        }
    }
    let mut mats = Vec::new();
    let mut texs = Vec::new();
    let mut fill = Vec::new();
    let mut remap: HashMap<usize, (String, [f32; 4])> = HashMap::new();
    for (g, (_, members)) in groups.iter().enumerate() {
        let name = format!("{id}.atlas{g}");
        let mut tex_names: Vec<Option<String>> = Vec::new();
        for &mi in members {
            let t = st.mat(&all.mats[mi]).base_tex.filter(|t| st.texs.contains_key(t));
            if !tex_names.contains(&t) {
                tex_names.push(t);
            }
        }
        let white = Tex { w: 4, h: 4, px: vec![255; 64], srgb: true };
        let srcs: Vec<&Tex> = tex_names.iter().map(|t| t.as_ref().map(|t| st.texs[t].as_ref()).unwrap_or(&white)).collect();
        let area: f64 = srcs.iter().map(|t| t.w as f64 * t.h as f64).sum();
        let mut s = ((size as f64 * size as f64 * 0.85 / area.max(1.0)).sqrt()).min(1.0);
        let pad = 2;
        let (sizes, at) = loop {
            let sizes: Vec<(u32, u32)> = srcs.iter().map(|t| (((t.w as f64 * s) as u32).max(2), ((t.h as f64 * s) as u32).max(2))).collect();
            if let Some(at) = shelves(&sizes, size, pad) {
                break (sizes, at);
            }
            s *= 0.9;
        };
        let mut atlas = Tex::new(size, size, true);
        let mut used = 0u64;
        for (k, t) in srcs.iter().enumerate() {
            let ((w, h), (x0, y0)) = (sizes[k], at[k]);
            used += w as u64 * h as u64;
            for y in y0 as i64 - pad as i64..(y0 + h + pad) as i64 {
                for x in x0 as i64 - pad as i64..(x0 + w + pad) as i64 {
                    if x < 0 || y < 0 || x >= size as i64 || y >= size as i64 {
                        continue;
                    }
                    let u = ((x as f32 - x0 as f32 + 0.5) / w as f32).clamp(0.0, 1.0);
                    let v = ((y as f32 - y0 as f32 + 0.5) / h as f32).clamp(0.0, 1.0);
                    let c = sample(t, [u, v]);
                    atlas.put(x as u32, y as u32, [0, 1, 2].map(|i| crate::color::to_byte(c[i])).into_iter().chain([(c[3].clamp(0.0, 1.0) * 255.0 + 0.5) as u8]).collect::<Vec<_>>().try_into().unwrap());
                }
            }
        }
        fill.push(used as f32 / (size as f32 * size as f32));
        let tn = format!("{name}.base");
        texs.push((tn.clone(), atlas));
        let first = st.mat(&all.mats[members[0]]);
        mats.push((name.clone(), Mat { base: [1.0; 4], base_tex: Some(tn), ..first }));
        for &mi in members {
            let t = st.mat(&all.mats[mi]).base_tex.filter(|t| st.texs.contains_key(t));
            let k = tex_names.iter().position(|x| *x == t).unwrap();
            let ((w, h), (x0, y0)) = (sizes[k], at[k]);
            let f = size as f32;
            remap.insert(mi, (name.clone(), [x0 as f32 / f, y0 as f32 / f, w as f32 / f, h as f32 / f]));
        }
    }
    let mut mesh = all.clone();
    mesh.idx.clear();
    mesh.tri_mat.clear();
    mesh.mats.clear();
    let mut split: HashMap<(u32, u16), u32> = HashMap::new();
    for t in 0..all.nt() {
        let old = all.tri_mat[t] as usize;
        let (mname, r) = remap.get(&old).cloned().unwrap_or((all.mats[old].clone(), [0.0, 0.0, 1.0, 1.0]));
        let nm = mesh.mat(&mname);
        let base = st.mat(&all.mats[old]).base;
        let tinted = remap.contains_key(&old);
        let ids: Vec<u32> = all.tri(t).iter().map(|v| *split.entry((*v as u32, nm)).or_insert_with(|| {
            let id = mesh.push_copy(*v as u32);
            if tinted {
                let uv = all.uv[*v];
                mesh.uv[id as usize] = [r[0] + uv[0] * r[2], r[1] + uv[1] * r[3]];
                let c = all.col[*v];
                mesh.col[id as usize] = [0, 1, 2, 3].map(|k| ((c[k] as f32 * base[k]).clamp(0.0, 255.0) + 0.5) as u8);
            }
            id
        })).collect();
        mesh.push_tri(ids[0], ids[1], ids[2], nm);
    }
    mesh.compact();
    let draws_after = mesh.mats.len();
    Ok(Packed { mesh, mats, texs, draws_before, draws_after, fill, kept })
}
