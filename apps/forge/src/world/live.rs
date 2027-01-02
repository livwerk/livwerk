use super::export::{Looks, act, specs};
use super::file::Store;
use super::index::Entry;
use super::kind::Kind;
use super::spec::{At, Spec};
use super::{INSIDE, names};
use crate::glb_pic::Pic;
use crate::script::Core;
use crate::stage::Stage;
use engine_api::{ApiError, Value, json};
use engine_jshost::Js;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

pub struct Maker {
    plan: Value,
    looks: Looks,
    store: Store,
    kinds: BTreeMap<String, Arc<Kind>>,
    told: BTreeSet<String>,
    held: BTreeMap<At, Spec>,
}

const KIND: &str = "kind.bin";

fn entry(at: At, e: &Entry) -> Value {
    json!({"at": at, "file": e.file, "mark": e.mark, "bytes": e.bytes, "gpu": e.gpu, "tris": e.tris, "draws": e.draws, "err": e.err, "origin": e.home, "box": e.size, "kinds": e.kinds})
}

impl Maker {
    pub fn new(js: &mut Js, core: &Rc<RefCell<Core>>, dir: &Path) -> Result<(Maker, Value), ApiError> {
        let plan = act(js, core, json!({"op": "plan", "boxes": true}))?;
        let m = Maker { plan: plan.clone(), looks: Looks::default(), store: Store::new(dir, Pic::Jpg), kinds: BTreeMap::new(), told: BTreeSet::new(), held: BTreeMap::new() };
        Ok((m, plan))
    }

    pub fn take(&mut self, name: &str, dir: &Path) -> Result<Value, ApiError> {
        let b = std::fs::read(dir.join(KIND)).map_err(|e| ApiError::new("io", e.to_string()))?;
        let k = Kind::read(&b).ok_or_else(|| ApiError::new("world", "Broken kind data"))?;
        self.kinds.insert(name.into(), Arc::new(k));
        self.told.remove(name);
        Ok(Value::Null)
    }

    pub fn tiles(&mut self, js: &mut Js, core: &Rc<RefCell<Core>>, tiles: &[At]) -> Result<Value, ApiError> {
        let t0 = Instant::now();
        let fresh: Vec<At> = tiles.iter().copied().filter(|t| !self.held.contains_key(t)).collect();
        let mut list = if fresh.is_empty() { Vec::new() } else { specs(js, core, self.plan["name"].as_str().unwrap_or_default(), &fresh)? };
        list.extend(tiles.iter().filter_map(|t| self.held.remove(t)));
        let t1 = Instant::now();
        let need = names(list.iter());
        let lack: Vec<&String> = need.iter().filter(|n| !self.kinds.contains_key(*n)).collect();
        self.looks.add(core.borrow().ctx.get::<Stage>(), &list, &self.kinds);
        let t2 = Instant::now();
        let mut out = Vec::new();
        for s in &list {
            if s.empty {
                out.push(json!({"at": s.at, "empty": true}));
                continue;
            }
            let e = self.looks.make(&self.store, s, &self.kinds, String::new())?;
            out.push(entry(s.at, &e));
        }
        let mut fresh = serde_json::Map::new();
        for n in need.iter().filter(|n| !self.told.contains(*n)) {
            let Some(k) = self.kinds.get(n) else { continue };
            let lods = (0..k.lods.len() + k.moves.len()).map(|l| self.store.kind_files(&self.looks.st, k, l)).collect::<Result<Vec<_>, _>>()?;
            let (lods, moves) = lods.split_at(k.lods.len());
            let moves: Vec<Value> = moves.iter().zip(&k.moves).map(|(j, m)| { let mut j = j.clone(); j["of"] = json!(m.name); j }).collect();
            fresh.insert(n.clone(), json!({"mark": "", "wide": k.wide, "high": k.high, "lods": lods, "moves": moves, "inside": n.ends_with(INSIDE), "sway": k.sway}));
        }
        self.told.extend(fresh.keys().cloned());
        let files = self.store.files.lock().map(|f| f.iter().map(|(n, s)| json!([n, s.bytes, s.gpu, s.small])).collect::<Vec<_>>()).unwrap_or_default();
        let ms = |a: Instant, b: Instant| (b - a).as_millis() as u64;
        let out = json!({"tiles": out, "lack": lack, "kinds": fresh, "files": files, "ms": [ms(t0, t1), ms(t1, t2), ms(t2, Instant::now())]});
        let waits = |s: &Spec| names(std::iter::once(s)).iter().any(|n| !self.kinds.contains_key(n));
        let keep: Vec<Spec> = list.into_iter().filter(waits).collect();
        self.held.extend(keep.into_iter().map(|s| (s.at, s)));
        Ok(out)
    }
}

pub fn write_kind(core: &mut Core, dir: &Path, texture: u32) -> Result<Value, ApiError> {
    let quick = core.draft;
    let k = Kind::take(core.ctx.get_mut::<Stage>(), texture, quick)?;
    if k.lods.is_empty() {
        return Err(ApiError::new("world", "This kind made no geometry"));
    }
    std::fs::write(dir.join(KIND), k.bytes()).map_err(|e| ApiError::new("io", e.to_string()))?;
    Ok(Value::Null)
}
