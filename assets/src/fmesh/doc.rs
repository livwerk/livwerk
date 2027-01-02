use super::frame::{Directory, Entry, Frame, MAJOR, MINOR, Section, write};
use super::packed::{Chunk, FINE, HEAD, Packed, RAW, SHORT, Span, WIDE, head, offsets};
use super::wire::{R, W};
use super::{Bad, streams};
use crate::extras::{AssetLight, LightKind};
use crate::model::Material;
use crate::scenery::Placed;
use glam::Mat4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct From {
    pub tex: u32,
    pub same: bool,
    pub warp: [f32; 6],
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mix {
    pub nums: [f32; 3],
    pub from: [Option<From>; 3],
}

#[derive(Clone, Debug, Default)]
pub struct TexRef {
    pub name: String,
    pub file: String,
    pub ext: String,
    pub id: [u64; 2],
    pub sum: u64,
    pub len: u64,
    pub size: [u32; 2],
    pub mix: Option<Mix>,
}

#[derive(Clone, Default)]
pub struct MatRow {
    pub material: Material,
    pub maps: Vec<(String, u32)>,
    pub params: Vec<(String, Vec<f32>)>,
}

#[derive(Clone, Default)]
pub struct Doc {
    pub source: Vec<(String, String)>,
    pub texs: Vec<TexRef>,
    pub mats: Vec<MatRow>,
    pub notes: Vec<String>,
    pub protos: Vec<(String, Vec<[u32; 2]>)>,
    pub placed: Vec<Placed>,
    pub lights: Vec<AssetLight>,
    pub meshes: Vec<Packed>,
    pub more: Vec<Section>,
}

const LEVELS: usize = 16;
const SWELL: usize = 400;

fn textures(doc: &Doc) -> Vec<u8> {
    let mut w = W::default();
    w.u32(doc.texs.len() as u32);
    for t in &doc.texs {
        [&t.name, &t.file, &t.ext].iter().for_each(|s| w.str(s));
        [t.id[0], t.id[1], t.sum, t.len].iter().for_each(|x| w.u64(*x));
        t.size.iter().for_each(|x| w.u32(*x));
        w.u8(t.mix.is_some() as u8);
        if let Some(m) = &t.mix {
            w.f32s(&m.nums);
            for f in &m.from {
                w.u32(f.map_or(u32::MAX, |f| f.tex));
                w.u8(f.is_some_and(|f| f.same) as u8);
                w.f32s(&f.map_or([0.0; 6], |f| f.warp));
            }
        }
    }
    w.0
}

fn textures_in(b: &[u8]) -> Result<Vec<TexRef>, Bad> {
    let mut r = R::new(b);
    let mut at = 0u32;
    let out = r.many(53, |r| {
        let (name, file, ext) = (r.str()?, r.str()?, r.str()?);
        let (id, sum, len, size) = ([r.u64()?, r.u64()?], r.u64()?, r.u64()?, [r.u32()?, r.u32()?]);
        let mix = if r.u8()? == 1 {
            let (nums, mut from) = (r.reals()?, [None; 3]);
            for f in &mut from {
                let (tex, same, warp) = (r.u32()?, r.u8()? == 1, r.reals()?);
                if tex != u32::MAX && tex >= at {
                    return Err(Bad::broken("a combined texture uses one listed after it"));
                }
                *f = (tex != u32::MAX).then_some(From { tex, same, warp });
            }
            Some(Mix { nums, from })
        } else {
            None
        };
        if size.iter().any(|x| *x == 0 || *x > 32_768) || !ext.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Err(Bad::broken("a texture has an invalid size or extension"));
        }
        at += 1;
        Ok(TexRef { name, file, ext, id, sum, len, size, mix })
    })?;
    r.end()?;
    Ok(out)
}

fn materials(doc: &Doc) -> Vec<u8> {
    let mut w = W::default();
    w.u32(doc.mats.len() as u32);
    for m in &doc.mats {
        w.str(&m.material.name);
        w.f32s(&m.material.base_color);
        w.u32(m.material.base_image as u32);
        w.u8(m.material.double_sided as u8);
        w.str(&m.material.alpha_mode);
        w.u32(m.maps.len() as u32);
        m.maps.iter().for_each(|(k, t)| (w.str(k), w.u32(*t)).1);
        w.u32(m.params.len() as u32);
        for (k, v) in &m.params {
            w.str(k);
            w.u32(v.len() as u32);
            w.f32s(v);
        }
    }
    w.u32(doc.notes.len() as u32);
    doc.notes.iter().for_each(|n| w.str(n));
    w.0
}

