mod bulk;

mod guard;
mod library;
mod local;
mod modules;
mod natives;
mod systems;

pub use systems::{MATH, Runner, Step};

pub use guard::Stuck;
pub use library::{Book, Form};
pub use modules::tidy;
use modules::{Modules, load_module};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Once;
use std::time::{Duration, Instant};

pub trait Bridge {
    fn call(&mut self, name: &str, args_json: &str) -> String;
    fn blob_put(&mut self, id: &str, bytes: Vec<u8>);
    fn blob_take(&mut self, id: &str) -> Option<Vec<u8>>;
    fn read_file(&mut self, path: &str) -> Result<Vec<u8>, String>;
    fn info(&mut self) -> String;
    fn log(&mut self, text: &str);
    fn system_add(&mut self, _phase: &str, _order: i32, _name: &str, _replace: bool) -> Result<(), String> {
        Err("这个宿主不支持脚本系统".into())
    }
    fn system_gate(&mut self, _name: &str, _events: &str) -> Result<(), String> {
        Ok(())
    }
    fn command_add(&mut self, _spec_json: &str) -> Result<(), String> {
        Err("这个宿主不支持脚本登记命令".into())
    }
    fn state_add(&mut self, _spec_json: &str) -> Result<(), String> {
        Err("这个宿主不支持脚本声明世界状态".into())
    }
    fn view_add(&mut self, _spec_json: &str) -> Result<(), String> {
        Err("这个宿主不支持脚本登记视图".into())
    }
    fn systems_clear(&mut self) {}
    fn module(&mut self, _spec: &str, _from: &Path) -> Option<Result<(PathBuf, String), String>> {
        None
    }
    fn source(&mut self, _path: &Path) -> Option<Result<String, String>> {
        None
    }
    fn linked(&mut self) -> Result<(), String> {
        Ok(())
    }
    fn library(&mut self, _spec: &str, _from: &Path, _common: bool) -> Option<Result<Book, String>> {
        None
    }
    fn shelf(&mut self) -> String {
        "undefined".into()
    }
}

type Shared = Rc<RefCell<Box<dyn Bridge>>>;

struct Started(Instant);

pub struct Js {
    context: v8::Global<v8::Context>,
    frame: v8::Global<v8::Function>,
    events: v8::Global<v8::Function>,
    start: v8::Global<v8::Function>,
    reload: v8::Global<v8::Function>,
    bridge: Shared,
    alive: Rc<Cell<bool>>,
    isolate: v8::OwnedIsolate,
}

impl Drop for Js {
    fn drop(&mut self) {
        self.alive.set(false);
    }
}

fn string<'s>(scope: &mut v8::PinScope<'s, '_>, text: &str) -> v8::Local<'s, v8::String> {
    v8::String::new(scope, text).unwrap_or_else(|| v8::String::empty(scope))
}

fn throw(scope: &mut v8::PinScope, text: &str) {
    let msg = string(scope, text);
    let error = v8::Exception::error(scope, msg);
    scope.throw_exception(error);
}

fn bridge(scope: &v8::PinScope) -> Shared {
    scope.get_slot::<Shared>().expect("宿主没放 Bridge").clone()
}

fn describe(scope: &mut v8::PinScope, value: v8::Local<v8::Value>) -> String {
    if let Ok(object) = v8::Local::<v8::Object>::try_from(value) {
        let key = string(scope, "stack");
        if let Some(stack) = object.get(scope, key.into()).filter(|s| s.is_string()) {
            return stack.to_rust_string_lossy(scope);
        }
    }
    value.to_rust_string_lossy(scope)
}

fn failure(tc: &mut v8::PinnedRef<'_, v8::TryCatch<v8::HandleScope>>) -> String {
    if tc.has_terminated() {
        tc.cancel_terminate_execution();
        let watch = tc.get_slot::<guard::Watched>().map(|w| w.0.clone());
        return watch.and_then(|w| w.why()).unwrap_or_else(|| "脚本被停下了".into());
    }
    let Some(exception) = tc.exception() else { return "脚本出错(没有异常对象)".into() };
    let text = describe(tc, exception);
    match tc.message() {
        Some(m) => {
            match m.get_script_resource_name(tc).filter(|s| s.is_string()).map(|s| s.to_rust_string_lossy(tc)) {
                Some(file) => format!("{text}\n(在 {file} 第 {} 行)", m.get_line_number(tc).unwrap_or(0)),
                None => text,
            }
        }
        None => text,
    }
}

extern "C" fn on_reject(msg: v8::PromiseRejectMessage) {
    if msg.get_event() != v8::PromiseRejectEvent::PromiseRejectWithNoHandler {
        return;
    }
    v8::callback_scope!(unsafe scope, &msg);
    let Some(value) = msg.get_value() else { return };
    v8::scope!(let scope, scope);
    let text = describe(scope, value);
    natives::say(scope, &format!("[脚本] 没人接的 Promise 出错:{text}"));
}

