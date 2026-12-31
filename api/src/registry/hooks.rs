use super::{ApiError, InStep, Registry, ScriptStore};
use crate::{Ctx, Doc, SaveFn, Value};
use serde_json::Map;
use std::collections::BTreeMap;

pub type SaveHook = fn(&Ctx, &str, &mut BTreeMap<String, Map<String, Value>>);
pub type GateProbe = fn(&Ctx, &str) -> bool;

#[derive(Default)]
pub(super) struct ScriptHooks {
    pub loads: Vec<&'static str>,
    pub gates: BTreeMap<&'static str, &'static str>,
    pub probe: Option<GateProbe>,
}

pub(super) fn gated(h: &ScriptHooks, ctx: &Ctx, system: &str, dt: f64) -> bool {
    match (h.gates.get(system), h.probe) {
        (Some(ty), Some(probe)) => dt <= 0.0 || !probe(ctx, ty),
        _ => false,
    }
}

pub(crate) fn script_save(ctx: &Ctx, doc: &mut Doc, name: &str) {
    let Some(store) = ctx.try_get::<ScriptStore>() else { return };
    let mut put = |data: &BTreeMap<String, Map<String, Value>>| {
        for (entity, fields) in data {
            for (key, v) in fields {
                doc.put(entity, &[name, key], v.clone());
            }
        }
    };
    match store.save_hooks.get(name) {
        Some(hook) => {
            let mut data = store.state(name).cloned().unwrap_or_default();
            hook(ctx, name, &mut data);
            put(&data);
        }
        None => put(store.state(name).unwrap_or(&BTreeMap::new())),
    }
}

pub(crate) fn script_load(ctx: &mut Ctx, doc: &Doc, name: &str) -> Result<(), ApiError> {
    let Some(store) = ctx.try_get_mut::<ScriptStore>() else { return Ok(()) };
    store.adopt(name, ScriptStore::of_doc(doc, name));
    store.drop_scratch(name);
    Ok(())
}

impl Registry {
    pub fn script_state(&mut self, spec: &Value) -> Result<(&'static str, Option<SaveFn>), ApiError> {
        let out = self.script_state_decl(spec)?;
        let loads = &mut self.hooks.loads;
        loads.retain(|n| *n != out.0);
        if spec["load"].as_bool() == Some(true) {
            loads.push(out.0);
        }
        Ok(out)
    }

    pub fn call_script_loads(&mut self, ctx: &mut Ctx) -> Result<(), ApiError> {
        let Registry { commands, script_host, states, bulks, hooks, .. } = self;
        let Some(host) = script_host.as_mut() else { return Ok(()) };
        for name in &hooks.loads {
            host.command(&mut InStep { ctx: &mut *ctx, commands, states, bulks }, &format!("load:{name}"), &Value::Null)?;
        }
        Ok(())
    }

    pub fn set_gate_probe(&mut self, probe: GateProbe) {
        self.hooks.probe = Some(probe);
    }

    pub fn script_system_gate(&mut self, system: &str, events: &str) -> Result<(), ApiError> {
        let Some(name) = self.systems.iter().find(|s| s.script && s.name == system).map(|s| s.name) else {
            return Err(ApiError::not_found(format!("没有脚本系统 {system}")).hint("先 engine.system 登记"));
        };
        if events.is_empty() {
            self.hooks.gates.remove(name);
        } else {
            let ty = self.intern(events);
            self.hooks.gates.insert(name, ty);
        }
        Ok(())
    }
}
