mod build;
mod cli;
mod export;
mod file;
mod ground;
mod index;
mod job;
mod kind;
mod lay;
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub mod live;
mod plain;
mod spec;
pub use cli::run;
pub use export::Ask;

use crate::script::Core;
use crate::stage::Stage;
use engine_api::{ApiError, Value};
use spec::Spec;
use std::collections::{BTreeMap, BTreeSet};

pub const INSIDE: &str = " inside";

#[derive(Default)]
pub struct Worlds {
    laid: BTreeMap<String, Vec<String>>,
    sent: Vec<Spec>,
}

fn names<'a>(l: impl Iterator<Item = &'a Spec>) -> Vec<String> {
    l.flat_map(|s| s.puts.keys().cloned()).collect::<BTreeSet<_>>().into_iter().collect()
}

pub fn call(core: &mut Core, a: &Value) -> Result<Value, ApiError> {
    if a["op"] == "here" {
        core.asked["worlds"] = a["worlds"].clone();
        return Ok(Value::Null);
    }
    let list = a["tiles"].as_array().map_or(&[][..], Vec::as_slice);
    let specs = crate::par::rows(list.len() as u32, &|i| Spec::read(&list[i as usize])).into_iter().collect::<Result<Vec<_>, _>>()?;
    if core.ctx.try_get::<Worlds>().is_none() {
        core.ctx.insert(Worlds::default());
    }
    if a["op"] != "lay" {
        core.ctx.get_mut::<Worlds>().sent.extend(specs);
        return Ok(Value::Null);
    }
    let kinds = job::kinds(core, crate::args::s(a, "world", ""), &names(specs.iter()), specs.first().map_or(1024, |s| s.texture))?;
    let mut w = core.ctx.remove::<Worlds>().unwrap_or_default();
    let out = lay::lay(&mut w, core.ctx.get_mut::<Stage>(), a, &specs, &kinds);
    core.ctx.insert(w);
    out
}
