use super::kinds::{self, Finish};
use crate::stage::{Obj, Stage, Tex};
use engine_api::{ApiError, Value, json};
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use std::sync::Arc;

pub struct Tier<'a> {
    pub meshes: &'a [Mesh],
    pub kinds: &'a [(String, Finish)],
    pub texs: Vec<Arc<Tex>>,
    pub error: f32,
}

const MAPS: [&str; 3] = ["base", "normal", "data"];

fn joined(tiers: &[Tier], map: usize) -> Tex {
    let size = tiers[0].texs[map].w;
    let mut out = Tex::new(size, if tiers.len() > 1 { size + size / 2 } else { size }, tiers[0].texs[map].srgb);
    let mut paste = |t: &Tex, (x, y): (u32, u32)| (0..t.h).for_each(|r| {
        let (a, b) = (((y + r) * size + x) as usize * 4, (r * t.w) as usize * 4);
        out.px[a..a + t.w as usize * 4].copy_from_slice(&t.px[b..b + t.w as usize * 4]);
    });
    for (k, t) in tiers.iter().enumerate() {
        paste(&t.texs[map], spot(k, size));
    }
    if let Some(last) = tiers.get(1..).and_then(|t| t.last()) {
        let t = &last.texs[map];
        let from = if tiers.len() > 2 { t.w } else { 0 };
        for (x, y) in [(size / 2 + from, size), (size / 2, size + t.w.min(size / 4)), (size / 2 + t.w.min(size / 4), size + t.w.min(size / 4))] {
            if x + t.w <= size && y + t.h <= size + size / 2 {
                paste(t, (x, y));
            }
        }
    }
    out
}

fn spot(k: usize, size: u32) -> (u32, u32) {
    [(0, 0), (0, size), (size / 2, size)][k.min(2)]
}

pub fn bundle(st: &Stage, name: &str, tiers: &[Tier], labels: &[String]) -> Stage {
    let mut out = Stage { mats: st.mats.clone(), texs: st.texs.clone(), ..Stage::default() };
    let baked = tiers[0].texs.len() == 3;
    let mut all: Vec<(String, Finish)> = tiers[0].kinds.to_vec();
    let mut to: Vec<Vec<(String, String)>> = Vec::new();
    for t in tiers {
        to.push(t.kinds.iter().map(|(n, f)| {
            let near = all.iter().map(|x| (x.1.off(f), x.0.clone())).min_by(|a, b| a.0.total_cmp(&b.0)).filter(|x| x.0 <= 0.16);
            (n.clone(), near.map_or_else(|| { let own = format!("{name}.{}", all.len() + 1); all.push((own.clone(), f.clone())); own }, |x| x.1))
        }).collect());
    }
    if baked {
        MAPS.iter().enumerate().for_each(|(k, m)| { out.texs.insert(format!("{name}.{m}"), Arc::new(joined(tiers, k))); });
        all.iter().for_each(|(n, f)| { out.mats.insert(n.clone(), kinds::made(name, f)); });
    }
    let (wide, tall) = if baked { let t = tiers[0].texs[0].w as f32; (t, if tiers.len() > 1 { t * 1.5 } else { t }) } else { (1.0, 1.0) };
    for (g, label) in labels.iter().enumerate() {
        let (mut mesh, mut ends) = (Mesh::new(), Vec::new());
        for (k, t) in tiers.iter().enumerate() {
            let mut m = t.meshes[g].clone();
            if baked && m.nt() > 0 {
                let ours: Vec<bool> = m.mats.iter().map(|n| t.kinds.iter().any(|x| x.0 == *n)).collect();
                let mut on = vec![false; m.nv()];
                (0..m.nt()).filter(|t| ours[m.tri_mat[*t] as usize]).for_each(|t| m.tri(t).into_iter().for_each(|v| on[v] = true));
                let (own, at) = (t.texs[0].w as f32, spot(k, wide as u32));
                m.uv.iter_mut().zip(on).filter(|x| x.1).for_each(|(q, _)| *q = [(q[0] * own + at.0 as f32) / wide, (q[1] * own + at.1 as f32) / tall]);
                m.mats.iter_mut().for_each(|n| if let Some(x) = to[k].iter().find(|x| x.0 == *n) { *n = x.1.clone(); });
            }
            mesh.append(&m, Xf::ID);
            ends.push(mesh.nt());
        }
        if mesh.nt() > 0 {
            let lod = format!("own:{};{}", ends.iter().map(usize::to_string).collect::<Vec<_>>().join(","), tiers[1..].iter().map(|t| t.error.to_string()).collect::<Vec<_>>().join(","));
            out.objs.insert(label.clone(), Obj { lod: (tiers.len() > 1).then_some(lod), ..Obj::new(mesh) });
        }
    }
    out
}

