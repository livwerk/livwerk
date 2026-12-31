use super::script::bare;
use super::{ApiError, InStep, Registry};
use crate::{Ctx, Doc, ScriptStore, Value, ViewDef};

pub const MAX: usize = 16;

pub(super) struct ScriptView {
    pub name: &'static str,
    pub num: Value,
}

fn slot<const N: usize>(ctx: &Ctx, _: &Value, doc: &mut Doc) {
    if let Some((name, v)) = ctx.try_get::<ScriptStore>().and_then(|s| s.views.get(&N)).filter(|(_, v)| !v.is_null()) {
        doc.put("world", &[name.as_str()], v.clone());
    }
}

const SLOTS: [fn(&Ctx, &Value, &mut Doc); MAX] =
    [slot::<0>, slot::<1>, slot::<2>, slot::<3>, slot::<4>, slot::<5>, slot::<6>, slot::<7>, slot::<8>, slot::<9>, slot::<10>, slot::<11>, slot::<12>, slot::<13>, slot::<14>, slot::<15>];

impl Registry {
    pub fn script_view(&mut self, spec: &Value) -> Result<(), ApiError> {
        let (name, doc) = (spec["name"].as_str().unwrap_or(""), spec["doc"].as_str().unwrap_or("").trim());
        if !bare(name) || doc.is_empty() {
            return Err(ApiError::bad_args("登记视图要给 name(字母、数字、_、-)和 doc(一句说明)").with("got", spec.clone()));
        }
        if let Some(v) = self.script_views.iter_mut().find(|v| v.name == name) {
            v.num = spec["num"].clone();
            return Ok(());
        }
        let i = self.script_views.len();
        if i >= MAX {
            return Err(ApiError::new("too_many", format!("脚本登记的视图至多 {MAX} 个")));
        }
        let name = self.intern(name);
        match self.views.iter_mut().find(|v| v.name == name) {
            Some(_) if spec["replace"].as_bool() != Some(true) => return Err(ApiError::new("exists", format!("已经有一个不是脚本登记的视图叫 {name}")).hint("要让脚本接过它,登记时写 replace: true")),
            Some(v) => v.build = SLOTS[i],
            None => {
                let doc = self.intern(doc);
                self.views.push(ViewDef { name, doc, build: SLOTS[i] });
            }
        }
        self.script_views.push(ScriptView { name, num: spec["num"].clone() });
        Ok(())
    }

    pub fn script_views(&self) -> impl Iterator<Item = (usize, &'static str, &Value)> {
        self.script_views.iter().enumerate().map(|(i, v)| (i, v.name, &v.num))
    }

    pub fn call_script_view(&mut self, ctx: &mut Ctx, name: &str, args: &Value) -> Result<Value, ApiError> {
        let Registry { commands, script_host, states, bulks, .. } = self;
        let host = script_host.as_mut().ok_or_else(|| ApiError::new("no_script", format!("{name} 是脚本登记的视图,但现在没有脚本宿主")))?;
        host.command(&mut InStep { ctx, commands, states, bulks }, &format!("view:{name}"), args)
    }
}
