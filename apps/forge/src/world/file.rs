use super::build::{Built, Kinds};
use super::kind::Kind;
use crate::digest::{Hash, Sink};
use crate::glb_inst::Quant;
use crate::glb_out::{Out, Save, place, prims};
use crate::glb_scene::fx;
use crate::glb_pic::Pic;
use crate::stage::{Stage, Tex};
use engine_api::{ApiError, Value, json};
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const MESHOPT: &str = "EXT_meshopt_compression";
const SMALL: u32 = 128;
const INST: &str = "EXT_mesh_gpu_instancing";

pub struct Chunk {
    views: Vec<Value>,
    accs: Vec<Value>,
    ps: Vec<Value>,
    mats: Vec<String>,
    pub file: String,
    pub tris: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shared {
    pub bytes: usize,
    pub gpu: usize,
    pub small: Option<String>,
}

pub struct Store {
    pub dir: PathBuf,
    pub pic: Pic,
    pub files: Mutex<BTreeMap<String, Shared>>,
    chunks: Mutex<BTreeMap<(u128, usize), Arc<Chunk>>>,
    texs: Mutex<BTreeMap<String, (String, Option<&'static str>, &'static str)>>,
}

fn name_of(b: &[u8]) -> String {
    let mut h = Hash::default();
    h.bytes(b);
    format!("{:024x}", h.end() >> 32)
}

pub fn quant(k: &Kind) -> Quant {
    let (lo, hi) = k.lods.iter().map(|l| &l.mesh).chain(k.moves.iter().map(|m| &m.mesh)).map(Mesh::bounds).reduce(|a, b| (vmin(a.0, b.0), vmax(a.1, b.1))).unwrap_or_default();
    let e = sub(hi, lo);
    Quant { c: mul(add(lo, hi), 0.5), s: (e[0].max(e[1]).max(e[2]) * 0.5).max(1e-6) }
}

fn fallback(views: &mut [Value], spare: &mut usize) {
    for v in views.iter_mut().filter(|v| v["buffer"] == 1) {
        v["byteOffset"] = json!(*spare);
        *spare += (v["byteLength"].as_u64().unwrap_or(0) as usize).next_multiple_of(4);
    }
}

fn finish(doc: Value, bin: &[u8]) -> Vec<u8> {
    let mut text = doc.to_string().into_bytes();
    text.resize(text.len().next_multiple_of(4), b' ');
    let len = bin.len().next_multiple_of(4);
    let mut out = Vec::with_capacity(28 + text.len() + len);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&((28 + text.len() + len) as u32).to_le_bytes());
    out.extend_from_slice(&(text.len() as u32).to_le_bytes());
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(&text);
    out.extend_from_slice(&(len as u32).to_le_bytes());
    out.extend_from_slice(b"BIN\0");
    out.extend_from_slice(bin);
    out.resize(28 + text.len() + len, 0);
    out
}

fn merge(all: &mut Value, own: &Value, kind: &str, first: usize) {
    fn walk(v: &mut Value, key: &str, kind: &str, first: usize) {
        match v {
            Value::Object(m) => m.iter_mut().for_each(|(k, x)| walk(x, k, kind, first)),
            Value::Array(l) if key == "nodes" => l.iter_mut().for_each(|x| *x = json!(x.as_u64().unwrap_or(0) as usize + first)),
            Value::Array(l) => l.iter_mut().for_each(|x| walk(x, if key == "open" { "joint" } else { "" }, kind, first)),
            Value::String(s) if ["name", "joint", "state"].contains(&key) => *s = format!("{kind}/{s}"),
            _ => {}
        }
    }
    let mut own = own.clone();
    walk(&mut own, "", kind, first);
    if all.is_null() {
        *all = own;
        return;
    }
    for k in ["joints", "controls", "states"] {
        if let (Some(a), Some(b)) = (all[k].as_array_mut(), own[k].as_array_mut()) {
            a.append(b);
        }
    }
}

