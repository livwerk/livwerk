use super::Bad;
use super::doc::Doc;
use super::packed::Held;
use crate::model::Model;
use crate::scenery::{Scenery, StaticMesh, StaticPiece, StaticProto};
use std::path::Path;
use std::sync::Arc;

pub fn model(b: &[u8], dir: Option<&Path>) -> Result<Model, Bad> {
    build(Doc::read(b)?, dir)
}

pub fn build(doc: Doc, dir: Option<&Path>) -> Result<Model, Bad> {
    let mut used = vec![false; doc.texs.len()];
    for m in &doc.mats {
        m.maps.iter().map(|x| x.1 as i32).chain([m.material.base_image]).filter_map(|i| usize::try_from(i).ok()).for_each(|i| used[i] = true);
    }
    let texs = super::tex::make(&doc.texs, &used, dir)?;
    let held: Vec<Arc<StaticMesh>> = doc.meshes.into_iter().map(|m| {
        let hi = m.errors.len();
        Arc::new(StaticMesh::hold(Held { of: Arc::new(m), lo: 0, hi }))
    }).collect();
    let protos = doc.protos.into_iter().map(|(name, p)| StaticProto { name, pieces: p.iter().map(|[m, mat]| StaticPiece { mesh: held[*m as usize].clone(), material: *mat }).collect() }).collect();
    let textures = doc.mats.iter().map(|m| usize::try_from(m.material.base_image).ok().and_then(|i| texs[i].clone())).collect();
    let maps = doc.mats.iter().map(|m| m.maps.iter().filter_map(|(k, t)| Some((k.clone(), texs[*t as usize].clone()?))).collect()).collect();
    let (mats, params) = doc.mats.into_iter().map(|m| (m.material, m.params)).unzip();
    let mut out = Model::scenery(mats, Scenery { protos, placed: doc.placed, textures }).map_err(Bad::Broken)?;
    (out.scenery_maps, out.mat_params, out.notes) = (maps, params, doc.notes);
    (out.extras.lights, out.extras.baked) = (doc.lights, true);
    Ok(out)
}

pub fn fit(m: &Model, make: bool, given: bool, cap: Option<u32>, err: f32) -> Result<Model, String> {
    let s = m.scenery.as_ref().ok_or("Not a scene block")?;
    let total: usize = s.protos.iter().flat_map(|p| &p.pieces).map(|x| x.mesh.index_count() / 3).sum();
    let trim = |mesh: &Arc<StaticMesh>| -> Arc<StaticMesh> {
        let Some(h) = mesh.held() else { return mesh.clone() };
        let tris = mesh.index_count() / 3;
        let (lo, hi) = mesh.bounds();
        let near = h.of.errors.iter().skip(1).take_while(|e| **e <= err * (hi - lo).length()).count();
        let counts: Vec<usize> = (1..=near).map(|k| h.count(k) / 3).collect();
        let want = cap.map(|c| ((c as u64 * tris as u64) / total.max(1) as u64).max(1) as usize).filter(|w| tris > *w);
        let at = want.map_or(0, |w| crate::scenery_from::pick_level(tris, &counts, w));
        let far = make || given && !h.of.made;
        let hi = if far { h.of.errors.len() } else { at + 1 };
        if (at, hi) == (h.lo, h.hi) { mesh.clone() } else { Arc::new(StaticMesh::hold(Held { of: h.of.clone(), lo: at, hi })) }
    };
    let mut seen: Vec<(*const StaticMesh, Arc<StaticMesh>)> = Vec::new();
    let protos = s.protos.iter().map(|p| StaticProto { name: p.name.clone(), pieces: p.pieces.iter().map(|x| {
        let key = Arc::as_ptr(&x.mesh);
        let mesh = seen.iter().find(|y| y.0 == key).map(|y| y.1.clone()).unwrap_or_else(|| {
            seen.push((key, trim(&x.mesh)));
            seen.last().expect("刚放进去").1.clone()
        });
        StaticPiece { mesh, material: x.material }
    }).collect() }).collect();
    let mut out = Model::scenery(m.materials.clone(), Scenery { protos, placed: s.placed.clone(), textures: s.textures.clone() })?;
    (out.scenery_maps, out.mat_params, out.notes) = (m.scenery_maps.clone(), m.mat_params.clone(), m.notes.clone());
    Ok(out)
}
