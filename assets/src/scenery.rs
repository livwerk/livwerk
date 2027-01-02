pub use crate::static_tex::StaticTexture;
use crate::fmesh::packed::{Flat, Held};
use glam::Vec3;
use std::sync::{Arc, OnceLock};

pub const VERTEX_BYTES: usize = 32;
pub const UV2_BYTES: usize = 8;

pub struct StaticMesh {
    flat: OnceLock<Flat>,
    held: Option<Held>,
    own_uv2: bool,
    count: usize,
    base: usize,
    lods: Vec<LodLevel>,
    bounds: (Vec3, Vec3),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LodLevel {
    pub first: u32,
    pub count: u32,
    pub error: f32,
}

impl StaticMesh {
    pub fn new(positions: &[[f32; 3]], normals: &[[f32; 3]], uvs: &[[f32; 2]], colors: &[[u8; 4]], indices: Vec<u32>) -> Result<StaticMesh, String> {
        let n = positions.len();
        if normals.len() != n || uvs.len() != n || !(colors.is_empty() || colors.len() == n) {
            return Err(format!("Static mesh: arrays differ in length (positions {n}, normals {}, UVs {}, vertex colors {}; colors may be empty)", normals.len(), uvs.len(), colors.len()));
        }
        if indices.len() % 3 != 0 {
            return Err(format!("Static mesh: {} indices, not a multiple of 3", indices.len()));
        }
        if let Some(k) = indices.iter().position(|i| *i as usize >= n) {
            return Err(format!("Static mesh: index {k} is {}, out of range ({n} vertices)", indices[k]));
        }
        let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        let mut vertices = vec![0u8; n * VERTEX_BYTES];
        let mut uv2 = vec![0u8; n * UV2_BYTES];
        for (k, out) in vertices.chunks_exact_mut(VERTEX_BYTES).enumerate() {
            let p = Vec3::from(positions[k]);
            if !p.is_finite() {
                return Err(format!("Static mesh: vertex {k} has a position that is not finite: {p:?}"));
            }
            (lo, hi) = (lo.min(p), hi.max(p));
            for j in 0..3 {
                out[j * 4..j * 4 + 4].copy_from_slice(&positions[k][j].to_le_bytes());
                out[12 + j * 2..14 + j * 2].copy_from_slice(&((normals[k][j].clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes());
            }
            out[20..24].copy_from_slice(&uvs[k][0].to_le_bytes());
            out[24..28].copy_from_slice(&uvs[k][1].to_le_bytes());
            out[28..32].copy_from_slice(&colors.get(k).copied().unwrap_or([255; 4]));
            uv2[k * UV2_BYTES..(k + 1) * UV2_BYTES].copy_from_slice(&out[20..28]);
        }
        if n == 0 {
            (lo, hi) = (Vec3::ZERO, Vec3::ZERO);
        }
        let base = indices.len();
        Ok(StaticMesh { flat: Flat { vertices, uv2, indices }.into(), held: None, own_uv2: false, count: n, base, lods: Vec::new(), bounds: (lo, hi) })
    }

    pub fn hold(held: Held) -> StaticMesh {
        let of = held.of.clone();
        let (base, mut at) = (held.count(0), held.count(0));
        let lods = (1..held.hi - held.lo).map(|k| {
            let count = held.count(k);
            at += count;
            LodLevel { first: (at - count) as u32, count: count as u32, error: of.errors[held.lo + k] }
        }).collect();
        StaticMesh { flat: OnceLock::new(), own_uv2: of.own_uv2, count: held.vertex_count(), base, lods, bounds: (of.bounds.0.into(), of.bounds.1.into()), held: Some(held) }
    }

    pub fn held(&self) -> Option<&Held> {
        self.held.as_ref()
    }

    fn flat(&self) -> &Flat {
        self.flat.get_or_init(|| {
            let h = self.held.as_ref().expect("没有现成的就一定有压过的");
            crate::fmesh::opened(h);
            h.flat()
        })
    }

    fn own(&mut self) -> &mut Flat {
        self.flat();
        self.held = None;
        self.flat.get_mut().expect("刚解开")
    }

    pub fn spread(&self) -> Option<[f64; 2]> {
        self.held.as_ref().filter(|h| h.lo == 0).map(|h| h.of.spread)
    }

    pub fn with_uv2(mut self, uv2: &[[f32; 2]]) -> Result<StaticMesh, String> {
        if uv2.len() != self.vertex_count() {
            return Err(format!("Static mesh: second UV set has {} entries, but there are {} vertices", uv2.len(), self.vertex_count()));
        }
        if let Some(k) = uv2.iter().position(|u| !u[0].is_finite() || !u[1].is_finite()) {
            return Err(format!("Static mesh: entry {k} of the second UV set is not finite"));
        }
        self.own().uv2 = uv2.iter().flat_map(|u| [u[0].to_le_bytes(), u[1].to_le_bytes()]).flatten().collect();
        self.own_uv2 = true;
        Ok(self)
    }

    pub fn uv2_bytes(&self) -> &[u8] {
        &self.flat().uv2
    }

    pub fn has_uv2(&self) -> bool {
        self.own_uv2
    }

    pub fn with_lods(mut self, levels: Vec<(Vec<u32>, f32)>) -> Result<StaticMesh, String> {
        let n = self.vertex_count();
        let mut worst = 0.0f32;
        for (k, (idx, err)) in levels.into_iter().enumerate() {
            if idx.is_empty() || idx.len() % 3 != 0 || idx.iter().any(|i| *i as usize >= n) {
                return Err(format!("Static mesh: the indices of reduced level {} are invalid ({} of them; must be a multiple of 3 and in range of {n} vertices)", k + 1, idx.len()));
            }
            worst = worst.max(err);
            let all = &mut self.own().indices;
            let first = all.len() as u32;
            all.extend_from_slice(&idx);
            self.lods.push(LodLevel { first, count: idx.len() as u32, error: worst });
        }
        Ok(self)
    }

    pub fn lod_levels(&self) -> &[LodLevel] {
        &self.lods
    }

    pub fn all_indices(&self) -> &[u32] {
        &self.flat().indices
    }

    pub fn vertex_bytes(&self) -> &[u8] {
        &self.flat().vertices
    }

    pub fn indices(&self) -> &[u32] {
        &self.flat().indices[..self.base]
    }

    pub fn index_count(&self) -> usize {
        self.base
    }

    pub fn vertex_count(&self) -> usize {
        self.count
    }

    pub fn position(&self, i: usize) -> Vec3 {
        let v = &self.flat().vertices[i * VERTEX_BYTES..i * VERTEX_BYTES + 12];
        let f = |j: usize| f32::from_le_bytes([v[j * 4], v[j * 4 + 1], v[j * 4 + 2], v[j * 4 + 3]]);
        Vec3::new(f(0), f(1), f(2))
    }

    pub fn bounds(&self) -> (Vec3, Vec3) {
        self.bounds
    }

    pub fn extra(&self, i: usize) -> i16 {
        let v = &self.flat().vertices[i * VERTEX_BYTES + 18..];
        i16::from_le_bytes([v[0], v[1]])
    }

    pub(crate) fn set_extra(&mut self, i: usize, x: i16) {
        self.own().vertices[i * VERTEX_BYTES + 18..i * VERTEX_BYTES + 20].copy_from_slice(&x.to_le_bytes());
    }

    pub fn bytes(&self) -> usize {
        self.flat.get().map_or(0, |f| f.vertices.len() + f.uv2.len() + f.indices.len() * 4) + self.held.as_ref().map_or(0, Held::bytes)
    }
}

#[derive(Clone)]
pub struct StaticPiece {
    pub mesh: Arc<StaticMesh>,
    pub material: u32,
}

#[derive(Clone)]
pub struct StaticProto {
    pub name: String,
    pub pieces: Vec<StaticPiece>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub proto: u32,
    pub xf: [[f32; 4]; 3],
    pub color: [u8; 4],
}

impl Placed {
    pub fn det(&self) -> f32 {
        let [a, b, c] = self.xf;
        a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])
    }

