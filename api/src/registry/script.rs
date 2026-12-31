use super::bulk::{Bulk, Nums, run_bulk};
use super::callcost::{note, pick, tick};
use super::{ApiError, Command, Registry, System, SystemTime, call_in};
use crate::{Ctx, Doc, Field, Param, Phase, SaveFn, StateDef, Value, check_args, json};
use serde_json::Map;
use std::collections::{BTreeMap, BTreeSet};

pub trait ScriptHost {
    fn run(&mut self, step: &mut InStep, system: &str, dt: f64);
    fn command(&mut self, _step: &mut InStep, name: &str, _args: &Value) -> Result<Value, ApiError> {
        Err(ApiError::new("no_script", format!("这个宿主调不了脚本登记的命令 {name}")))
    }
}

pub struct InStep<'a> {
    pub ctx: &'a mut Ctx,
    pub(super) commands: &'a BTreeMap<&'static str, Command>,
    pub(super) states: &'a [StateDef],
    pub(super) bulks: &'a BTreeMap<&'static str, Bulk>,
}

impl InStep<'_> {
    pub fn call(&mut self, name: &str, args: &Value) -> Result<Value, ApiError> {
        if name == "state.read" {
            return self.read(args["component"].as_str().unwrap_or(""), args["entity"].as_str().unwrap_or("world"));
        }
        call_in(self.commands, self.ctx, name, args)
    }

    pub fn bulk(&mut self, name: &str, args: &Value, input: Option<Nums>) -> Result<Nums, ApiError> {
        let t0 = tick(self.ctx);
        let out = run_bulk(self.bulks, self.ctx, name, args, input);
        if t0.is_some() {
            let now = Some(std::time::Instant::now());
            note(self.ctx, &format!("bulk:{name}"), [t0, t0, now, now]);
        }
        out
    }

    pub fn read(&self, component: &str, entity: &str) -> Result<Value, ApiError> {
        let def = self.states.iter().find(|s| s.name == component).ok_or_else(|| ApiError::not_found(format!("没有状态组件 {component}")).hint("engine.schema 列出全部组件"))?;
        let mut doc = Doc::new();
        def.save_to(&*self.ctx, &mut doc);
        Ok(doc.entities.get(entity).and_then(|c| c.get(component)).cloned().unwrap_or(Value::Null))
    }

    pub fn call_json(&mut self, name: &str, args_json: &str) -> String {
        self.call_json_pick(name, args_json, "")
    }

    pub fn rev(&self, component: &str) -> u64 {
        self.ctx.try_get::<ScriptStore>().map_or(0, |s| s.rev(component))
    }

    pub fn call_json_pick(&mut self, name: &str, args_json: &str, paths: &str) -> String {
        let picked = (!paths.is_empty()).then(|| (name.to_string(), paths.split(',').map(|p| p.split('.').map(str::to_string).collect()).collect()));
        let outer = self.ctx.set_picked(picked);
        let t0 = tick(self.ctx);
        let args = serde_json::from_str::<Value>(if args_json.is_empty() { "null" } else { args_json });
        let t1 = t0.map(|_| std::time::Instant::now());
        let done = match args {
            Ok(args) => self.call(name, &args),
            Err(e) => Err(ApiError::new("bad_json", format!("参数不是合法 JSON:{e}"))),
        };
        let t2 = t0.map(|_| std::time::Instant::now());
        self.ctx.set_picked(outer);
        let done = match done {
            Ok(v) if !paths.is_empty() => {
                let split: Vec<Vec<&str>> = paths.split(',').map(|p| p.split('.').collect()).collect();
                Ok(pick(&v, &split.iter().map(Vec::as_slice).collect::<Vec<_>>()))
            }
            other => other,
        };
        let text = match done {
            Ok(v) => json!({ "ok": v }).to_string(),
            Err(e) => {
                let mut j = e.to_json();
                j["command"] = name.into();
                json!({ "err": j }).to_string()
            }
        };
        note(self.ctx, name, [t0, t1, t2, t0.map(|_| std::time::Instant::now())]);
        text
    }
}

#[derive(Default)]
pub struct ScriptStore {
    pub declared: BTreeSet<String>,
    state: BTreeMap<String, BTreeMap<String, Map<String, Value>>>,
    revs: BTreeMap<String, u64>,
    pub scratch: BTreeMap<String, Value>,
    pub keep: BTreeMap<String, Value>,
    pub local: super::Locals,
    pub views: BTreeMap<usize, (String, Value)>,
    pub orphans: BTreeMap<String, BTreeMap<String, Map<String, Value>>>,
    pub save_hooks: BTreeMap<String, super::hooks::SaveHook>,
}

impl ScriptStore {
    pub fn of_doc(doc: &Doc, name: &str) -> BTreeMap<String, Map<String, Value>> {
        doc.with(name).filter_map(|(id, v)| Some((id.clone(), v.as_object()?.clone()))).collect()
    }