fn run(scope: &mut v8::PinScope, code: &str, name: &str) -> Result<(), String> {
    run_value(scope, code, name).map(drop)
}

fn run_value(scope: &mut v8::PinScope, code: &str, name: &str) -> Result<Option<v8::Global<v8::Function>>, String> {
    v8::tc_scope!(let tc, scope);
    let (code, name) = (string(tc, code), string(tc, name));
    let origin = v8::ScriptOrigin::new(tc, name.into(), 0, 0, false, 0, None, false, false, false, None);
    match v8::Script::compile(tc, code, Some(&origin)).and_then(|s| s.run(tc)) {
        Some(v) => Ok(v8::Local::<v8::Function>::try_from(v).ok().map(|f| v8::Global::new(tc, f))),
        None => Err(failure(tc)),
    }
}

fn global_fn(scope: &mut v8::PinScope, name: &str) -> Result<v8::Global<v8::Function>, String> {
    let key = string(scope, name);
    let found = scope.get_current_context().global(scope).get(scope, key.into()).and_then(|v| v8::Local::<v8::Function>::try_from(v).ok());
    found.map(|f| v8::Global::new(scope, f)).ok_or_else(|| format!("前置脚本没有定义 {name}"))
}

fn invoke(scope: &mut v8::PinScope, f: &v8::Global<v8::Function>, args: &[Arg]) -> Result<(), String> {
    invoke_text(scope, f, args, false).map(drop)
}

fn invoke_text(scope: &mut v8::PinScope, f: &v8::Global<v8::Function>, args: &[Arg], want: bool) -> Result<String, String> {
    v8::tc_scope!(let tc, scope);
    let f = v8::Local::new(tc, f);
    let args: Vec<v8::Local<v8::Value>> = args
        .iter()
        .map(|a| match a {
            Arg::Num(x) => v8::Number::new(tc, *x).into(),
            Arg::Text(t) => string(tc, t).into(),
            Arg::Value(v) => v8::Local::new(tc, v),
        })
        .collect();
    let this = v8::undefined(tc).into();
    match f.call(tc, this, &args) {
        Some(v) if want => Ok(v.to_rust_string_lossy(tc)),
        Some(_) => Ok(String::new()),
        None => Err(failure(tc)),
    }
}

enum Arg<'a> {
    Num(f64),
    Text(&'a str),
    Value(v8::Global<v8::Value>),
}

pub fn default_boot() -> Vec<(&'static str, String)> {
    let shared = format!("globalThis.__scripts = (() => {{ \"use strict\";\n{}\nreturn {{ EngineError, toArgs, makeScripts }};\n}})();", concat!("\n", include_str!("../../ts/engine/step.js")).replace("\nexport ", "\n"));
    let mut out = vec![("engine:step.js", shared), ("engine:prelude.js", include_str!("prelude.js").to_string())];
    if std::env::var("ENGINE_PICK_FAST").is_ok_and(|v| v == "1") {
        out.push(("engine:pick_fast", "globalThis.__pickFast(true);".to_string()));
    }
    out
}

impl Js {
    pub fn new(bridge: Box<dyn Bridge>) -> Result<Js, String> {
        let boot = default_boot();
        let pairs: Vec<(&str, &str)> = boot.iter().map(|(n, c)| (*n, c.as_str())).collect();
        Js::boot(bridge, &pairs, &MATH.join(","))
    }

    pub fn boot(bridge: Box<dyn Bridge>, boot: &[(&str, &str)], math: &str) -> Result<Js, String> {
        static INIT: Once = Once::new();
        INIT.call_once(|| {
            v8::V8::initialize_platform(v8::new_default_platform(0, false).make_shared());
            v8::V8::initialize();
        });
        let mut isolate = v8::Isolate::new(v8::CreateParams::default().heap_limits(0, 6 << 30).array_buffer_allocator(guard::allocator()));
        let shared: Shared = Rc::new(RefCell::new(bridge));
        isolate.set_slot(shared.clone());
        isolate.set_slot(Modules::default());
        isolate.set_slot(Started(Instant::now()));
        isolate.set_slot(systems::Stepping(None));
        isolate.set_slot(local::Owner::next());
        isolate.set_slot(systems::MathNames(math.to_string()));
        isolate.set_promise_reject_callback(on_reject);
        isolate.set_host_initialize_import_meta_object_callback(modules::meta);
        let (context, frame, events, start, reload) = {
            v8::scope!(let scope, &mut isolate);
            let context = v8::Context::new(scope, Default::default());
            let scope = &mut v8::ContextScope::new(scope, context);
            let native = v8::Object::new(scope);
            natives::install(scope, native)?;
            let key = string(scope, "__native");
            context.global(scope).set(scope, key.into(), native.into());
            for (name, code) in boot {
                run(scope, code, name)?;
            }
            let fns = systems::SystemFns { context: v8::Global::new(scope, context), system: global_fn(scope, "__system")?, command: global_fn(scope, "__command")? };
            scope.set_slot(fns);
            let home = guard::Home(v8::Global::new(scope, context));
            scope.set_slot(home);
            (v8::Global::new(scope, context), global_fn(scope, "__frame")?, global_fn(scope, "__events")?, global_fn(scope, "__start")?, global_fn(scope, "__reload")?)
        };
        Ok(Js { context, frame, events, start, reload, bridge: shared, alive: Rc::new(Cell::new(true)), isolate })
    }

