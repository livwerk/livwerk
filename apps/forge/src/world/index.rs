use super::file::Shared;
use super::spec::At;
use engine_api::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub const FORMAT: &str = "livwerk-world";
pub const VERSION: u32 = 1;
pub const FILE: &str = "world.json";

#[derive(Clone, Debug)]
pub struct Entry {
    pub mark: String,
    pub file: String,
    pub bytes: usize,
    pub gpu: usize,
    pub tris: usize,
    pub draws: usize,
    pub err: f32,
    pub home: [f32; 3],
    pub size: [f32; 6],
    pub uses: BTreeSet<String>,
    pub kinds: BTreeMap<String, usize>,
}

#[derive(Default)]
pub struct Index {
    pub head: Value,
    pub source: String,
    pub tiles: BTreeMap<At, Entry>,
    pub kinds: BTreeMap<String, Value>,
    pub files: BTreeMap<String, Shared>,
}

fn parts(k: &mut Value) -> Vec<&mut Value> {
    k.as_object_mut().into_iter().flatten().filter(|(n, _)| ["lods", "moves"].contains(&n.as_str())).filter_map(|(_, l)| l.as_array_mut()).flatten().collect()
}

fn n(v: &Value) -> usize {
    v.as_u64().unwrap_or(0) as usize
}

fn f(v: &Value) -> f32 {
    v.as_f64().unwrap_or(0.0) as f32
}

impl Index {
    pub fn read(dir: &Path) -> Option<Index> {
        let v: Value = serde_json::from_slice(&std::fs::read(dir.join(FILE)).ok()?).ok()?;
        if v["format"] != FORMAT || v["version"] != VERSION {
            return None;
        }
        let names: Vec<String> = v["files"].as_array()?.iter().map(|x| x[0].as_str().unwrap_or_default().to_string()).collect();
        let files = v["files"].as_array()?.iter().map(|x| (x[0].as_str().unwrap_or_default().to_string(), Shared { bytes: n(&x[1]), gpu: n(&x[2]), small: x[3].as_str().map(String::from) })).collect();
        let many = |l: &Value| -> BTreeSet<String> { l.as_array().into_iter().flatten().filter_map(|i| names.get(n(i)).cloned()).collect() };
        let tiles = v["tiles"].as_array()?.iter().map(|t| (core::array::from_fn(|k| n(&t["at"][k]) as u32), Entry {
            mark: t["mark"].as_str().unwrap_or_default().into(),
            file: t["file"].as_str().unwrap_or_default().into(),
            bytes: n(&t["bytes"]),
            gpu: n(&t["gpu"]),
            tris: n(&t["tris"]),
            draws: n(&t["draws"]),
            err: f(&t["err"]),
            home: core::array::from_fn(|k| f(&t["origin"][k])),
            size: core::array::from_fn(|k| f(&t["box"][k])),
            uses: many(&t["uses"]),
            kinds: t["kinds"].as_object().into_iter().flatten().map(|(k, c)| (k.clone(), n(c))).collect(),
        })).collect();
        let mut kinds: BTreeMap<String, Value> = v["kinds"].as_object().cloned().unwrap_or_default().into_iter().collect();
        for l in kinds.values_mut().flat_map(parts) {
            l["files"] = json!(many(&l["files"]));
        }
        Some(Index { head: v["world"].clone(), source: v["source"].as_str().unwrap_or_default().into(), tiles, kinds, files })
    }

    pub fn used(&self) -> BTreeSet<String> {
        let own = self.tiles.values().flat_map(|t| t.uses.iter().cloned());
        let all: BTreeSet<String> = own.chain(self.kinds.values().flat_map(|k| ["lods", "moves"].iter().flat_map(|n| k[*n].as_array().into_iter().flatten())).flat_map(|l| l["files"].as_array().into_iter().flatten()).filter_map(|x| x.as_str().map(String::from))).collect();
        let small: Vec<String> = all.iter().filter_map(|k| self.files.get(k)?.small.clone()).collect();
        all.into_iter().chain(small).collect()
    }

    pub fn write(&self, dir: &Path) -> std::io::Result<usize> {
        let used: Vec<String> = self.used().into_iter().collect();
        let at: BTreeMap<&str, usize> = used.iter().enumerate().map(|(i, k)| (k.as_str(), i)).collect();
        let ids = |l: &mut dyn Iterator<Item = &str>| -> Vec<usize> { l.filter_map(|k| at.get(k).copied()).collect() };
        let round = |x: f32| (x as f64 * 1000.0).round() / 1000.0;
        let files: Vec<Value> = used.iter().map(|k| { let s = self.files.get(k).cloned().unwrap_or(Shared { bytes: 0, gpu: 0, small: None }); match s.small { Some(small) => json!([k, s.bytes, s.gpu, small]), None => json!([k, s.bytes, s.gpu]) } }).collect();
        let tiles: Vec<Value> = self.tiles.iter().map(|(k, t)| json!({
            "at": k, "file": t.file, "mark": t.mark, "bytes": t.bytes, "gpu": t.gpu, "tris": t.tris, "draws": t.draws, "err": round(t.err),
            "origin": t.home, "box": t.size.map(round), "uses": ids(&mut t.uses.iter().map(String::as_str)), "kinds": t.kinds,
        })).collect();
        let mut kinds = self.kinds.clone();
        for l in kinds.values_mut().flat_map(parts) {
            let own = ids(&mut l["files"].as_array().into_iter().flatten().filter_map(Value::as_str));
            l["files"] = json!(own);
        }
        let v = json!({"format": FORMAT, "version": VERSION, "axes": "glTF: +y up, x is mirrored from the script", "source": self.source, "world": self.head, "files": files, "kinds": kinds, "tiles": tiles});
        let text = v.to_string();
        let tmp = dir.join(format!("{FILE}.part"));
        std::fs::write(&tmp, &text)?;
        std::fs::rename(&tmp, dir.join(FILE))?;
        Ok(text.len())
    }
}