    pub fn handover(ctx: &mut Ctx, name: &str, save: SaveFn) -> bool {
        if !ctx.try_get::<ScriptStore>().is_some_and(|s| s.declared.contains(name)) {
            return false;
        }
        let mut doc = Doc::new();
        save(ctx, &mut doc);
        let store = ctx.get_mut::<ScriptStore>();
        store.adopt(name, ScriptStore::of_doc(&doc, name));
        store.drop_scratch(name);
        true
    }

    pub fn drop_scratch(&mut self, name: &str) {
        self.scratch.remove(name);
        self.local.clear(false, name);
    }

    pub fn drop_keep(&mut self, name: &str) {
        self.keep.remove(name);
        self.local.clear(true, name);
    }

    pub fn adopt(&mut self, name: &str, data: BTreeMap<String, Map<String, Value>>) {
        *self.state_mut(name) = data;
        if self.state.get(name).is_some_and(BTreeMap::is_empty) {
            self.state.remove(name);
        }
    }

    pub fn state(&self, name: &str) -> Option<&BTreeMap<String, Map<String, Value>>> {
        self.state.get(name)
    }

    pub fn state_mut(&mut self, name: &str) -> &mut BTreeMap<String, Map<String, Value>> {
        *self.revs.entry(name.to_string()).or_default() += 1;
        self.state.entry(name.to_string()).or_default()
    }

    pub fn tidy(&mut self, name: &str) {
        if let Some(entities) = self.state.get_mut(name) {
            entities.retain(|_, f| !f.is_empty());
            if entities.is_empty() {
                self.state.remove(name);
            }
        }
    }

    pub fn rev(&self, name: &str) -> u64 {
        self.revs.get(name).copied().unwrap_or(0)
    }
}

fn no_save(_: &Ctx, _: &mut Doc) {}

fn no_load(_: &mut Ctx, _: &Doc) -> Result<(), ApiError> {
    Ok(())
}

fn no_system(_: &mut Ctx, _: f64) {}

fn no_handler(_: &mut Ctx, _: &Value) -> Result<Value, ApiError> {
    Err(ApiError::new("internal", "脚本登记的命令不该走到占位的处理函数"))
}