pub struct Made {
    pub file: String,
    pub bytes: usize,
    pub gpu: usize,
    pub tris: usize,
    pub draws: usize,
    pub uses: BTreeSet<String>,
}

impl Store {
    pub fn new(dir: &Path, pic: Pic) -> Store {
        Store { dir: dir.into(), pic, files: Mutex::default(), chunks: Mutex::default(), texs: Mutex::default() }
    }

    fn put(&self, folder: &str, ext: &str, bytes: &[u8], gpu: usize) -> Result<String, ApiError> {
        let file = format!("{folder}/{}.{ext}", name_of(bytes));
        let mut had = self.files.lock().unwrap_or_else(|e| e.into_inner());
        if had.insert(file.clone(), Shared { bytes: bytes.len(), gpu, small: None }).is_none() {
            let path = self.dir.join(&file);
            if std::fs::metadata(&path).is_ok_and(|m| m.len() == bytes.len() as u64) {
                return Ok(file);
            }
            drop(had);
            crate::cmd_io::write_file(&path, bytes)?;
        }
        Ok(file)
    }

    pub fn chunk(&self, k: &Kind, lod: usize) -> Result<Arc<Chunk>, ApiError> {
        let key = (k.mark, lod);
        if let Some(c) = self.chunks.lock().ok().and_then(|c| c.get(&key).cloned()) {
            return Ok(c);
        }
        let m = if lod < k.lods.len() { &k.lods[lod].mesh } else { &k.moves[lod - k.lods.len()].mesh };
        let mut o = Out::default();
        let ps = prims(&mut o, m, None, Some(quant(k)), true, &mut |name| m.mats.iter().position(|n| n == name).unwrap_or_default());
        let spare = crate::glb_pack::pack(&mut o.views, &o.accs, &mut o.bin).unwrap_or(0);
        let c = Arc::new(Chunk { file: self.put("s", "bin", &o.bin, spare.max(o.bin.len()))?, views: o.views, accs: o.accs, ps, mats: m.mats.clone(), tris: m.nt() });
        if let Ok(mut l) = self.chunks.lock() {
            l.insert(key, c.clone());
        }
        Ok(c)
    }

    pub fn tex(&self, st: &Stage, name: &str) -> Result<(String, Option<&'static str>, &'static str), ApiError> {
        if let Some(x) = self.texs.lock().ok().and_then(|t| t.get(name).cloned()) {
            return Ok(x);
        }
        let save = Save { pic: self.pic, cover: true, loose: false, instancing: true, compact: true, pack: true, still: true, sun: None, lamps: Vec::new() };
        let (bytes, mime, ext) = crate::glb_pic::one(st, name, &save)?;
        let own = crate::glb_pic::source(name);
        let t = st.tex(own)?;
        let weigh = |t: &Tex, ext: Option<&str>| (t.w * t.h) as usize * 4 / 3 * if ext.is_some() { 1 } else { 4 };
        let end = |mime: &str| match mime { "image/ktx2" => "ktx2", "image/jpeg" => "jpg", _ => "png" };
        let x = (self.put("s", end(mime), &bytes, weigh(t, ext))?, ext, mime);
        if t.w.max(t.h) > SMALL * 2 {
            let mut few = Stage { mats: st.mats.clone(), ..Stage::default() };
            let t = crate::imgfile::shrink(t.clone(), SMALL);
            few.texs.insert(own.into(), Arc::new(t));
            let (bytes, mime, ext) = crate::glb_pic::one(&few, name, &save)?;
            let small = self.put("s", end(mime), &bytes, weigh(few.tex(own)?, ext))?;
            if let Some(f) = self.files.lock().ok().as_mut().and_then(|l| l.get_mut(&x.0)) {
                f.small = Some(small);
            }
        }
        if let Ok(mut l) = self.texs.lock() {
            l.insert(name.into(), x.clone());
        }
        Ok(x)
    }

