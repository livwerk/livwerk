use super::build::{Kinds, Skin, build};
use super::file::Store;
use super::index::{Entry, Index};
use super::kind::{FAR, LEAF, Names, average, far};
use super::spec::{At, Spec};
use super::{INSIDE, Worlds, job, names};
use crate::digest::{Hash, Sink};
use crate::glb_pic::Pic;
use crate::script::Core;
use crate::stage::Stage;
use engine_api::{ApiError, Value, json};
use engine_core_mesh::v::V3;
use engine_jshost::Js;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Instant;

const BATCH: usize = 24;
const RELIEF: usize = 4;

#[derive(Default, Clone)]
pub struct Ask {
    pub world: Option<String>,
    pub only: Vec<At>,
    pub near: Option<[f64; 3]>,
    pub fresh: bool,
    pub check: usize,
}

type Shared = Rc<RefCell<Core>>;

pub fn act(js: &mut Js, core: &Shared, a: Value) -> Result<Value, ApiError> {
    let s = js.action("world", &a.to_string()).map_err(|e| crate::runout::told(&core.borrow(), &e))?;
    serde_json::from_str(&s).map_err(|e| ApiError::new("script", e.to_string()))
}

pub fn specs(js: &mut Js, core: &Shared, world: &str, tiles: &[At]) -> Result<Vec<Spec>, ApiError> {
    act(js, core, json!({"op": "tiles", "world": world, "tiles": tiles}))?;
    let mut c = core.borrow_mut();
    Ok(c.ctx.try_get_mut::<Worlds>().map(|w| std::mem::take(&mut w.sent)).unwrap_or_default())
}

#[derive(Default)]
pub struct Looks {
    own: BTreeMap<String, (String, f32, V3)>,
    pub st: Stage,
}

impl Looks {
    pub fn add(&mut self, st: &Stage, specs: &[Spec], kinds: &Kinds) {
        let texture = specs.first().map_or(1024, |s| s.texture);
        let mut names = Names::new(st, texture);
        for n in specs.iter().filter(|s| !s.empty).flat_map(|s| std::iter::once(&s.mat).chain(s.ways.iter().map(|w| &w.mat))) {
            if !self.own.contains_key(n) {
                let id = names.of(n);
                let tint = average(&names.mats[&id], &names.texs);
                self.own.insert(n.clone(), (id, st.tiles.get(n).map_or(1.0, |t| t[0]).max(1e-3), tint));
            }
        }
        for (name, two) in [(FAR, false), (LEAF, true)] {
            self.st.mats.insert(name.into(), far(two));
        }
        self.st.mats.extend(names.mats.into_iter().chain(kinds.values().flat_map(|k| k.mats.clone())));
        self.st.texs.extend(names.texs.into_iter().chain(kinds.values().flat_map(|k| k.texs.clone())));
    }

    fn mark(&self, s: &Spec, kinds: &Kinds) -> String {
        let mut h = Hash::default();
        h.text(&format!("tile-2 {}", crate::version::line(true)));
        s.mark(&mut h);
        for n in std::iter::once(&s.mat).chain(s.ways.iter().map(|w| &w.mat)) {
            h.text(&format!("{:?}", self.own.get(n)));
        }
        for n in s.puts.keys() {
            h.text(&format!("{n} {:x}", kinds.get(n).map_or(0, |k| k.mark)));
        }
        format!("{:024x}", h.end() >> 32)
    }

    pub fn make(&self, store: &Store, s: &Spec, kinds: &Kinds, mark: String) -> Result<Entry, ApiError> {
        let own = |n: &str| self.own.get(n).cloned().unwrap_or((n.to_string(), 1.0, [1.0; 3]));
        let b = build(s, kinds, &Skin { name: &|n| own(n).0, tile: &|n| own(n).1, tint: &|n| own(n).2 });
        let [l, i, j] = s.at;
        let m = store.tile(&self.st, &b, kinds, &format!("{} {l}/{i}/{j}", s.world))?;
        let (x, z) = (-s.origin[0], s.origin[1]);
        let size = [x - b.hi[0], b.lo[1], z + b.lo[2], x - b.lo[0], b.hi[1], z + b.hi[2]];
        Ok(Entry { mark, file: m.file, bytes: m.bytes, gpu: m.gpu, tris: m.tris, draws: m.draws, err: b.err, home: [x, 0.0, z], size, uses: m.uses, kinds: b.groups.iter().map(|g| (g.kind.clone(), g.at.len())).collect() })
    }
}