    pub fn apply(&self, p: Vec3) -> Vec3 {
        let r = |k: usize| self.xf[k][0] * p.x + self.xf[k][1] * p.y + self.xf[k][2] * p.z + self.xf[k][3];
        Vec3::new(r(0), r(1), r(2))
    }
}

pub struct Scenery {
    pub protos: Vec<StaticProto>,
    pub placed: Vec<Placed>,
    pub textures: Vec<Option<Arc<StaticTexture>>>,
}

impl Scenery {
    pub(crate) fn check(&self, materials: usize) -> Result<(), String> {
        if self.textures.len() != materials {
            return Err(format!("Scene block: {} textures but {materials} materials (same length needed, None for a material without texture)", self.textures.len()));
        }
        for (i, p) in self.protos.iter().enumerate() {
            if let Some(piece) = p.pieces.iter().find(|x| x.material as usize >= materials) {
                return Err(format!("Scene block: prototype {i} ({}) uses material {}, but there are only {materials}", p.name, piece.material));
            }
        }
        for (k, p) in self.placed.iter().enumerate() {
            if p.proto as usize >= self.protos.len() {
                return Err(format!("Scene block: instance {k} uses prototype {}, but there are only {}", p.proto, self.protos.len()));
            }
            let det = p.det();
            if !p.xf.iter().flatten().all(|x| x.is_finite()) || det.is_nan() || det <= 0.0 {
                return Err(format!("Scene block: instance {k} (prototype {}) has an unusable matrix: determinant {det} (must be finite and positive; mirrored placement is not supported, use a mirrored mesh instead)", self.protos[p.proto as usize].name));
            }
        }
        Ok(())
    }

