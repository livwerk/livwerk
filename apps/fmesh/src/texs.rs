use engine_assets::datamix;
use engine_assets::fmesh::doc::{From, Mix, TexRef};
use engine_assets::fmesh::{tex, wire};
use engine_assets::glb::Glb;
use engine_assets::{Model, StaticTexture, shared};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub struct Pictures<'a> {
    raw: &'a Model,
    json: Value,
    pictures: Option<&'a Path>,
    out: PathBuf,
    seen: HashMap<usize, u32>,
    pub list: Vec<TexRef>,
}

fn ext(b: &[u8]) -> &'static str {
    if b.starts_with(b"\x89PNG") {
        "png"
    } else if b.starts_with(&[0xFF, 0xD8]) {
        "jpg"
    } else if engine_assets::ktx2::is_ktx2(b) {
        "ktx2"
    } else if datamix::is(b) {
        "mix"
    } else {
        "webp"
    }
}

impl<'a> Pictures<'a> {
    pub fn new(glb: &[u8], raw: &'a Model, pictures: Option<&'a Path>, out: &Path) -> Result<Pictures<'a>, String> {
        Ok(Pictures { raw, json: Glb::parse(glb)?.json, pictures, out: out.into(), seen: HashMap::new(), list: Vec::new() })
    }

    fn recipe(&self, i: usize) -> Option<(Mix, [Option<usize>; 3])> {
        let o = datamix::open(&self.raw.images[i].bytes).ok()?;
        let find = |b: &[u8]| self.raw.images[..self.json["images"].as_array()?.len()].iter().position(|m| m.bytes[..] == *b);
        let mut from = [None; 3];
        for (f, s) in from.iter_mut().zip(&o.slots) {
            if let Some(s) = s {
                *f = Some(find(s.bytes)?);
            }
        }
        let own = std::array::from_fn(|k| o.slots[k].as_ref().map(|s| From { tex: 0, same: s.same, warp: s.warp }));
        Some((Mix { nums: o.nums, from: own }, from))
    }

    pub fn take(&mut self, i: usize) -> Result<u32, String> {
        if let Some(k) = self.seen.get(&i) {
            return Ok(*k);
        }
        let im = &self.raw.images[i];
        let size = StaticTexture::from_bytes(im.name.as_str(), &im.bytes)?.sizes()[0];
        let mut t = TexRef { name: im.name.clone(), ext: ext(&im.bytes).into(), id: wire::digest(&im.bytes), sum: shared::digest(&im.bytes), len: im.bytes.len() as u64, size: [size.0, size.1], ..Default::default() };
        let uri = self.json["images"][i]["uri"].as_str().unwrap_or("").to_string();
        if t.ext == "mix" && let Some((mut mix, from)) = self.recipe(i) {
            for (to, f) in mix.from.iter_mut().zip(from) {
                if let Some((to, f)) = to.as_mut().zip(f) {
                    to.tex = self.take(f)?;
                }
            }
            t.mix = Some(mix);
        } else if !uri.is_empty() && self.pictures.is_some_and(|d| d.join(&uri).is_file()) {
            t.file = uri;
        } else {
            let to = tex::stored(self.out.parent().ok_or("No output directory")?, &t);
            if !to.is_file() {
                std::fs::create_dir_all(&self.out).and_then(|_| std::fs::write(&to, &**self.raw.images[i].bytes)).map_err(|e| format!("{}:{e}", to.display()))?;
            }
        }
        self.list.push(t);
        self.seen.insert(i, self.list.len() as u32 - 1);
        Ok(self.list.len() as u32 - 1)
    }
}
