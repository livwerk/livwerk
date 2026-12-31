use super::{InStep, ScriptStore};
use crate::ApiError;
use std::any::Any;
use std::collections::BTreeMap;

#[derive(Default)]
pub struct Locals {
    scratch: BTreeMap<String, Option<Box<dyn Any>>>,
    keep: BTreeMap<String, Option<Box<dyn Any>>>,
}

impl Locals {
    pub fn slot(&mut self, keep: bool, component: &str) -> &mut Option<Box<dyn Any>> {
        let map = if keep { &mut self.keep } else { &mut self.scratch };
        map.entry(component.to_string()).or_default()
    }

    pub fn clear(&mut self, keep: bool, component: &str) {
        let map = if keep { &mut self.keep } else { &mut self.scratch };
        map.remove(component);
    }
}

impl InStep<'_> {
    pub fn local(&mut self, keep: bool, component: &str) -> Result<&mut Option<Box<dyn Any>>, ApiError> {
        let store = self.ctx.get_mut::<ScriptStore>();
        if !store.declared.contains(component) {
            return Err(ApiError::not_found(format!("没有脚本声明的状态组件 {component}")).hint("业务层先 engine.state({name, doc, fields}) 声明"));
        }
        Ok(store.local.slot(keep, component))
    }
}
