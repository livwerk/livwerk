use crate::model::{Image, MeshPart, Model, Node};
use crate::scenery::{StaticMesh, StaticTexture, VERTEX_BYTES};
use glam::{Mat4, Quat, Vec3, Vec4};
use std::sync::Arc;

struct Pictures(Vec<(*const StaticTexture, Image)>);

fn mime(b: &[u8]) -> &'static str {
    if b.starts_with(&[0xFF, 0xD8]) { "image/jpeg" } else if crate::ktx2::is_ktx2(b) { "image/ktx2" } else if b.starts_with(b"RIFF") { "image/webp" } else { "image/png" }
}

impl Pictures {
    fn take(&mut self, t: &Arc<StaticTexture>) -> Result<usize, String> {
        if let Some(k) = self.0.iter().position(|x| x.0 == Arc::as_ptr(t)) {
            return Ok(k);
        }
        let bytes = t.source().ok_or_else(|| format!("Cannot read texture {}", t.name))?;
        self.0.push((Arc::as_ptr(t), Image { name: t.name.clone(), mime: mime(&bytes).into(), bytes }));
        Ok(self.0.len() - 1)
    }
}

fn part(name: &str, node: usize, material: u32, m: &StaticMesh) -> MeshPart {
    let rows = || m.vertex_bytes().chunks_exact(VERTEX_BYTES);
    let f = |b: &[u8], at: usize| f32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]);
    let n = |b: &[u8], at: usize| (i16::from_le_bytes([b[at], b[at + 1]]) as f32 / 32767.0).max(-1.0);
    let colors: Vec<[u8; 4]> = rows().map(|b| [b[28], b[29], b[30], b[31]]).collect();
    MeshPart {
        name: name.to_string(),
        node,
        material: material as i32,
        skin: -1,
        positions: rows().map(|b| [f(b, 0), f(b, 4), f(b, 8)]).collect(),
        normals: rows().map(|b| [n(b, 12), n(b, 14), n(b, 16)]).collect(),
        uvs: rows().map(|b| [f(b, 20), f(b, 24)]).collect(),
        joints: vec![[0; 4]; m.vertex_count()],
        weights: vec![[1.0, 0.0, 0.0, 0.0]; m.vertex_count()],
        indices: m.indices().to_vec(),
        morphs: Vec::new(),
        morph_default: Vec::new(),
        dirs: Vec::new(),
        colors: if colors.iter().all(|c| *c == [255; 4]) { Vec::new() } else { colors },
    }
}

fn stand(name: &str, xf: Mat4) -> (Node, bool) {
    let (s, r, t) = xf.to_scale_rotation_translation();
    let far = Mat4::from_scale_rotation_translation(s, r, t).to_cols_array().iter().zip(xf.to_cols_array()).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    let whole = far <= 1e-5 * (1.0 + xf.to_cols_array().iter().fold(0.0, |a: f32, x| a.max(x.abs())));
    let (t, r, s) = if whole { (t, r, s) } else { (Vec3::ZERO, Quat::IDENTITY, Vec3::ONE) };
    (Node { name: name.to_string(), parent: 0, t, r, s }, whole)
}

pub fn plain(m: &Model) -> Result<Model, String> {
    let s = m.scenery.as_ref().ok_or("Not a scene block")?;
    let mut places: Vec<Vec<Mat4>> = vec![Vec::new(); s.protos.len()];
    for p in &s.placed {
        let [a, b, c] = p.xf.map(Vec4::from);
        places[p.proto as usize].push(Mat4::from_cols(a, b, c, Vec4::W).transpose());
    }
    let mut nodes = vec![Node { name: "scenery".into(), parent: -1, t: Vec3::ZERO, r: Quat::IDENTITY, s: Vec3::ONE }];
    let (mut parts, mut lods, mut uv2, mut bend, mut inst) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (proto, at) in s.protos.iter().zip(places) {
        let one = at.first().copied().filter(|_| at.len() == 1);
        let (node, whole) = stand(&proto.name, one.unwrap_or(Mat4::IDENTITY));
        nodes.push(node);
        for x in &proto.pieces {
            let mesh = &x.mesh;
            parts.push(part(&proto.name, nodes.len() - 1, x.material, mesh));
            inst.push(if one.is_some() && whole { Vec::new() } else { at.clone() });
            let made = mesh.held().is_none_or(|h| h.of.made);
            let level = |l: &crate::scenery::LodLevel| (mesh.all_indices()[l.first as usize..(l.first + l.count) as usize].to_vec(), l.error);
            lods.push(if made { Vec::new() } else { mesh.lod_levels().iter().map(level).collect() });
            uv2.push(if mesh.has_uv2() { mesh.uv2_bytes().chunks_exact(8).map(|c| [0, 4].map(|k| f32::from_le_bytes([c[k], c[k + 1], c[k + 2], c[k + 3]]))).collect() } else { Vec::new() });
            let own: Vec<u16> = (0..mesh.vertex_count()).map(|i| mesh.extra(i) as u16).collect();
            bend.push(if own.iter().all(|b| *b == 0) { Vec::new() } else { own });
        }
    }
    let mut out = Model::new(nodes, parts);
    let mut pics = Pictures(Vec::new());
    for (k, mat) in m.materials.iter().enumerate() {
        let mut mat = mat.clone();
        mat.base_image = s.textures[k].as_ref().map_or(Ok(-1), |t| pics.take(t).map(|i| i as i32))?;
        out.materials.push(mat);
        out.maps.push(m.scenery_maps.get(k).into_iter().flatten().map(|(name, t)| Ok((name.clone(), pics.take(t)?))).collect::<Result<_, String>>()?);
    }
    out.images = pics.0.into_iter().map(|x| x.1).collect();
    (out.mat_params, out.notes, out.lods, out.uv2) = (m.mat_params.clone(), m.notes.clone(), lods, uv2);
    (out.extras.inst, out.extras.bend) = (inst, bend);
    out.extras.lights = m.extras.lights.iter().map(|l| crate::extras::AssetLight { node: 0, ..l.clone() }).collect();
    Ok(out)
}
