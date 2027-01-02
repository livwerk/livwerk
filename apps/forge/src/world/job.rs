use super::kind::Kind;
use crate::digest::{Hash, Sink};
use crate::script::Core;
#[cfg(not(target_arch = "wasm32"))]
use crate::stage::Stage;
use engine_api::ApiError;
#[cfg(not(target_arch = "wasm32"))]
use engine_api::{Value, json};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

static MADE: Mutex<BTreeMap<u128, Arc<Kind>>> = Mutex::new(BTreeMap::new());
#[cfg(not(target_arch = "wasm32"))]
const AT_ONCE: usize = 4;

pub fn source(core: &Core) -> u128 {
    let mut h = Hash::default();
    if let Some(k) = &core.keep {
        k.stamp(&mut h);
    }
    h.text(&format!("world-10 {} {:x} {:?} {}", crate::version::line(true), core.libs.mark(), core.vars, core.draft));
    h.end()
}

fn key(from: u128, world: &str, kind: &str) -> u128 {
    let mut h = Hash::default();
    h.text(&format!("{from:x}|{world}|{kind}"));
    h.end()
}

fn found(core: &Core, key: u128) -> Option<Arc<Kind>> {
    if let Some(k) = MADE.lock().ok().and_then(|m| m.get(&key).cloned()) {
        return Some(k);
    }
    let k = Arc::new(Kind::read(&core.keep.as_ref()?.load(key, "wk")?)?);
    MADE.lock().ok()?.insert(key, k.clone());
    Some(k)
}

#[cfg(not(target_arch = "wasm32"))]
fn made(src: &str, libs: &crate::pkg::Libs, (vars, draft, keep): (&serde_json::Map<String, Value>, bool, bool), world: &str, kind: &str, texture: u32) -> Result<Kind, String> {
    use std::cell::RefCell;
    use std::rc::Rc;
    let (reg, ctx) = crate::boot_with(&[]);
    let mut core = Core::new(reg, ctx);
    (core.quiet, core.terse, core.draft) = (true, true, draft);
    core.capture = Some(Vec::new());
    core.libs = libs.clone();
    core.vars = vars.clone();
    core.asked = json!({"render": false, "world": {"job": {"world": world, "kind": kind}}});
    core.keep = crate::keep::dir_default().filter(|_| keep).and_then(crate::keep::Keep::open);
    let core = Rc::new(RefCell::new(core));
    let mut js = crate::env::env(core.clone())?;
    crate::script::run_src(&mut js, &core, src).map_err(|e| format!("{kind}: {}", crate::runout::told(&core.borrow(), &e).msg))?;
    let mut c = core.borrow_mut();
    let k = Kind::take(c.ctx.get_mut::<Stage>(), texture, false).map_err(|e| format!("{kind}: {}", e.msg))?;
    if k.lods.is_empty() { Err(format!("{kind} made no geometry. Return its parts, or build it with livwerk.mesh commands")) } else { Ok(k) }
}

pub fn kinds(core: &mut Core, world: &str, names: &[String], texture: u32) -> Result<BTreeMap<String, Arc<Kind>>, ApiError> {
    let from = source(core);
    let mut out = BTreeMap::new();
    let mut need = Vec::new();
    for n in names {
        let k = key(from, world, n);
        match found(core, k) {
            Some(x) => drop(out.insert(n.clone(), x)),
            None => need.push((n.clone(), k)),
        }
    }
    if need.is_empty() {
        return Ok(out);
    }
    #[cfg(target_arch = "wasm32")]
    let _ = texture;
    #[cfg(target_arch = "wasm32")]
    return Err(ApiError::new("world_kinds", format!("These kinds have to be built first: {}", need.iter().map(|n| n.0.as_str()).collect::<Vec<_>>().join(", "))));
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::sync::atomic::Ordering::Relaxed;
        let (src, libs, vars, draft, keep) = (core.src.clone(), &core.libs, &core.vars, core.draft, core.keep.is_some());
        let quick = crate::surface::QUICK.load(Relaxed);
        if quick == 0 {
            crate::surface::QUICK.store(texture as _, Relaxed);
        }
        let done = engine_core_trace::par::rows(need.len() as u32, AT_ONCE, &|i| made(&src, libs, (vars, draft, keep), world, &need[i as usize].0, texture));
        crate::surface::QUICK.store(quick, Relaxed);
        for ((n, k), x) in need.into_iter().zip(done) {
            let x = Arc::new(x.map_err(|e| ApiError::new("world", e))?);
            store(core, k, &x);
            out.insert(n, x);
        }
        Ok(out)
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn store(core: &Core, key: u128, x: &Arc<Kind>) {
    if let Some(k) = &core.keep {
        k.save(key, "wk", &x.bytes());
    }
    if let Ok(mut m) = MADE.lock() {
        m.insert(key, x.clone());
    }
}

