use super::Bad;
use super::doc::{Mix, TexRef};
use crate::datamix::{self, Slot};
use crate::shared;
use crate::static_tex::StaticTexture;
use std::path::{Path, PathBuf};
use std::sync::Arc;

type Bytes = Arc<Vec<u8>>;

pub fn stored(dir: &Path, t: &TexRef) -> PathBuf {
    dir.join("tex").join(format!("{}.{}", super::wire::hex(t.id), t.ext))
}

fn found(t: &TexRef, dir: Option<&Path>) -> Result<PathBuf, Bad> {
    let ok = |p: &PathBuf| std::fs::metadata(p).is_ok_and(|m| m.len() == t.len);
    let named = (!t.file.is_empty()).then(|| shared::path(&t.file)).flatten();
    named.into_iter().chain(dir.map(|d| stored(d, t))).find(ok).ok_or_else(|| Bad::broken(format!("texture {} is missing (or has the wrong size)", if t.file.is_empty() { &t.name } else { &t.file })))
}

fn mixed(mix: &Mix, size: [u32; 2], files: &[Option<PathBuf>; 3]) -> Result<Bytes, String> {
    let mut seen: Vec<(&PathBuf, Vec<u8>)> = Vec::new();
    for p in files.iter().flatten() {
        if !seen.iter().any(|s| s.0 == p) {
            seen.push((p, std::fs::read(p).map_err(|e| e.to_string())?));
        }
    }
    let of = |k: usize| -> Option<Slot> {
        let (p, f) = (files[k].as_ref()?, mix.from[k]?);
        seen.iter().find(|s| s.0 == p).map(|s| Slot { bytes: &s.1, same: f.same, warp: f.warp })
    };
    let [rough, metal, strength] = mix.nums;
    Ok(shared::intern(datamix::pack((size[0], size[1]), rough, metal, strength, &[of(0), of(1), of(2)])))
}

pub fn make(list: &[TexRef], used: &[bool], dir: Option<&Path>) -> Result<Vec<Option<Arc<StaticTexture>>>, Bad> {
    let mut out = Vec::with_capacity(list.len());
    for (t, used) in list.iter().zip(used) {
        if !used {
            out.push(None);
            continue;
        }
        if let Some(have) = shared::made_of(t.sum, t.len as usize) {
            out.push(Some(have));
            continue;
        }
        let fetch: Box<dyn Fn() -> Result<Bytes, String> + Send + Sync> = match &t.mix {
            None => {
                let p = found(t, dir)?;
                if t.ext == "ktx2" {
                    let b = shared::intern(std::fs::read(&p).map_err(|e| Bad::broken(e.to_string()))?);
                    out.push(Some(shared::texture(&t.name, &b).map_err(Bad::broken)?));
                    continue;
                }
                Box::new(move || std::fs::read(&p).map(shared::intern).map_err(|e| e.to_string()))
            }
            Some(mix) => {
                let mut files = [None, None, None];
                for (f, k) in files.iter_mut().zip(mix.from) {
                    *f = k.map(|k| found(&list[k.tex as usize], dir)).transpose()?;
                }
                let (mix, size) = (mix.clone(), t.size);
                Box::new(move || mixed(&mix, size, &files))
            }
        };
        out.push(Some(shared::keep(t.sum, t.len as usize, StaticTexture::far(t.name.as_str(), (t.size[0], t.size[1]), t.id, fetch))));
    }
    Ok(out)
}
