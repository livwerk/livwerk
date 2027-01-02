use crate::anim::Pose;
use crate::lod_cache::Got;
use crate::model::{Material, MeshPart, Model};
use crate::scenery::{Placed, Scenery, StaticMesh, StaticPiece, StaticProto, StaticTexture};
use glam::Mat4;
use std::borrow::Cow;
use std::sync::{Arc, Mutex};

fn copy(x: &Material) -> Material {
    Material { name: x.name.clone(), base_color: x.base_color, base_image: x.base_image, double_sided: x.double_sided, alpha_mode: x.alpha_mode.clone() }
}

#[derive(Clone, Debug, Default)]
pub struct LodStats {
    pub ms: f64,
    pub from_disk: u32,
    pub computed: u32,
    pub capped: Vec<(String, u32, u32, f32)>,
    pub embedded: u32,
}

pub fn pick_level(tris: usize, levels: &[usize], want: usize) -> usize {
    let w = want.max(1) as f64;
    let far = |n: usize| {
        let r = n.max(1) as f64 / w;
        if r >= 1.0 { r } else { 1.0 / r }
    };
    let mut best = (0, far(tris));
    for (k, n) in levels.iter().enumerate() {
        if far(*n) < best.1 {
            best = (k + 1, far(*n));
        }
    }
    best.0
}

#[allow(clippy::type_complexity)]
#[allow(clippy::type_complexity)]
fn compact(p: &[[f32; 3]], n: &[[f32; 3]], uv: &[[f32; 2]], uv2: &[[f32; 2]], col: &[[u8; 4]], levels: &[(Vec<u32>, f32)], pick: usize) -> (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<[f32; 2]>, Vec<[u8; 4]>, Vec<u32>, Vec<(Vec<u32>, f32)>, Vec<u32>) {
    let mut map = vec![u32::MAX; p.len()];
    let mut keep: Vec<u32> = Vec::new();
    let mut re = |idx: &[u32]| -> Vec<u32> {
        idx.iter()
            .map(|&i| {
                if map[i as usize] == u32::MAX {
                    map[i as usize] = keep.len() as u32;
                    keep.push(i);
                }
                map[i as usize]
            })
            .collect()
    };
    let top = re(&levels[pick - 1].0);
    let rest: Vec<(Vec<u32>, f32)> = levels[pick..].iter().map(|(idx, e)| (re(idx), *e)).collect();
    let take = |k: &[u32]| (k.iter().map(|&i| p[i as usize]).collect(), k.iter().map(|&i| n[i as usize]).collect(), k.iter().map(|&i| uv[i as usize]).collect());
    let (pp, nn, uu) = take(&keep);
    let cc = if col.is_empty() { Vec::new() } else { keep.iter().map(|&i| col[i as usize]).collect() };
    let u2 = if uv2.is_empty() { Vec::new() } else { keep.iter().map(|&i| uv2[i as usize]).collect() };
    (pp, nn, uu, u2, cc, top, rest, keep)
}

fn decode_used(m: &Model) -> Result<Vec<Option<Arc<StaticTexture>>>, String> {
    let mut used: Vec<usize> = m.materials.iter().filter_map(|x| usize::try_from(x.base_image).ok()).chain(m.maps.iter().take(m.materials.len()).flatten().map(|x| x.1)).filter(|i| *i < m.images.len()).collect();
    used.sort_unstable();
    used.dedup();
    let one = |i: usize| crate::shared::texture(&m.images[i].name, &m.images[i].bytes).map_err(|e| format!("Texture {}: {e} (textures of a static scene block must be PNG, JPG or KTX2)", m.images[i].name));
    let mut out = vec![None; m.images.len()];
    for (i, t) in crate::crew::spread(&used, one) {
        out[i] = Some(t?);
    }
    Ok(out)
}

#[allow(clippy::type_complexity)]
fn sides(p: &MeshPart) -> (Cow<'_, [[f32; 3]]>, Cow<'_, [[f32; 2]]>) {
    let n = p.positions.len();
    let normals = if p.normals.len() == n { Cow::Borrowed(&p.normals[..]) } else { Cow::Owned(vec![[0.0, 1.0, 0.0]; n]) };
    let uvs = if p.uvs.len() == n { Cow::Borrowed(&p.uvs[..]) } else { Cow::Owned(vec![[0.0, 0.0]; n]) };
    (normals, uvs)
}

pub fn base(m: &Model, lod: bool, cache: Option<&std::path::Path>, now: fn() -> f64) -> Result<(Model, LodStats), String> {
    base_capped(m, lod, None, CAP_ERR, cache, now)
}

pub const CAP_ERR: f32 = 0.003;

pub fn base_capped(m: &Model, lod: bool, cap: Option<u32>, err: f32, cache: Option<&std::path::Path>, now: fn() -> f64) -> Result<(Model, LodStats), String> {
    base_leveled(m, lod, false, cap, err, cache, now)
}

