use crate::{AfterSystem, Ctx, DeformChainInfo, DeformCpuFn, DeformStageInfo, Param, Phase, StateDef, ViewDef};
use serde_json::{Value, json};
use std::collections::BTreeMap;

mod bulk;
mod callcost;
mod error;
mod hooks;
mod local;
mod run;
mod script;
mod view;

pub use bulk::{BATCH, Bulk, BulkFn, Nums, exact32, want_f32, want_f64};
pub use callcost::CallCost;
pub use error::ApiError;
pub use local::Locals;
use run::call_in;
pub use script::{InStep, ScriptHost, ScriptStore};
pub(crate) use hooks::{script_load, script_save};
pub use hooks::{GateProbe, SaveHook};

pub type Handler = fn(&mut Ctx, &Value) -> Result<Value, ApiError>;

pub struct Command {
    pub name: &'static str,
    pub doc: &'static str,
    pub handler: Handler,
    pub params: Vec<Param>,
    pub returns: &'static str,
    pub readonly: bool,
    pub open: bool,
    pub strict: bool,
    pub fresh: bool,
    pub aside: bool,
    pub example: &'static str,
    pub inner: bool,
    pub script: bool,
    pub plugin: &'static str,
}

impl Command {
    pub fn arg(&mut self, name: &'static str, ty: &'static str, doc: &'static str) -> &mut Command {
        self.params.push(Param { name, ty, default: None, doc });
        self
    }
    pub fn opt(&mut self, name: &'static str, ty: &'static str, default: &'static str, doc: &'static str) -> &mut Command {
        self.params.push(Param { name, ty, default: Some(default), doc });
        self
    }
    pub fn ret(&mut self, ty: &'static str) -> &mut Command {
        self.returns = ty;
        self
    }
    pub fn example(&mut self, args_json: &'static str) -> &mut Command {
        self.example = args_json;
        self
    }
    pub fn readonly(&mut self) -> &mut Command {
        self.readonly = true;
        self
    }
    pub fn fresh(&mut self) -> &mut Command {
        self.fresh = true;
        self
    }
    pub fn aside(&mut self) -> &mut Command {
        (self.readonly, self.aside) = (true, true);
        self
    }
    pub fn open(&mut self) -> &mut Command {
        self.open = true;
        self
    }
    pub fn inner(&mut self) -> &mut Command {
        self.inner = true;
        self
    }
    pub fn no_args(&mut self) -> &mut Command {
        self.strict = true;
        self
    }
}

pub type SystemFn = fn(&mut Ctx, f64);

pub struct System {
    pub phase: Phase,
    pub order: i32,
    pub name: &'static str,
    pub run: SystemFn,
    pub script: bool,
    pub off: bool,
    pub time: SystemTime,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SystemTime {
    pub last: f64,
    pub sum: f64,
    pub avg: f64,
    pub max: f64,
    pub calls: u64,
}

pub mod deform_order {
    pub const MORPH: i32 = 100;
    pub const DYN: i32 = 150;
    pub const SKIN: i32 = 200;
    pub const SOFT_BODY: i32 = 300;
    pub const SOFT_CONTACT: i32 = 400;
    pub const GAME: i32 = 500;
    pub const TESSELLATE: i32 = 900;
}

#[derive(Clone, Debug)]
pub struct DeformStage {
    pub name: &'static str,
    pub order: i32,
    pub wgsl: String,
    pub params: u32,
}

pub trait Plugin {
    fn name(&self) -> &'static str;
    fn register(&self, reg: &mut Registry, ctx: &mut Ctx);
}

#[derive(Default)]
pub struct Registry {
    commands: BTreeMap<&'static str, Command>,
    systems: Vec<System>,
    deform: Vec<DeformStage>,
    deform_cpu: Vec<(&'static str, DeformCpuFn)>,
    plugins: Vec<&'static str>,
    registering: &'static str,
    states: Vec<StateDef>,
    views: Vec<ViewDef>,
    inits: Vec<fn(&mut Ctx)>,
    clock: Option<fn() -> f64>,
    after_system: Option<AfterSystem>,
    sorted: bool,
    script_views: Vec<view::ScriptView>,
    script_host: Option<Box<dyn ScriptHost>>,
    interned: std::collections::BTreeSet<&'static str>,
    taken_commands: std::collections::BTreeSet<&'static str>,
    bulks: BTreeMap<&'static str, Bulk>,
    hooks: hooks::ScriptHooks,
}

impl Registry {
    pub fn new() -> Registry {
        Registry::default()
    }

    pub fn add_plugin(&mut self, p: &dyn Plugin, ctx: &mut Ctx) {
        self.plugins.push(p.name());
        let n = self.inits.len();
        self.registering = p.name();
        p.register(self, ctx);
        self.registering = "";
        for f in &self.inits[n..] {
            f(ctx);
        }
        ctx.insert(self.deform_info());
    }

    pub fn init(&mut self, f: fn(&mut Ctx)) {
        self.inits.push(f);
    }

    pub fn new_ctx(&self) -> Ctx {
        let mut ctx = Ctx::new();
        for f in &self.inits {
            f(&mut ctx);
        }
        ctx.insert(self.deform_info());
        ctx
    }

    pub fn plugins(&self) -> &[&'static str] {
        &self.plugins
    }