pub fn parted(lod: &str, m: &Mesh, mat: usize, idx: &[u32]) -> Option<(Vec<u32>, Vec<(Vec<u32>, f32)>)> {
    let (ends, errors) = lod.strip_prefix("own:")?.split_once(';')?;
    let mut from = 0;
    let mut out = Vec::new();
    let mut last = 0;
    for e in ends.split(',').filter_map(|x| x.parse::<usize>().ok()) {
        let n = (last..e).filter(|t| m.tri_mat[*t] as usize == mat).count() * 3;
        out.push(if n > 0 { idx[from..from + n].to_vec() } else { vec![0; 3] });
        (from, last) = (from + n, e);
    }
    let base = out.remove(0);
    Some((base, out.into_iter().zip(errors.split(',').filter_map(|x| x.parse().ok())).collect()))
}

pub fn loosen(glb: &[u8]) -> Result<(Vec<u8>, Vec<(String, Vec<u8>)>), ApiError> {
    let bad = || ApiError::new("internal", "The GLB just written cannot be read back");
    let word = |at: usize| glb.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize).ok_or_else(bad);
    let n = word(12)?;
    let mut j: Value = serde_json::from_slice(glb.get(20..20 + n).ok_or_else(bad)?).map_err(|_| bad())?;
    let bin = glb.get(28 + n..).ok_or_else(bad)?;
    let views = j["bufferViews"].as_array().cloned().unwrap_or_default();
    let body = |v: &Value| { let at = v["byteOffset"].as_u64().unwrap_or(0) as usize; bin.get(at..at + v["byteLength"].as_u64().unwrap_or(0) as usize) };
    let (mut files, mut gone) = (Vec::new(), vec![false; views.len()]);
    for im in j["images"].as_array_mut().into_iter().flatten() {
        let Some(v) = im["bufferView"].as_u64().map(|v| v as usize).filter(|v| *v < views.len()) else { continue };
        let b = body(&views[v]).ok_or_else(bad)?;
        let tail = match im["mimeType"].as_str() { Some("image/ktx2") => "ktx2", Some("image/jpeg") => "jpg", _ => "png" };
        let file = format!("{:016x}.{tail}", crate::fnv(b));
        im["uri"] = json!(format!("tex/{file}"));
        if let Some(o) = im.as_object_mut() {
            o.remove("bufferView");
        }
        files.push((file, b.to_vec()));
        gone[v] = true;
    }
    let (mut kept, mut data, mut at) = (Vec::new(), Vec::new(), vec![0usize; views.len()]);
    for (i, v) in views.iter().enumerate().filter(|x| !gone[x.0]) {
        at[i] = kept.len();
        data.resize(data.len().next_multiple_of(4), 0);
        let mut v = v.clone();
        let b = body(&v).ok_or_else(bad)?.to_vec();
        v["byteOffset"] = json!(data.len());
        data.extend(b);
        kept.push(v);
    }
    data.resize(data.len().next_multiple_of(4), 0);
    fn moved(v: &mut Value, at: &[usize]) {
        match v {
            Value::Object(o) => o.iter_mut().for_each(|(k, x)| match x.as_u64().filter(|_| k == "bufferView") { Some(i) => *x = json!(at[i as usize]), None => moved(x, at) }),
            Value::Array(l) => l.iter_mut().for_each(|x| moved(x, at)),
            _ => {}
        }
    }
    moved(&mut j, &at);
    j["bufferViews"] = json!(kept);
    j["buffers"] = json!([{"byteLength": data.len()}]);
    let mut text = serde_json::to_vec(&j).map_err(|_| bad())?;
    text.resize(text.len().next_multiple_of(4), b' ');
    let mut out = Vec::with_capacity(28 + text.len() + data.len());
    out.extend_from_slice(b"glTF");
    for x in [2u32, (28 + text.len() + data.len()) as u32, text.len() as u32, 0x4E4F_534A] {
        out.extend_from_slice(&x.to_le_bytes());
    }
    out.extend(text);
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x004E_4942u32.to_le_bytes());
    out.extend(data);
    Ok((out, files))
}