fn materials_in(b: &[u8], texs: usize) -> Result<(Vec<MatRow>, Vec<String>), Bad> {
    let mut r = R::new(b);
    let known = |t: u32| if (t as usize) < texs { Ok(t) } else { Err(Bad::broken("a material uses a texture that does not exist")) };
    let mats = r.many(37, |r| {
        let (name, base_color, base, double_sided, alpha_mode) = (r.str()?, r.reals()?, r.u32()?, r.u8()? != 0, r.str()?);
        if base != u32::MAX {
            known(base)?;
        }
        let maps = r.many(8, |r| Ok((r.str()?, known(r.u32()?)?)))?;
        let params = r.many(8, |r| Ok((r.str()?, r.many(4, R::f32)?)))?;
        Ok(MatRow { material: Material { name, base_color, base_image: base as i32, double_sided, alpha_mode }, maps, params })
    })?;
    let notes = r.many(4, R::str)?;
    r.end()?;
    Ok((mats, notes))
}

fn scene(doc: &Doc) -> Vec<u8> {
    let mut w = W::default();
    w.u32(doc.protos.len() as u32);
    for (name, pieces) in &doc.protos {
        w.str(name);
        w.u32(pieces.len() as u32);
        pieces.iter().flatten().for_each(|x| w.u32(*x));
    }
    w.u32(doc.placed.len() as u32);
    for p in &doc.placed {
        w.u32(p.proto);
        p.xf.iter().for_each(|r| w.f32s(r));
        w.0.extend_from_slice(&p.color);
    }
    w.u32(doc.lights.len() as u32);
    for l in &doc.lights {
        w.str(&l.name);
        w.u8(match l.kind { LightKind::Sun => 0, LightKind::Point => 1, LightKind::Spot => 2 });
        w.f32s(&l.local.to_cols_array());
        w.f32s(&l.color);
        w.f32s(&[l.intensity, l.range.unwrap_or(-1.0), l.cone]);
    }
    w.0
}

fn scene_in(b: &[u8], doc: &mut Doc) -> Result<(), Bad> {
    let mut r = R::new(b);
    let (meshes, mats) = (doc.meshes.len() as u32, doc.mats.len() as u32);
    doc.protos = r.many(8, |r| {
        Ok((r.str()?, r.many(8, |r| {
            let p = [r.u32()?, r.u32()?];
            if p[0] < meshes && p[1] < mats { Ok(p) } else { Err(Bad::broken("a prototype uses a mesh or material that does not exist")) }
        })?))
    })?;
    let protos = doc.protos.len() as u32;
    doc.placed = r.many(56, |r| {
        let proto = r.u32()?;
        let xf = [r.reals()?, r.reals()?, r.reals()?];
        if proto >= protos {
            return Err(Bad::broken("a placement uses a prototype that does not exist"));
        }
        Ok(Placed { proto, xf, color: r.take(4)?.try_into().unwrap() })
    })?;
    doc.lights = r.many(93, |r| {
        let (name, kind, local, color, [intensity, range, cone]) = (r.str()?, r.u8()?, Mat4::from_cols_array(&r.reals()?), r.reals()?, r.reals()?);
        let kind = match kind { 0 => LightKind::Sun, 1 => LightKind::Point, 2 => LightKind::Spot, _ => return Err(Bad::broken("unknown kind of light")) };
        Ok(AssetLight { name, node: usize::MAX, local, kind, color, intensity, range: Some(range).filter(|x| *x >= 0.0), cone })
    })?;
    r.end()
}