pub fn base_leveled(m: &Model, make: bool, given: bool, cap: Option<u32>, err: f32, cache: Option<&std::path::Path>, now: fn() -> f64) -> Result<(Model, LodStats), String> {
    let mut stats = LodStats::default();
    let total: usize = m.parts.iter().map(|p| p.indices.len() / 3).sum();
    if m.scenery.is_some() {
        return Err("This asset already is a static scene block".to_string());
    }
    let decoded = decode_used(m)?;
    let tex = |i: usize| -> Result<Arc<StaticTexture>, String> { decoded.get(i).cloned().flatten().ok_or_else(|| format!("A material uses image {i}, but the asset has only {}", m.images.len())) };
    let (mut textures, mut maps) = (Vec::new(), Vec::new());
    for (k, mat) in m.materials.iter().enumerate() {
        textures.push(if mat.base_image >= 0 { Some(tex(mat.base_image as usize)?) } else { None });
        let mut own = Vec::new();
        for (name, i) in m.maps.get(k).map_or(&[][..], |l| l.as_slice()) {
            own.push((name.clone(), tex(*i)?));
        }
        maps.push(own);
    }
    let mut materials: Vec<Material> = m.materials.iter().map(copy).collect();
    let world = Pose::rest(m).world;
    let (mut protos, mut placed) = (Vec::new(), Vec::new());
    let list: Vec<(usize, &MeshPart)> = m.parts.iter().enumerate().filter(|(_, p)| !p.indices.is_empty() && !p.name.starts_with(crate::gltf_splat::HOST)).collect();
    let want_of = |p: &MeshPart| {
        let tris = p.indices.len() / 3;
        cap.map(|c| ((c as u64 * tris as u64) / total.max(1) as u64).max(1) as usize).filter(|w| tris > *w)
    };
    let own_of = |pi: usize| m.lods.get(pi).filter(|l| !l.is_empty());
    let t0 = now();
    let found = crate::crew::ordered(list.len(), |k| {
        let (pi, p) = list[k];
        if own_of(pi).is_some() || !(make || want_of(p).is_some()) {
            return None;
        }
        let (normals, uvs) = sides(p);
        Some(crate::lod_cache::peek(cache, &p.positions, &normals, &uvs, &p.indices))
    });
    let mut chains = Vec::with_capacity(list.len());
    for (got, (_, p)) in found.into_iter().zip(&list) {
        let big = (p.indices.len() / 3 >= crate::lod::MIN_TRIANGLES) as u32;
        chains.push(Mutex::new(match got {
            None => Vec::new(),
            Some(Got::Hit(levels)) => {
                stats.from_disk += big;
                levels
            }
            Some(Got::Miss(key)) => {
                stats.computed += big;
                let (normals, uvs) = sides(p);
                crate::lod_cache::make(cache, key, &p.positions, &normals, &uvs, &p.indices)
            }
        }));
    }
    stats.ms = now() - t0;
    let meshes = crate::crew::ordered(list.len(), |k| -> Result<(StaticMesh, Option<(String, u32, u32, f32)>), String> {
        let (pi, p) = list[k];
        let (n, tris, want, own) = (p.positions.len(), p.indices.len() / 3, want_of(p), own_of(pi));
        let (normals, uvs) = sides(p);
        let lod = make || (given && own.is_some());
        let levels = match own.filter(|_| lod || want.is_some()) {
            Some(l) => l.clone(),
            None => std::mem::take(&mut *chains[k].lock().unwrap()),
        };
        let counts: Vec<usize> = levels.iter().map(|l| l.0.len() / 3).collect();
        let diag = {
            let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
            for q in &p.positions {
                (0..3).for_each(|i| (lo[i], hi[i]) = (lo[i].min(q[i]), hi[i].max(q[i])));
            }
            (0..3).map(|i| (hi[i] - lo[i]).max(0.0)).map(|d| d * d).sum::<f32>().sqrt()
        };
        let ok = levels.iter().take_while(|l| l.1 <= err * diag).count();
        let pick = want.map_or(0, |w| pick_level(tris, &counts[..ok], w));
        let uv2: &[[f32; 2]] = m.uv2.get(pi).filter(|u| u.len() == n).map_or(&[], |u| &u[..]);
        let with2 = |sm: StaticMesh, u: &[[f32; 2]]| if u.is_empty() { Ok(sm) } else { sm.with_uv2(u) };
        let bend: &[u16] = m.extras.bend.get(pi).filter(|b| b.len() == n).map_or(&[], |b| &b[..]);
        let bad = |e: String| format!("Mesh {}: {e}", p.name);
        if pick > 0 {
            let (pp, nn, uu, u2, cc, top, rest, keep) = compact(&p.positions, &normals, &uvs, uv2, &p.colors, &levels, pick);
            let sm = StaticMesh::new(&pp, &nn, &uu, &cc, top).and_then(|sm| with2(sm, &u2)).map_err(bad)?;
            let sm = if bend.is_empty() { sm } else { sm.with_bend(&keep.iter().map(|&i| bend[i as usize]).collect::<Vec<_>>()) };
            let sm = if lod { sm.with_lods(rest).map_err(bad)? } else { sm };
            return Ok((sm, Some((p.name.clone(), tris as u32, counts[pick - 1] as u32, levels[pick - 1].1))));
        }
        let sm = StaticMesh::new(&p.positions, &normals, &uvs, &p.colors, p.indices.clone()).and_then(|sm| with2(sm, uv2)).map_err(bad)?.with_bend(bend);
        Ok((if lod { sm.with_lods(levels).map_err(bad)? } else { sm }, None))
    });
    for ((pi, p), made) in list.into_iter().zip(meshes) {
        stats.embedded += own_of(pi).is_some_and(|_| make || given || want_of(p).is_some()) as u32;
        let (mesh, capped) = made?;
        stats.capped.extend(capped);
        let material = if p.material >= 0 && (p.material as usize) < materials.len() {
            p.material as u32
        } else {
            materials.push(Material { name: format!("{}.plain", p.name), base_color: [0.8, 0.8, 0.8, 1.0], ..Default::default() });
            textures.push(None);
            maps.push(Vec::new());
            materials.len() as u32 - 1
        };
        let x = world.get(p.node).copied().unwrap_or(Mat4::IDENTITY).transpose().to_cols_array_2d();
        let copies = m.extras.inst.get(pi).map_or(&[][..], |l| l.as_slice());
        if copies.is_empty() {
            placed.push(Placed { proto: protos.len() as u32, xf: [x[0], x[1], x[2]], color: [255; 4] });
        }
        for c in copies {
            let x = (world.get(p.node).copied().unwrap_or(Mat4::IDENTITY) * *c).transpose().to_cols_array_2d();
            placed.push(Placed { proto: protos.len() as u32, xf: [x[0], x[1], x[2]], color: [255; 4] });
        }
        protos.push(StaticProto { name: p.name.clone(), pieces: vec![StaticPiece { mesh: Arc::new(mesh), material }] });
    }
    if protos.is_empty() {
        return Err("The asset has no mesh".to_string());
    }
    let mut out = Model::scenery(materials, Scenery { protos, placed, textures })?;
    out.scenery_maps = maps;
    (out.mat_params, out.notes) = (m.mat_params.clone(), m.notes.clone());
    Ok((out, stats))
}