    pub fn guard(&mut self, limit: Duration, room: usize, tell: fn(&Stuck) -> String) {
        guard::guard(&mut self.isolate, limit, room, tell);
    }

    pub fn runner(&self) -> Runner {
        Runner { raw: unsafe { self.isolate.as_raw_isolate_ptr() }, alive: self.alive.clone() }
    }

    fn enter<R>(&mut self, f: impl FnOnce(&mut v8::PinScope) -> R) -> R {
        let watch = self.isolate.get_slot::<guard::Watched>().map(|w| w.0.clone());
        watch.iter().for_each(|w| w.enter());
        let out = {
            v8::scope!(let scope, &mut self.isolate);
            let context = v8::Local::new(scope, &self.context);
            let scope = &mut v8::ContextScope::new(scope, context);
            f(scope)
        };
        watch.iter().for_each(|w| w.leave());
        out
    }

    fn report(&mut self, what: &str, done: Result<(), String>) {
        if let Err(e) = done {
            self.bridge.borrow_mut().log(&format!("[脚本] {what}出错:{e}"));
        }
    }

    pub fn load(&mut self, entry: &Path) -> Result<(), String> {
        let entry = std::path::absolute(entry).map_err(|e| format!("入口模块的路径不对 {}:{e}", entry.display()))?;
        let start = self.start.clone();
        self.enter(|scope| {
            let exports = load_module(scope, &entry)?;
            invoke(scope, &start, &[Arg::Value(exports)])
        })
    }

    pub fn main(&mut self, path: &Path) {
        let path = tidy(&std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()));
        if let Some(m) = self.isolate.get_slot_mut::<Modules>() {
            m.main = Some(path);
        }
    }

    pub fn import(&mut self, entry: &Path) -> Result<(), String> {
        let entry = std::path::absolute(entry).map_err(|e| format!("模块的路径不对 {}:{e}", entry.display()))?;
        self.enter(|scope| load_module(scope, &entry).map(|_| ()))
    }

    pub fn reload(&mut self, entry: &Path) -> Result<(), String> {
        let entry = std::path::absolute(entry).map_err(|e| format!("入口模块的路径不对 {}:{e}", entry.display()))?;
        let reload = self.reload.clone();
        self.enter(|scope| {
            let old = scope.get_slot_mut::<Modules>().map(std::mem::take).unwrap_or_default();
            let exports = match load_module(scope, &entry) {
                Ok(e) => e,
                Err(e) => {
                    scope.set_slot(old);
                    return Err(e);
                }
            };
            invoke(scope, &reload, &[Arg::Value(exports)])
        })
    }

    pub fn eval(&mut self, code: &str) -> Result<String, String> {
        self.enter(|scope| {
            v8::tc_scope!(let tc, scope);
            let (text, name) = (string(tc, code), string(tc, "engine:eval"));
            let origin = v8::ScriptOrigin::new(tc, name.into(), 0, 0, false, 0, None, false, false, false, None);
            match v8::Script::compile(tc, text, Some(&origin)).and_then(|s| s.run(tc)) {
                Some(v) => Ok(v.to_rust_string_lossy(tc)),
                None => Err(failure(tc)),
            }
        })
    }

    pub fn files(&self) -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = self.isolate.get_slot::<Modules>().map(|m| m.by_path.keys().cloned().collect()).unwrap_or_default();
        out.sort();
        out
    }

    pub fn frame(&mut self, dt: f64, frame_ms: f64, engine_ms: f64) {
        let f = self.frame.clone();
        let done = self.enter(|scope| invoke(scope, &f, &[Arg::Num(dt), Arg::Num(frame_ms), Arg::Num(engine_ms)]));
        self.report("帧回调", done);
    }

    pub fn events(&mut self, json: &str) {
        let f = self.events.clone();
        let done = self.enter(|scope| invoke(scope, &f, &[Arg::Text(json)]));
        self.report("派发事件", done);
    }
}