fn meshes(doc: &Doc) -> Vec<u8> {
    let mut w = W::default();
    w.u32(doc.meshes.len() as u32);
    for m in &doc.meshes {
        w.u8(m.own_uv2 as u8 | (m.made as u8) << 1);
        w.f32s(&m.bounds.0);
        w.f32s(&m.bounds.1);
        m.spread.iter().for_each(|x| w.f64(*x));
        w.u32(m.errors.len() as u32);
        w.f32s(&m.errors);
        w.u32(m.chunks.len() as u32);
        for c in &m.chunks {
            w.u8(c.kind);
            w.u32(c.n as u32);
            w.f32s(&c.grid);
            w.f32s(&c.ball);
            c.levels.iter().for_each(|l| (w.u32(l.count), w.u32(l.verts)).1);
        }
    }
    w.0
}

fn meshes_in(b: &[u8], file: usize) -> Result<Vec<Packed>, Bad> {
    let mut r = R::new(b);
    let mut room = file.saturating_mul(SWELL).clamp(64 << 20, 3 << 30);
    let out = r.many(49, |r| {
        let (flags, lo, hi, spread) = (r.u8()?, r.reals()?, r.reals()?, [r.f64()?, r.f64()?]);
        let errors = r.many(4, R::real)?;
        if errors.is_empty() || errors.len() > LEVELS || spread.iter().any(|x| !x.is_finite()) || (0..3).any(|k| lo[k] > hi[k]) {
            return Err(Bad::broken("a mesh has an invalid number of levels or range"));
        }
        let own_uv2 = flags & 1 != 0;
        let chunks = r.many(69 + errors.len() * 8, |r| {
            let (kind, n, grid, ball) = (r.u8()?, r.u32()? as usize, r.reals::<12>()?, r.reals()?);
            let mut first = 0u32;
            let mut levels = Vec::with_capacity(errors.len());
            for k in 0..errors.len() {
                let (count, verts) = (r.u32()?, r.u32()?);
                let shrinks = levels.last().is_none_or(|l: &Span| verts <= l.verts);
                if count % 3 != 0 || verts as usize > n || !shrinks || k == 0 && verts as usize != n || count > 0 && verts == 0 {
                    return Err(Bad::broken("a chunk has invalid levels"));
                }
                levels.push(Span { first, count, verts });
                first = first.checked_add(count).ok_or_else(|| Bad::broken("too many indices"))?;
            }
            let fits = (kind == RAW) == (grid[3] == 0.0) && grid[3] >= 0.0 && (kind == FINE) == (grid[6] > 0.0 && grid[7] > 0.0) && (kind == FINE || grid[6] == 0.0) && grid[8] == own_uv2 as u8 as f32;
            if ![RAW, FINE, WIDE].contains(&kind) || n == 0 || n > SHORT || !fits {
                return Err(Bad::broken("a chunk has an invalid layout"));
            }
            room = room.checked_sub(offsets(kind, n, own_uv2)[6]).and_then(|left| left.checked_sub((first as usize).checked_mul(2)?))
                .ok_or_else(|| Bad::broken("unreasonably large after decompression"))?;
            Ok(Chunk { kind, grid, ball, levels, n, ..Default::default() })
        })?;
        Ok(Packed { chunks, errors, own_uv2, made: flags & 2 != 0, bounds: (lo, hi), spread })
    })?;
    r.end()?;
    Ok(out)
}

impl Doc {
    pub fn bytes(&self) -> Vec<u8> {
        let mut list = Vec::new();
        let mut w = W::default();
        w.u32(self.source.len() as u32);
        self.source.iter().for_each(|(k, v)| (w.str(k), w.str(v)).1);
        list.push(Section::new(b"SRCE", false, w.0));
        list.push(Section::new(b"TEXS", true, textures(self)));
        list.push(Section::new(b"MATS", true, materials(self)));
        list.push(Section::new(b"SCEN", true, scene(self)));
        list.push(Section::new(b"MESH", true, meshes(self)));
        streams::write(&self.meshes, &mut list);
        list.extend(self.more.iter().cloned());
        write(MAJOR, MINOR, &list)
    }