    pub fn command(&mut self, name: &'static str, doc: &'static str, handler: Handler) -> &mut Command {
        assert!(!self.commands.contains_key(name), "粗接口命令重名:{name}");
        self.commands.entry(name).or_insert(Command { name, doc, handler, params: Vec::new(), returns: "", readonly: false, open: false, strict: false, fresh: false, aside: false, example: "", inner: false, script: false, plugin: self.registering })
    }

    pub fn command_info(&self, name: &str) -> Option<&Command> {
        self.commands.get(name)
    }

    pub fn system(&mut self, phase: Phase, order: i32, name: &'static str, run: SystemFn) {
        self.systems.push(System { phase, order, name, run, script: false, off: false, time: SystemTime::default() });
        self.sorted = false;
    }

    pub fn state(&mut self, def: StateDef) {
        assert!(!self.states.iter().any(|s| s.name == def.name), "状态组件重名:{}", def.name);
        assert!(!def.doc.is_empty() && !def.fields.is_empty(), "状态组件 {} 没写说明或字段表(StateDef::field):没有自我说明的不许登记", def.name);
        assert!(def.fields.iter().all(|f| !f.doc.is_empty() && !f.ty.is_empty() && !f.example.is_empty()), "状态组件 {} 有字段缺类型 / 说明 / 例子", def.name);
        self.states.push(def);
    }

    pub fn states(&self) -> &[StateDef] {
        &self.states
    }

    pub fn view(&mut self, def: ViewDef) {
        assert!(!self.views.iter().any(|s| s.name == def.name), "视图重名:{}", def.name);
        assert!(!def.doc.is_empty(), "视图 {} 没写说明", def.name);
        self.views.push(def);
    }

    pub fn views(&self) -> &[ViewDef] {
        &self.views
    }

    pub fn set_clock(&mut self, now_ms: fn() -> f64) {
        self.clock = Some(now_ms);
    }

    pub fn set_after_system(&mut self, hook: Option<AfterSystem>) {
        self.after_system = hook;
    }

    pub fn system_times(&self) -> Vec<(Phase, i32, &'static str, SystemTime)> {
        self.systems.iter().map(|s| (s.phase, s.order, s.name, s.time)).collect()
    }

    pub fn reset_times(&mut self) {
        self.systems.iter_mut().for_each(|s| s.time = SystemTime::default());
    }

    pub fn audit(&self) -> Vec<String> {
        let mut out = crate::migrate::audit(&self.states);
        for s in &self.systems {
            let module = s.name.split('.').next().unwrap_or(s.name);
            if !self.states.iter().any(|d| d.name == module || d.covers.contains(&module)) && !self.views.iter().any(|d| d.name == module) {
                out.push(format!("系统 {} 的模块 {module} 没有登记状态组件或视图(Registry::state / view)", s.name));
            }
        }
        for c in self.commands.values() {
            if c.params.is_empty() && !c.strict {
                out.push(format!("命令 {} 没写参数表(Command::arg / opt;没有参数的写 no_args)", c.name));
            } else if !c.params.is_empty() && c.example.is_empty() {
                out.push(format!("命令 {} 没给例子(Command::example)", c.name));
            }
            if c.doc.is_empty() || c.params.iter().any(|p| p.doc.is_empty() || p.ty.is_empty()) {
                out.push(format!("命令 {} 或它的某个参数没写说明 / 类型", c.name));
            }
        }
        out
    }

    pub fn deform_stage(&mut self, stage: DeformStage) {
        assert!(!self.deform.iter().any(|s| s.name == stage.name), "形变环节重名:{}", stage.name);
        self.deform.push(stage);
        self.deform.sort_by_key(|s| s.order);
    }

    pub fn deform_cpu(&mut self, stage: &'static str, f: DeformCpuFn) {
        assert!(!self.deform_cpu.iter().any(|(n, _)| *n == stage), "形变环节 {stage} 的 CPU 版登记了两次");
        self.deform_cpu.push((stage, f));
    }

    pub fn deform_info(&self) -> DeformChainInfo {
        DeformChainInfo { stages: self.deform.iter().map(|s| DeformStageInfo { name: s.name, order: s.order, cpu: self.deform_cpu.iter().find(|(n, _)| *n == s.name).map(|(_, f)| *f) }).collect() }
    }

    pub fn deform_stages(&self) -> &[DeformStage] {
        &self.deform
    }

    pub fn commands(&self) -> impl Iterator<Item = &Command> {
        self.commands.values()
    }

    pub fn call(&self, ctx: &mut Ctx, name: &str, args: &Value) -> Result<Value, ApiError> {
        call_in(&self.commands, ctx, name, args)
    }

    pub fn call_json(&self, ctx: &mut Ctx, name: &str, args_json: &str) -> String {
        let args: Value = match serde_json::from_str(if args_json.is_empty() { "null" } else { args_json }) {
            Ok(v) => v,
            Err(e) => return json!({"err": {"code": "bad_json", "msg": format!("参数不是合法 JSON:{e}"), "ctx": {"command": name, "args": args_json.chars().take(200).collect::<String>()}}}).to_string(),
        };
        match self.call(ctx, name, &args) {
            Ok(v) => json!({ "ok": v }).to_string(),
            Err(e) => json!({ "err": e.to_json() }).to_string(),
        }
    }
}