pub(super) fn bare(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

impl Registry {
    pub(super) fn intern(&mut self, s: &str) -> &'static str {
        if let Some(have) = self.interned.get(s) {
            return *have;
        }
        let kept: &'static str = Box::leak(s.to_string().into_boxed_str());
        self.interned.insert(kept);
        kept
    }

    pub fn set_script_host(&mut self, host: Option<Box<dyn ScriptHost>>) {
        self.script_host = host;
    }

    pub fn script_system(&mut self, phase: Phase, order: i32, name: &str, replace: bool) -> Result<(), ApiError> {
        if phase > Phase::Camera {
            return Err(ApiError::bad_args(format!("脚本系统不能登记在 {} 阶段", phase.name())).hint("能用的阶段:Input、Flow、Animate、PoseFix、PhysLayer、PoseDrive、Jiggle、Contact、Prepare、Camera"));
        }
        let mut parts = name.split('.');
        if !(parts.next().is_some_and(bare) && parts.next().is_some_and(bare) && parts.all(bare)) {
            return Err(ApiError::bad_args(format!("系统名 {name:?} 要写成 模块.动作(字母、数字、_、-),模块名和它的状态组件同名")));
        }
        if let Some(native) = self.systems.iter_mut().find(|s| s.name == name && !s.script) {
            if !replace {
                return Err(ApiError::new("exists", format!("已经有一个不是脚本登记的系统叫 {name}")).hint("要让脚本接过它,登记时写 replace: true"));
            }
            native.off = true;
        }
        self.systems.retain(|s| s.name != name || !s.script);
        let name = self.intern(name);
        self.systems.push(System { phase, order, name, run: no_system, script: true, off: false, time: SystemTime::default() });
        self.sorted = false;
        Ok(())
    }

    pub fn script_clear(&mut self) {
        self.systems.retain(|s| !s.script);
        self.commands.retain(|_, c| !c.script);
        (self.hooks.loads, self.hooks.gates) = Default::default();
    }

    pub fn script_systems(&self) -> Vec<(Phase, i32, &'static str)> {
        self.systems.iter().filter(|s| s.script).map(|s| (s.phase, s.order, s.name)).collect()
    }

    pub(super) fn script_state_decl(&mut self, spec: &Value) -> Result<(&'static str, Option<SaveFn>), ApiError> {
        let name = spec["name"].as_str().unwrap_or("");
        let doc = spec["doc"].as_str().unwrap_or("").trim();
        if !bare(name) || doc.is_empty() {
            return Err(ApiError::bad_args("声明状态要给 name(字母、数字、_、-)和 doc(一句说明)").with("got", spec.clone()));
        }
        if let Some(native) = self.states.iter_mut().find(|s| s.name == name && !s.script) {
            if spec["replace"].as_bool() != Some(true) {
                return Err(ApiError::new("exists", format!("已经有一个不是脚本声明的状态组件叫 {name}")).hint("要让脚本接过它,声明时写 replace: true"));
            }
            (native.script, native.taken) = (true, true);
            return Ok((native.name, Some(native.save)));
        }
        if let Some(taken) = self.states.iter().find(|s| s.name == name && s.taken) {
            return Ok((taken.name, None));
        }
        let mut fields = Vec::new();
        for f in spec["fields"].as_array().map(Vec::as_slice).unwrap_or_default() {
            let text = |k: &str| f[k].as_str().unwrap_or("").trim().to_string();
            let (path, ty, fdoc, example) = (text("path"), text("ty"), text("doc"), text("example"));
            if path.is_empty() || ty.is_empty() || fdoc.is_empty() || example.is_empty() {
                return Err(ApiError::bad_args(format!("状态 {name} 的字段要写全 path、ty、doc、example(都是字符串)")).with("got", f.clone()));
            }
            fields.push(Field { path: self.intern(&path), ty: self.intern(&ty), doc: self.intern(&fdoc), example: self.intern(&example) });
        }
        if fields.is_empty() {
            return Err(ApiError::bad_args(format!("状态 {name} 没写字段表(fields):没有自我说明的不许登记")));
        }
        let (name, doc) = (self.intern(name), self.intern(doc));
        let mut def = StateDef::new(name, doc, no_save, no_load);
        (def.script, def.exact, def.fields) = (true, spec["exact"].as_bool().unwrap_or(true), fields);
        match self.states.iter_mut().find(|s| s.name == name) {
            Some(slot) => *slot = def,
            None => self.states.push(def),
        }
        Ok((name, None))
    }

    pub fn script_command(&mut self, spec: &Value) -> Result<(), ApiError> {
        let text = |v: &Value, k: &str| v[k].as_str().unwrap_or("").trim().to_string();
        let (name, doc) = (text(spec, "name"), text(spec, "doc"));
        let mut parts = name.split('.');
        if !(parts.next().is_some_and(bare) && parts.next().is_some_and(bare) && parts.all(bare)) || doc.is_empty() {
            return Err(ApiError::bad_args("登记命令要给 name(模块.动作:字母、数字、_、-)和 doc(一句说明)").with("got", spec.clone()));
        }
        if self.commands.get(name.as_str()).is_some_and(|c| !c.script) && spec["replace"].as_bool() != Some(true) {
            return Err(ApiError::new("exists", format!("已经有一条不是脚本登记的命令叫 {name}")).hint("要让脚本接过它,登记时写 replace: true"));
        }
        let mut params = Vec::new();
        for p in spec["args"].as_array().map(Vec::as_slice).unwrap_or_default() {
            let (pname, ty, pdoc) = (text(p, "name"), text(p, "ty"), text(p, "doc"));
            if !bare(&pname) || ty.is_empty() || pdoc.is_empty() {
                return Err(ApiError::bad_args(format!("命令 {name} 的参数要写全 name、ty、doc")).with("got", p.clone()));
            }
            let default = p.get("default").filter(|d| !d.is_null()).map(|d| d.as_str().map_or_else(|| d.to_string(), str::to_string));
            params.push(Param { name: self.intern(&pname), ty: self.intern(&ty), default: default.map(|d| self.intern(&d)), doc: self.intern(&pdoc) });
        }
        let name = self.intern(&name);
        if self.commands.get(name).is_some_and(|c| !c.script) {
            self.taken_commands.insert(name);
        }
        let strict = params.is_empty();
        let aside = spec["aside"].as_bool() == Some(true);
        let cmd = Command { name, doc: self.intern(&doc), handler: no_handler, params, returns: self.intern(&text(spec, "returns")), readonly: spec["readonly"].as_bool() == Some(true) || aside, open: false, strict, fresh: spec["fresh"].as_bool() == Some(true), aside, example: self.intern(&text(spec, "example")), inner: false, script: true, plugin: "" };
        self.commands.insert(name, cmd);
        Ok(())
    }

    pub fn is_script_command(&self, name: &str) -> bool {
        self.commands.get(name).is_some_and(|c| c.script)
    }

    pub fn call_script(&mut self, ctx: &mut Ctx, name: &str, args: &Value) -> Result<Value, ApiError> {
        let Registry { commands, script_host, states, bulks, .. } = self;
        let c = commands.get(name).filter(|c| c.script).ok_or_else(|| ApiError::not_found(format!("没有脚本登记的命令 {name}")))?;
        check_args(c, args)?;
        let host = script_host.as_mut().ok_or_else(|| ApiError::new("no_script", format!("{name} 是脚本登记的命令,但现在没有脚本宿主")))?;
        host.command(&mut InStep { ctx, commands, states, bulks }, name, args)
    }

    pub fn was_taken(&self, name: &str) -> bool {
        self.taken_commands.contains(name)
    }
}