    pub fn kind_files(&self, st: &Stage, k: &Kind, lod: usize) -> Result<Value, ApiError> {
        let c = self.chunk(k, lod)?;
        let (mut names, mut used) = (Vec::new(), BTreeSet::new());
        c.mats.iter().for_each(|m| drop(crate::glb_mat_ext::material(st, m, &mut names, &mut used)));
        let mut uses = BTreeSet::from([c.file.clone()]);
        for n in &names {
            uses.insert(self.tex(st, n)?.0);
        }
        Ok(json!({"err": k.lods.get(lod).map_or(0.0, |l| l.err), "tris": c.tris, "files": uses}))
    }

    pub fn tile(&self, st: &Stage, b: &Built, kinds: &Kinds, name: &str) -> Result<Made, ApiError> {
        let mut o = Out::default();
        let (mut mats, mut mat_ids, mut texs) = (Vec::new(), BTreeMap::<String, usize>::new(), Vec::new());
        let mut used: BTreeSet<&'static str> = BTreeSet::from(["KHR_mesh_quantization"]);
        let mut mat_id = |n: &str| -> usize {
            *mat_ids.entry(n.to_string()).or_insert_with(|| {
                mats.push(crate::glb_mat_ext::material(st, n, &mut texs, &mut used));
                mats.len() - 1
            })
        };
        let (mut meshes, mut nodes) = (Vec::new(), Vec::new());
        let (mut tris, mut draws) = (0, 0);
        for (n, m) in &b.meshes {
            let q = Quant::of(m);
            let ps = prims(&mut o, m, None, q, true, &mut mat_id);
            (tris, draws) = (tris + m.nt(), draws + ps.len());
            meshes.push(json!({"name": n, "primitives": ps}));
            let mut node = json!({"name": n, "mesh": meshes.len() - 1, "extras": {"livwerk": {"part": n.split(' ').next()}}});
            place(&mut node, q.map_or(Xf::ID, |q| q.xf()));
            nodes.push(node);
        }
        let mut many = false;
        for g in &b.groups {
            let inner = quant(&kinds[&g.kind]).xf();
            let mut node = json!({"name": g.kind});
            if g.at.len() > 1 {
                crate::glb_inst::attach(&mut o, &mut node, &g.at, inner);
                many = true;
            } else {
                place(&mut node, g.at[0].mul(inner));
            }
            nodes.push(node);
        }
        let mut spare = crate::glb_pack::pack(&mut o.views, &o.accs, &mut o.bin).unwrap_or(0);
        let gpu = spare.max(o.bin.len());
        let mut all = Value::Null;
        let (mut outer, mut at): (Vec<String>, BTreeMap<(String, usize), usize>) = Default::default();
        for (i, g) in b.groups.iter().enumerate() {
            let k = &kinds[&g.kind];
            let mut lods = Vec::new();
            let extra = if g.lods[0] == 0 { k.lods.len()..k.lods.len() + k.moves.len() } else { 0..0 };
            let many = g.lods.len();
            for l in g.lods.iter().copied().chain(extra).collect::<Vec<_>>().iter() {
                let c = self.chunk(k, *l)?;
                let mesh = match at.get(&(g.kind.clone(), *l)) {
                    Some(m) => *m,
                    None => {
                        let (v0, a0) = (o.views.len(), o.accs.len());
                        outer.push(c.file.clone());
                        let buf = outer.len() + 1;
                        let mut views = c.views.clone();
                        for v in &mut views {
                            if v["buffer"] == 1 { v["extensions"][MESHOPT]["buffer"] = json!(buf) } else { v["buffer"] = json!(buf) }
                        }
                        fallback(&mut views, &mut spare);
                        o.views.extend(views);
                        let up = |v: &mut Value, by: usize| *v = json!(v.as_u64().unwrap_or(0) as usize + by);
                        o.accs.extend(c.accs.iter().cloned().map(|mut a| { up(&mut a["bufferView"], v0); a }));
                        let ps: Vec<Value> = c.ps.iter().cloned().map(|mut p| {
                            up(&mut p["indices"], a0);
                            p["attributes"].as_object_mut().into_iter().flatten().for_each(|(_, a)| up(a, a0));
                            p["material"] = json!(mat_id(&c.mats[p["material"].as_u64().unwrap_or(0) as usize]));
                            p
                        }).collect();
                        meshes.push(json!({"name": format!("{}~{}", g.kind, l + 1), "primitives": ps, "extras": {"livwerk": {"file": c.file}}}));
                        at.insert((g.kind.clone(), *l), meshes.len() - 1);
                        meshes.len() - 1
                    }
                };
                lods.push(json!({"mesh": mesh, "err": k.lods.get(*l).map_or(0.0, |l| l.err)}));
            }
            let moves: Vec<Value> = lods.split_off(many).into_iter().map(|j| j["mesh"].clone()).collect();
            let c = self.chunk(k, g.lods[0])?;
            (tris, draws) = (tris + c.tris * g.at.len(), draws + c.ps.len());
            nodes[i + b.meshes.len()]["mesh"] = lods[0]["mesh"].clone();
            nodes[i + b.meshes.len()]["extras"] = json!({"livwerk": {"part": "kind", "kind": g.kind, "count": g.at.len(), "unit": quant(k).s, "mid": fx(quant(k).c), "lods": lods}});
            if !moves.is_empty() {
                let (body, first) = (i + b.meshes.len(), nodes.len());
                for (m, mesh) in k.moves.iter().zip(&moves) {
                    let mut node = nodes[body].clone();
                    (node["name"], node["mesh"], node["extras"]) = (json!(format!("{} {}", g.kind, m.name)), mesh.clone(), json!({"livwerk": {"part": "move"}}));
                    nodes.push(node);
                }
                let own = &mut nodes[body]["extras"]["livwerk"];
                (own["moves"], own["interact"]) = (json!(moves), k.interact.clone());
                merge(&mut all, &k.interact, &g.kind, first);
            }
        }
        let mut uses: BTreeSet<String> = BTreeSet::new();
        let (mut images, mut textures) = (Vec::new(), Vec::new());
        for (i, n) in texs.iter().enumerate() {
            let (file, ext, mime) = self.tex(st, n)?;
            images.push(json!({"uri": format!("../{file}"), "mimeType": mime}));
            textures.push(match ext { Some(e) => json!({"sampler": 0, "extensions": {e: {"source": i}}}), None => json!({"source": i, "sampler": 0}) });
            used.extend(ext);
            uses.insert(file);
        }
        let size = |f: &String| self.files.lock().ok().and_then(|l| l.get(f).map(|s| s.bytes)).unwrap_or(0);
        let mut buffers = vec![json!({"byteLength": o.bin.len()}), crate::glb_pack::fallback(spare.max(4))];
        buffers.extend(outer.iter().map(|f| json!({"uri": format!("../{f}"), "byteLength": size(f)})));
        uses.extend(outer);
        used.insert(MESHOPT);
        if many {
            used.insert(INST);
        }
        let mut doc = json!({"asset": {"version": "2.0", "generator": "Livwerk"}, "scene": 0, "scenes": [{"name": name, "nodes": (0..nodes.len()).collect::<Vec<_>>()}], "nodes": nodes, "meshes": meshes, "materials": mats, "accessors": o.accs, "bufferViews": o.views, "buffers": buffers, "extensionsUsed": used});
        doc["extensionsRequired"] = json!([INST, MESHOPT, "KHR_mesh_quantization", "KHR_texture_basisu"].iter().filter(|k| used.contains(*k)).collect::<Vec<_>>());
        if !images.is_empty() {
            (doc["images"], doc["textures"]) = (json!(images), json!(textures));
            doc["samplers"] = json!([{"magFilter": 9729, "minFilter": 9987, "wrapS": 10497, "wrapT": 10497}]);
        }
        if !all.is_null() {
            doc["scenes"][0]["extras"]["livwerk"]["interact"] = all;
        }
        let bytes = finish(doc, &o.bin);
        Ok(Made { file: self.put("t", "glb", &bytes, gpu)?, bytes: bytes.len(), gpu, tris, draws, uses })
    }
}
