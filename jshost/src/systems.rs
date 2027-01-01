use crate::{Arg, invoke_text, string, throw};
use std::cell::Cell;
use std::ffi::c_void;
use std::rc::Rc;

pub const MATH: &[&str] = &[
    "sin", "cos", "tan", "asin", "acos", "atan", "exp", "log", "tanh", "cbrt", "atan2", "pow", "sinf", "cosf", "tanf", "asinf", "acosf", "atanf", "expf", "logf", "tanhf", "cbrtf", "atan2f", "powf",
    "std_sinf", "std_cosf", "std_atan2f", "std_asinf",
];

pub trait Step {
    fn call(&mut self, name: &str, args_json: &str) -> String;
    fn call_pick(&mut self, name: &str, args_json: &str, _paths: &str) -> String {
        self.call(name, args_json)
    }
    fn rev(&mut self, _component: &str) -> Option<u64> {
        None
    }
    fn math(&mut self, op: usize, x: f64, y: f64) -> f64;
    fn log(&mut self, text: &str);
    fn bulk(&mut self, name: &str, _args_json: &str, _kind: u32, _data: &[u8]) -> Result<(u32, Vec<u8>), String> {
        Err(format!("Host lacks batch API {name}"))
    }
    fn local_get(&mut self, _keep: bool, component: &str) -> Result<*mut c_void, String> {
        Err(format!("Host lacks script object storage for {component}"))
    }
    fn local_put(&mut self, _keep: bool, component: &str, _held: engine_jsabi::Held) -> Result<(), String> {
        Err(format!("Host lacks script object storage for {component}"))
    }
}

pub(crate) struct MathNames(pub(crate) String);

pub(crate) struct Stepping(pub(crate) Option<*mut (dyn Step + 'static)>);

pub(crate) struct SystemFns {
    pub(crate) context: v8::Global<v8::Context>,
    pub(crate) system: v8::Global<v8::Function>,
    pub(crate) command: v8::Global<v8::Function>,
}

#[derive(Clone)]
pub struct Runner {
    pub(crate) raw: v8::UnsafeRawIsolatePtr,
    pub(crate) alive: Rc<Cell<bool>>,
}

impl Runner {
    pub fn alive(&self) -> bool {
        self.alive.get()
    }

    pub fn run(&self, name: &str, dt: f64, time: f64, step: &mut dyn Step) -> Result<(), String> {
        self.enter(step, false, &[Arg::Text(name), Arg::Num(dt), Arg::Num(time)]).map(drop)
    }

    pub fn command(&self, name: &str, args_json: &str, time: f64, step: &mut dyn Step) -> Result<String, String> {
        self.enter(step, true, &[Arg::Text(name), Arg::Text(args_json), Arg::Num(time)])
    }

    fn enter(&self, step: &mut dyn Step, command: bool, args: &[Arg]) -> Result<String, String> {
        if !self.alive.get() {
            return Err("Script environment closed".into());
        }
        let mut raw = self.raw;
        let isolate = unsafe { v8::Isolate::ref_from_raw_isolate_ptr_mut(&mut raw) };
        let Some((context, entry)) = isolate.get_slot::<SystemFns>().map(|f| (f.context.clone(), if command { f.command.clone() } else { f.system.clone() })) else {
            return Err("Script environment not ready".into());
        };
        v8::scope!(let scope, isolate);
        let context = v8::Local::new(scope, &context);
        let scope = &mut v8::ContextScope::new(scope, context);
        let ptr = unsafe { std::mem::transmute::<&mut (dyn Step + '_), *mut (dyn Step + 'static)>(step) };
        let before = scope.get_slot_mut::<Stepping>().and_then(|s| s.0.replace(ptr));
        let done = invoke_text(scope, &entry, args, command);
        if let Some(s) = scope.get_slot_mut::<Stepping>() {
            s.0 = before;
        }
        done
    }
}

fn current(scope: &v8::PinScope) -> Option<*mut (dyn Step + 'static)> {
    scope.get_slot::<Stepping>().and_then(|s| s.0)
}

pub(crate) fn in_step(scope: &v8::PinScope) -> bool {
    current(scope).is_some()
}

pub(crate) fn with_step<R>(scope: &v8::PinScope, f: impl FnOnce(&mut dyn Step) -> R) -> Option<R> {
    let ptr = current(scope)?;
    Some(f(unsafe { &mut *ptr }))
}

pub(crate) fn log_in_step(scope: &v8::PinScope, text: &str) -> bool {
    with_step(scope, |s| s.log(text)).is_some()
}

pub(crate) const OUTSIDE: &str = "step is only available during the active script system invocation; do not retain it";

pub(crate) fn native_step_call(scope: &mut v8::PinScope, args: v8::FunctionCallbackArguments, mut rv: v8::ReturnValue) {
    let (name, json) = (args.get(0).to_rust_string_lossy(scope), args.get(1).to_rust_string_lossy(scope));
    let paths = if args.get(2).is_string() { args.get(2).to_rust_string_lossy(scope) } else { String::new() };
    match with_step(scope, |s| if paths.is_empty() { s.call(&name, &json) } else { s.call_pick(&name, &json, &paths) }) {
        Some(out) => rv.set(string(scope, &out).into()),
        None => throw(scope, OUTSIDE),
    }
}

pub(crate) fn native_step_math(scope: &mut v8::PinScope, args: v8::FunctionCallbackArguments, mut rv: v8::ReturnValue) {
    let op = args.get(0).uint32_value(scope).unwrap_or(u32::MAX) as usize;
    let (x, y) = (args.get(1).number_value(scope).unwrap_or(f64::NAN), args.get(2).number_value(scope).unwrap_or(0.0));
    match with_step(scope, |s| s.math(op, x, y)) {
        Some(v) => rv.set(v8::Number::new(scope, v).into()),
        None => throw(scope, OUTSIDE),
    }
}

pub(crate) fn native_math_names(scope: &mut v8::PinScope, _: v8::FunctionCallbackArguments, mut rv: v8::ReturnValue) {
    let names = scope.get_slot::<MathNames>().map_or_else(|| MATH.join(","), |m| m.0.clone());
    rv.set(string(scope, &names).into());
}