fn wanted(plan: &Value, ask: &Ask) -> Vec<At> {
    if !ask.only.is_empty() {
        return ask.only.clone();
    }
    let (top, size, cell) = (plan["top"].as_u64().unwrap_or(0) as u32, plan["size"].as_f64().unwrap_or(0.0), plan["cell"].as_f64().unwrap_or(1.0));
    let mut out = Vec::new();
    for l in 0..=top {
        let (n, wide) = (1u32 << (top - l), cell * (1u64 << l) as f64);
        for j in 0..n {
            for i in 0..n {
                let out_by = |k: u32, c: f64| { let a = k as f64 * wide - size * 0.5; (a - c).max(c - a - wide).max(0.0) };
                if ask.near.is_none_or(|[x, z, r]| out_by(i, x).hypot(out_by(j, z)) <= r * (1u64 << l) as f64) {
                    out.push([l, i, j]);
                }
            }
        }
    }
    out
}

fn sweep(dir: &Path, index: &Index) -> usize {
    let mut keep: BTreeSet<PathBuf> = index.used().into_iter().map(|f| dir.join(f)).collect();
    keep.extend(index.tiles.values().map(|t| dir.join(&t.file)));
    let mut gone = 0;
    for folder in ["t", "s"] {
        for e in std::fs::read_dir(dir.join(folder)).into_iter().flatten().flatten() {
            if !keep.contains(&e.path()) && std::fs::remove_file(e.path()).is_ok() {
                gone += 1;
            }
        }
    }
    gone
}