    pub fn bounds(&self) -> (Vec3, Vec3) {
        let empty = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        let boxes: Vec<(Vec3, Vec3)> = self.protos.iter().map(|p| p.pieces.iter().filter(|x| x.mesh.vertex_count() > 0).map(|x| x.mesh.bounds()).fold(empty, |a, b| (a.0.min(b.0), a.1.max(b.1)))).collect();
        let (mut lo, mut hi) = empty;
        for p in &self.placed {
            let b = boxes[p.proto as usize];
            if b.0.x > b.1.x {
                continue;
            }
            for c in 0..8 {
                let v = p.apply(Vec3::new(if c & 1 == 0 { b.0.x } else { b.1.x }, if c & 2 == 0 { b.0.y } else { b.1.y }, if c & 4 == 0 { b.0.z } else { b.1.z }));
                (lo, hi) = (lo.min(v), hi.max(v));
            }
        }
        if lo.x > hi.x { (Vec3::ZERO, Vec3::ZERO) } else { (lo, hi) }
    }

    pub fn counts(&self) -> Vec<u32> {
        let mut n = vec![0u32; self.protos.len()];
        self.placed.iter().for_each(|p| n[p.proto as usize] += 1);
        n
    }

    pub fn triangle_count(&self) -> usize {
        let n = self.counts();
        self.protos.iter().zip(n).map(|(p, n)| p.pieces.iter().map(|x| x.mesh.index_count() / 3).sum::<usize>() * n as usize).sum()
    }

    pub fn unique(&self) -> (usize, usize, usize) {
        let mut seen = std::collections::HashSet::new();
        let (mut verts, mut bytes) = (0, 0);
        for m in self.protos.iter().flat_map(|p| p.pieces.iter().map(|x| &x.mesh)) {
            if seen.insert(Arc::as_ptr(m)) {
                verts += m.vertex_count();
                bytes += m.bytes();
            }
        }
        (seen.len(), verts, bytes)
    }
}
