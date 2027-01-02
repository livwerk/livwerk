use crate::guard::Watched;
use crate::{Started, bridge, string, throw};

pub(crate) fn say(scope: &v8::PinScope, text: &str) {
    match bridge(scope).try_borrow_mut() {
        Ok(mut b) => b.log(text),
        Err(_) => eprintln!("{text}"),
    }
}

fn native_call(scope: &mut v8::PinScope, args: v8::FunctionCallbackArguments, mut rv: v8::ReturnValue) {
    let (name, json) = (args.get(0).to_rust_string_lossy(scope), args.get(1).to_rust_string_lossy(scope));
    let watch = scope.get_slot::<Watched>().map(|w| w.0.clone());
    watch.iter().for_each(|w| w.pause());
    let out = bridge(scope).borrow_mut().call(&name, &json);
    rv.set(string(scope, &out).into());
    watch.iter().for_each(|w| w.go(!name.starts_with("__")));
}

fn native_log(scope: &mut v8::PinScope, args: v8::FunctionCallbackArguments, _: v8::ReturnValue) {
    let text = args.get(0).to_rust_string_lossy(scope);
    say(scope, &text);
}

fn native_now(scope: &mut v8::PinScope, _: v8::FunctionCallbackArguments, mut rv: v8::ReturnValue) {
    let ms = scope.get_slot::<Started>().map_or(0.0, |s| s.0.elapsed().as_secs_f64() * 1e3);
    rv.set(v8::Number::new(scope, ms).into());
}

fn native_heap(scope: &mut v8::PinScope, _: v8::FunctionCallbackArguments, mut rv: v8::ReturnValue) {
    let h = scope.get_heap_statistics();
    let text = format!("{{\"used\":{},\"total\":{},\"external\":{},\"malloced\":{}}}", h.used_heap_size(), h.total_heap_size(), h.external_memory(), h.malloced_memory());
    rv.set(string(scope, &text).into());
}

pub(crate) fn install(scope: &mut v8::PinScope, native: v8::Local<v8::Object>) -> Result<(), String> {
    macro_rules! put {
        ($name:literal, $f:path) => {
            let (key, f) = (string(scope, $name), v8::Function::new(scope, $f).ok_or("Cannot create host function")?);
            native.set(scope, key.into(), f.into());
        };
    }
    put!("call", native_call);
    put!("log", native_log);
    put!("now", native_now);
    put!("heap", native_heap);
    Ok(())
}