pub fn export(js: &mut Js, core: &Shared, dir: &Path, ask: &Ask, again: &dyn Fn() -> Result<(Shared, Js), ApiError>) -> Result<Value, ApiError> {
    let t0 = Instant::now();
    let io = |e: std::io::Error| ApiError::new("io", format!("Cannot write {}: {e}", dir.display()));
    let plan = act(js, core, json!({"op": "plan", "world": ask.world}))?;
    let world = plan["name"].as_str().unwrap_or_default().to_string();
    let source = format!("{:032x}", job::source(&core.borrow()));
    let old = Index::read(dir).filter(|o| ["name", "size", "cell", "step"].iter().all(|k| o.head[*k] == plan[*k]));
    let whole = ask.only.is_empty() && ask.near.is_none();
    let there = |o: &Index| o.tiles.values().all(|t| dir.join(&t.file).is_file()) && o.used().iter().all(|f| dir.join(f).is_file());
    if let Some(o) = old.as_ref().filter(|o| whole && !ask.fresh && ask.check == 0 && o.source == source && there(o)) {
        return Ok(json!({"path": dir.join(super::index::FILE).display().to_string(), "tiles": o.tiles.len(), "built": 0, "same": o.tiles.len(), "removed": 0, "ms": t0.elapsed().as_millis() as u64}));
    }
    std::fs::create_dir_all(dir).map_err(io)?;
    let old = old.unwrap_or_default();
    let store = Store::new(dir, if core.borrow().draft { Pic::Jpg } else { Pic::Ktx2 });
    let tiles = wanted(&plan, ask);
    let mut looks = Looks::default();
    let mut index = Index { head: plan.clone(), source: if whole { source } else { String::new() }, ..Index::default() };
    if !whole {
        (index.tiles, index.kinds) = (old.tiles.clone(), old.kinds.clone());
    }
    let (mut built, mut same, mut empty, mut spent, mut all) = (0, 0, 0, [0f64; 3], Kinds::new());
    let across = plan["size"].as_f64().unwrap_or(1.0) / plan["cell"].as_f64().unwrap_or(1.0);
    let wide = across as usize * RELIEF;
    let mut low = vec![-9999i32; if whole { wide * wide } else { 0 }];
    for (k, some) in tiles.chunks(BATCH).enumerate() {
        let t1 = Instant::now();
        let list = specs(js, core, &world, some)?;
        spent[0] += t1.elapsed().as_secs_f64();
        let t1 = Instant::now();
        let need = names(list.iter());
        let kinds = job::kinds(&mut core.borrow_mut(), &world, &need, list.first().map_or(1024, |s| s.texture))?;
        spent[1] += t1.elapsed().as_secs_f64();
        for s in list.iter().filter(|s| whole && s.at[0] == 0 && !s.empty) {
            let [_, i, j] = s.at.map(|x| x as usize);
            for (k, h) in s.low(RELIEF).into_iter().enumerate() {
                low[(j * RELIEF + k / RELIEF) * wide + i * RELIEF + k % RELIEF] = h.floor() as i32;
            }
        }
        let t1 = Instant::now();
        looks.add(core.borrow().ctx.get::<Stage>(), &list, &kinds);
        let made = crate::par::rows(list.len() as u32, &|i| {
            let s = &list[i as usize];
            if s.empty {
                return Ok((s.at, None));
            }
            let mark = looks.mark(s, &kinds);
            if let Some(e) = old.tiles.get(&s.at).filter(|e| !ask.fresh && e.mark == mark && dir.join(&e.file).is_file() && e.uses.iter().all(|f| dir.join(f).is_file())) {
                return Ok((s.at, Some((e.clone(), true))));
            }
            looks.make(&store, s, &kinds, mark).map(|e| (s.at, Some((e, false))))
        });
        for x in made {
            match x? {
                (at, None) => { empty += 1; index.tiles.remove(&at); }
                (at, Some((e, kept))) => { *if kept { &mut same } else { &mut built } += 1; index.tiles.insert(at, e); }
            }
        }
        all.extend(kinds);
        spent[2] += t1.elapsed().as_secs_f64();
        if k % 8 == 7 {
            crate::voice::err(format!("{world}: {} of {} tiles, {:.0} s", ((k + 1) * BATCH).min(tiles.len()), tiles.len(), t0.elapsed().as_secs_f64()));
        }
    }
    let used: BTreeSet<String> = index.tiles.values().flat_map(|t| t.kinds.keys().cloned()).collect();
    for (n, k) in all.iter().filter(|k| used.contains(k.0)) {
        let mark = format!("{:032x}", k.mark);
        if let Some(had) = old.kinds.get(n).filter(|o| !ask.fresh && o["mark"] == mark) {
            index.kinds.insert(n.clone(), had.clone());
            continue;
        }
        let lods = (0..k.lods.len()).map(|l| store.kind_files(&looks.st, k, l)).collect::<Result<Vec<_>, _>>()?;
        let mut own = json!({"mark": mark, "wide": k.wide, "high": k.high, "lods": lods});
        if !k.moves.is_empty() {
            own["moves"] = json!((0..k.moves.len()).map(|m| store.kind_files(&looks.st, k, k.lods.len() + m).map(|mut j| { j["of"] = json!(k.moves[m].name); j })).collect::<Result<Vec<_>, _>>()?);
        }
        if k.sway {
            own["sway"] = json!(true);
        }
        if n.ends_with(INSIDE) {
            own["inside"] = json!(true);
        }
        index.kinds.insert(n.clone(), own);
    }
    index.kinds.retain(|k, _| used.contains(k));
    index.head["relief"] = if whole { json!({"cell": plan["size"].as_f64().unwrap_or(1.0) / wide as f64, "low": low}) } else { old.head["relief"].clone() };
    index.files = old.files;
    index.files.extend(store.files.lock().map(|f| f.clone()).unwrap_or_default());
    let text = index.write(dir).map_err(io)?;
    let removed = if whole { sweep(dir, &index) } else { 0 };
    let sum = |f: &dyn Fn(&Entry) -> usize| index.tiles.values().map(f).sum::<usize>();
    let shared: usize = index.used().iter().filter_map(|f| index.files.get(f)).map(|s| s.bytes).sum();
    let mut out = json!({"path": dir.join(super::index::FILE).display().to_string(), "tiles": index.tiles.len(), "built": built, "same": same, "empty": empty, "removed": removed, "bytes": sum(&|t| t.bytes) + shared + text, "shared": shared, "index": text, "files": index.used().len(), "ms": t0.elapsed().as_millis() as u64, "spent": {"script": spent[0], "kinds": spent[1], "tiles": spent[2]}});
    if ask.check > 0 {
        let at: Vec<At> = index.tiles.keys().copied().filter(|t| tiles.contains(t)).collect();
        let step = (at.len() / ask.check).max(1);
        let mut wrong = Vec::new();
        let some: Vec<At> = at.into_iter().skip(step / 2).step_by(step).take(ask.check).collect();
        for t in &some {
            let (core, mut js) = again()?;
            let list = specs(&mut js, &core, &world, &[*t])?;
            let kinds = job::kinds(&mut core.borrow_mut(), &world, &names(list.iter()), list[0].texture)?;
            let mut own = Looks::default();
            own.add(core.borrow().ctx.get::<Stage>(), &list, &kinds);
            let e = own.make(&store, &list[0], &kinds, own.mark(&list[0], &kinds))?;
            if e.file != index.tiles[t].file || e.mark != index.tiles[t].mark {
                wrong.push(json!(t));
            }
        }
        out["checked"] = json!(some);
        out["differ"] = json!(wrong);
    }
    Ok(out)
}