    fn tables<B: AsRef<[u8]>>(list: &[Entry], file: usize, mut fetch: impl FnMut(&Entry) -> Result<B, Bad>) -> Result<Doc, Bad> {
        let mut need = |tag: &[u8; 4]| {
            let e = list.iter().find(|e| e.tag == *tag)
                .ok_or_else(|| Bad::broken(format!("section {} is missing", String::from_utf8_lossy(tag))))?;
            let data = fetch(e)?;
            e.check(data.as_ref())?;
            Ok::<B, Bad>(data)
        };
        let mut doc = Doc::default();
        if list.iter().any(|e| e.tag == *b"SRCE") {
            doc.source = source_in(need(b"SRCE")?.as_ref())?;
        }
        doc.texs = textures_in(need(b"TEXS")?.as_ref())?;
        doc.meshes = meshes_in(need(b"MESH")?.as_ref(), file)?;
        (doc.mats, doc.notes) = materials_in(need(b"MATS")?.as_ref(), doc.texs.len())?;
        scene_in(need(b"SCEN")?.as_ref(), &mut doc)?;
        Ok(doc)
    }

    pub fn read(b: &[u8]) -> Result<Doc, Bad> {
        let f = Frame::open(b)?;
        let known = streams::known();
        f.know(&known)?;
        let mut doc = Self::tables(&f.list, f.whole.len(), |e| f.range(e))?;
        for m in &mut doc.meshes {
            for c in &mut m.chunks {
                c.vertex = vec![0; offsets(c.kind, c.n, m.own_uv2)[6]];
                c.vertex[..HEAD].copy_from_slice(&head(&c.grid));
            }
        }
        streams::read(&f, &mut doc.meshes)?;
        for e in f.list.iter().filter(|e| !known.iter().any(|(t, v)| **t == e.tag && e.version <= *v)) {
            doc.more.push(Section { tag: e.tag, version: e.version, must: e.must, covered: e.covered, data: f.body(e)?.to_vec() });
        }
        Ok(doc)
    }
}

pub struct Manifest {
    pub major: u32,
    pub minor: u32,
    pub bytes: usize,
    pub source: Vec<(String, String)>,
    pub texs: Vec<TexRef>,
    pub mats: Vec<MatRow>,
    pub notes: Vec<String>,
    pub protos: Vec<(String, Vec<[u32; 2]>)>,
    pub placed: Vec<Placed>,
    pub lights: Vec<AssetLight>,
    pub meshes: Vec<MeshInfo>,
}

pub struct MeshInfo {
    pub bounds: ([f32; 3], [f32; 3]),
    pub own_uv2: bool,
    pub made: bool,
    pub chunks: usize,
    pub levels: Vec<LevelInfo>,
}

pub struct LevelInfo {
    pub error: f32,
    pub vertices: usize,
    pub triangles: usize,
}

impl Manifest {
    pub fn read(b: &[u8]) -> Result<Self, Bad> {
        let f = Frame::open(b)?;
        f.know(&streams::known())?;
        let doc = Doc::tables(&f.list, f.whole.len(), |e| f.range(e))?;
        Ok(Self::from_doc(f.major, f.minor, f.whole.len(), doc))
    }

    pub fn read_seek(input: &mut (impl std::io::Read + std::io::Seek)) -> Result<Self, Bad> {
        let dir = Directory::seek(input)?;
        Directory::know(&dir.list, &streams::known())?;
        let doc = Doc::tables(&dir.list, dir.len, Directory::metadata(input))?;
        Ok(Self::from_doc(dir.major, dir.minor, dir.len, doc))
    }

    fn from_doc(major: u32, minor: u32, bytes: usize, doc: Doc) -> Self {
        let Doc { source, texs, mats, notes, protos, placed, lights, meshes, .. } = doc;
        let meshes = meshes.into_iter().map(|m| {
            let levels = m.errors.iter().enumerate().map(|(k, &error)| LevelInfo {
                error,
                vertices: m.chunks.iter().map(|c| c.levels[k].verts as usize).sum(),
                triangles: m.chunks.iter().map(|c| (c.levels[k].count / 3) as usize).sum(),
            }).collect();
            MeshInfo { bounds: m.bounds, own_uv2: m.own_uv2, made: m.made, chunks: m.chunks.len(), levels }
        }).collect();
        Self { major, minor, bytes, source, texs, mats, notes, protos, placed, lights, meshes }
    }
}

pub fn source(f: &Frame) -> Result<Vec<(String, String)>, Bad> {
    let Some(b) = f.find(b"SRCE")? else { return Ok(Vec::new()) };
    source_in(b)
}

fn source_in(b: &[u8]) -> Result<Vec<(String, String)>, Bad> {
    R::new(b).many(8, |r| Ok((r.str()?, r.str()?)))
}