pub fn cut_masks(m: &mut Model, cut: f32) {
    if m.mat_params.len() < m.materials.len() {
        m.mat_params.resize(m.materials.len(), Vec::new());
    }
    for (mat, params) in m.materials.iter().zip(m.mat_params.iter_mut()) {
        if mat.alpha_mode != "MASK" {
            continue;
        }
        for k in ["hair.cut", "shadow.cut", "cut.alpha"] {
            if !params.iter().any(|p| p.0 == k) {
                params.push((k.to_string(), vec![cut]));
            }
        }
    }
}

pub fn place(base: &Model, places: &[Mat4]) -> Result<Model, String> {
    place_colored(base, places, &[])
}

pub fn place_colored(base: &Model, places: &[Mat4], colors: &[[u8; 4]]) -> Result<Model, String> {
    let s = base.scenery.as_ref().ok_or("place needs a static scene block made by base")?;
    if places.is_empty() {
        return Err("No placements given (at least one)".to_string());
    }
    let mut placed = Vec::with_capacity(places.len() * s.placed.len());
    for (k, at) in places.iter().enumerate() {
        if !at.is_finite() || at.determinant() <= 0.0 {
            return Err(format!("Placement {k} has an unusable matrix (determinant {}; must be finite and positive: mirroring is not supported)", at.determinant()));
        }
        for p in &s.placed {
            let own = Mat4::from_cols_array_2d(&[p.xf[0], p.xf[1], p.xf[2], [0.0, 0.0, 0.0, 1.0]]).transpose();
            let x = (*at * own).transpose().to_cols_array_2d();
            let color = match colors.get(k) {
                Some(c) if *c != [255; 4] => std::array::from_fn(|i| ((p.color[i] as u32 * c[i] as u32 + 127) / 255) as u8),
                _ => p.color,
            };
            placed.push(Placed { proto: p.proto, xf: [x[0], x[1], x[2]], color });
        }
    }
    let mut out = Model::scenery(base.materials.iter().map(copy).collect(), Scenery { protos: s.protos.clone(), placed, textures: s.textures.clone() })?;
    (out.scenery_maps, out.mat_params, out.notes) = (base.scenery_maps.clone(), base.mat_params.clone(), base.notes.clone());
    Ok(out)
}

pub fn to_scenery(m: &Model, place_at: Mat4) -> Result<Model, String> {
    place(&base(m, false, None, || 0.0)?.0, &[place_at])
}
