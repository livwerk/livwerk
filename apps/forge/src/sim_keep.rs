use crate::digest::{Hash, In, Out, Pack, Sink};
use crate::keep::Keep;
use crate::motion::{Keys, Motion};
use crate::pour::{Pour, Wet};
use crate::sim::Done;
use crate::stage::{Obj, Stage};
use engine_api::Value;
use engine_core_mesh::v::V3;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

const MADE_OF: &[&str] = &[include_str!("sim.rs"), include_str!("sim_make.rs"), include_str!("sim_fill.rs"), include_str!("sim_flow.rs"), include_str!("pour.rs"), include_str!("sim_step.rs"), include_str!("mixer.rs"), include_str!("sim_rope.rs"), include_str!("sim_hits.rs"), include_str!("sim_soft.rs"), include_str!("sim_keep.rs"), include_str!("../../forge-mesh/src/frac.rs"), include_str!("../../forge-mesh/src/solid.rs"), include_str!("motion.rs"), "rapier 0.36"];
const OUTSIDE: &[&str] = &["bake", "probe"];

static LAST: Mutex<Option<(u128, Arc<Done>)>> = Mutex::new(None);

pub struct Found {
    pub done: Arc<Done>,
    pub cached: bool,
    pub ms: f64,
}

pub fn key(st: &Stage, a: &Value) -> u128 {
    let mut h = Hash::default();
    MADE_OF.iter().chain(&engine_core_sim::SOURCE).for_each(|s| h.text(s));
    for (k, v) in a.as_object().into_iter().flatten().filter(|(k, _)| !OUTSIDE.contains(&k.as_str())) {
        h.text(k);
        h.text(&v.to_string());
    }
    let broken: Vec<String> = a["bodies"].as_array().into_iter().flatten().filter(|b| b["pieces"].as_f64().is_some_and(|n| n > 1.0)).flat_map(|b| crate::args::strs(b, "ids")).collect();
    for (id, f) in &st.furs {
        h.text(id);
        f.on.iter().for_each(|o| h.text(&o.0));
        [f.want.length, f.want.lean].iter().for_each(|x| h.word(x.to_bits()));
    }
    let played = a["plays"].as_array().is_some_and(|l| !l.is_empty());
    if played {
        st.rigs.keys().filter_map(|k| st.rigs.digest_of(k)).chain(st.clips.keys().filter_map(|k| st.clips.digest_of(k))).for_each(|d| (0..4).for_each(|i| h.word((d >> (i * 32)) as u32)));
    }
    for (id, o) in st.objs.iter() {
        h.text(id);
        o.mesh.pos.iter().flatten().for_each(|x| h.word(x.to_bits()));
        o.mesh.idx.iter().for_each(|x| h.word(*x));
        [o.xf].iter().chain(&o.inst).for_each(|x| x.put(&mut h));
        if played && (o.rig.is_some() || !o.mesh.morphs.is_empty() || o.follow.is_some()) {
            o.mesh.put(&mut h);
            o.rig.iter().for_each(|r| h.text(r));
        }
        if broken.contains(id) {
            o.mesh.put(&mut h);
            o.mesh.mats.iter().filter_map(|m| st.tiles.get(m)).for_each(|t| t.put(&mut h));
        }
    }
    h.end()
}

fn freeze(d: &Done, ms: f64) -> Vec<u8> {
    let mut o = Out::default();
    (ms as f32).put(&mut o);
    let mut sets: Vec<(&Arc<Motion>, Vec<&String>)> = Vec::new();
    for (k, m) in &d.motions {
        match sets.iter_mut().find(|s| Arc::ptr_eq(s.0, m)) {
            Some(s) => s.1.push(k),
            None => sets.push((m, vec![k])),
        }
    }
    o.word(sets.len() as u32);
    for (m, names) in sets {
        o.word(names.len() as u32);
        names.iter().for_each(|n| o.text(n));
        m.fps.put(&mut o);
        match &m.keys {
            Keys::Rigid(l) => { o.word(0); l.put(&mut o); }
            Keys::Soft(l) => { o.word(1); l.put(&mut o); }
            Keys::Flex(_) => o.word(2),
        }
    }
    o.word(d.shards.len() as u32);
    d.shards.iter().for_each(|(n, s)| { o.text(n); s.put(&mut o); });
    d.breaks.put(&mut o);
    d.calm.put(&mut o);
    d.lost.put(&mut o);
    o.text(&d.told.to_string());
    o.word(d.pours.len() as u32);
    d.pours.iter().for_each(|(n, p)| { o.text(n); p.freeze(&mut o); });
    o.word(d.wets.len() as u32);
    d.wets.iter().for_each(|(n, w)| { o.text(n); w.freeze(&mut o); });
    o.0
}

fn thaw(b: &[u8]) -> Option<(Done, f64)> {
    let mut r = In(b);
    let ms = f32::get(&mut r)? as f64;
    let mut motions = BTreeMap::new();
    for _ in 0..r.word()? {
        let n = r.word()?;
        let names = (0..n).map(|_| r.text()).collect::<Option<Vec<String>>>()?;
        let fps = f32::get(&mut r)?;
        let keys = match r.word()? {
            0 => Keys::Rigid(Pack::get(&mut r)?),
            1 => Keys::Soft(Vec::<Vec<V3>>::get(&mut r)?),
            _ => return None,
        };
        let m = Arc::new(Motion { fps, keys });
        names.into_iter().for_each(|k| drop(motions.insert(k, m.clone())));
    }
    let n = r.word()?;
    let shards = (0..n).map(|_| Some((r.text()?, Obj::get(&mut r)?))).collect::<Option<Vec<_>>>()?;
    let (breaks, calm, lost, told) = (Pack::get(&mut r)?, bool::get(&mut r)?, Pack::get(&mut r)?, serde_json::from_str(&r.text()?).ok()?);
    let n = r.word()?;
    let pours = (0..n).map(|_| Some((r.text()?, Arc::new(Pour::thaw(&mut r)?)))).collect::<Option<Vec<_>>>()?;
    let n = r.word()?;
    let wets = (0..n).map(|_| Some((r.text()?, Arc::new(Wet::thaw(&mut r)?)))).collect::<Option<BTreeMap<_, _>>>()?;
    Some((Done { motions, shards, breaks, calm, lost, told, pours, wets }, ms))
}

pub fn last() -> Option<Arc<Done>> {
    LAST.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|x| x.1.clone())
}

pub fn find<E>(st: &Stage, a: &Value, run: impl FnOnce() -> Result<Done, E>) -> Result<Found, E> {
    let key = key(st, a);
    if let Some((_, d)) = LAST.lock().unwrap_or_else(|e| e.into_inner()).as_ref().filter(|x| x.0 == key) {
        return Ok(Found { done: d.clone(), cached: true, ms: 0.0 });
    }
    let store: Option<Keep> = crate::keep::shared();
    let old = store.as_ref().and_then(|k| k.load(key, "p")).and_then(|b| thaw(&b));
    let cached = old.is_some();
    let (done, ms) = match old {
        Some(x) => x,
        None => {
            let t = std::time::Instant::now();
            let d = run()?;
            let ms = t.elapsed().as_secs_f64() * 1000.0;
            if let Some(k) = &store {
                k.save(key, "p", &freeze(&d, ms));
            }
            (d, ms)
        }
    };
    let done = Arc::new(done);
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = Some((key, done.clone()));
    Ok(Found { done, cached, ms })
}
