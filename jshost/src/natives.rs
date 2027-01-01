use crate::guard::Watched;
use crate::{Started, bridge, string, systems, throw};

fn refuse_in_step(scope: &mut v8::PinScope, what: &str) -> bool {
    let inside = systems::in_step(scope);
    if inside {
        throw(scope, &format!("Cannot use {what} inside a script system during an engine step. Use the supplied step.call instead"));
    }
    inside
}

pub(crate) fn say(scope: &v8::PinScope, text: &str) {
    if systems::log_in_step(scope, text) {
        return;
    }
    match bridge(scope).try_borrow_mut() {
        Ok(mut b) => b.log(text),
        Err(_) => eprintln!("{text}"),
    }
}

fn native_call(scope: &mut v8::PinScope, args: v8::FunctionCallbackArguments, mut rv: v8::ReturnValue) {
    if refuse_in_step(scope, "engine.call") {
        return;
    }
    let (name, json) = (args.get(0).to_rust_string_lossy(scope), args.get(1).to_rust_string_lossy(scope));
    let watch = scope.get_slot::<Watched>().map(|w| w.0.clone());
    watch.iter().for_each(|w| w.pause());
    let out = bridge(scope).borrow_mut().call(&name, &json);
    rv.set(string(scope, &out).into());
    watch.iter().for_each(|w| w.go(!name.starts_with("__")));
}

fn bytes_out(scope: &mut v8::PinScope, bytes: Vec<u8>, rv: &mut v8::ReturnValue) {
    let len = bytes.len();
    let store = v8::ArrayBuffer::new_backing_store_from_vec(bytes).make_shared();
    let buffer = v8::ArrayBuffer::with_backing_store(scope, &store);
    if let Some(view) = v8::Uint8Array::new(scope, buffer, 0, len) {
        rv.set(view.into());
    }
}

fn native_blob_put(scope: &mut v8::PinScope, args: v8::FunctionCallbackArguments, _: v8::ReturnValue) {
    if refuse_in_step(scope, "engine.putBlob") {
        return;
    }
    let id = args.get(0).to_rust_string_lossy(scope);
    let Ok(view) = v8::Local::<v8::ArrayBufferView>::try_from(args.get(1)) else { return throw(scope, "putBlob requires a Uint8Array as its second argument") };
    let mut bytes = vec![0u8; view.byte_length()];
    view.copy_contents(&mut bytes);
    bridge(scope).borrow_mut().blob_put(&id, bytes);
}

fn native_blob_take(scope: &mut v8::PinScope, args: v8::FunctionCallbackArguments, mut rv: v8::ReturnValue) {
    if refuse_in_step(scope, "engine.takeBlob") {
        return;
    }
    let id = args.get(0).to_rust_string_lossy(scope);
    if let Some(bytes) = bridge(scope).borrow_mut().blob_take(&id) {
        bytes_out(scope, bytes, &mut rv);
    }
}

fn native_read_file(scope: &mut v8::PinScope, args: v8::FunctionCallbackArguments, mut rv: v8::ReturnValue) {
    if refuse_in_step(scope, "engine.loadBlob") {
        return;
    }
    let path = args.get(0).to_rust_string_lossy(scope);
    let read = bridge(scope).borrow_mut().read_file(&path);
    match read {
        Ok(bytes) => bytes_out(scope, bytes, &mut rv),
        Err(e) => throw(scope, &e),
    }
}

fn native_info(scope: &mut v8::PinScope, _: v8::FunctionCallbackArguments, mut rv: v8::ReturnValue) {
    if refuse_in_step(scope, "engine.info") {
        return;
    }
    let text = bridge(scope).borrow_mut().info();
    rv.set(string(scope, &text).into());
}

fn native_log(scope: &mut v8::PinScope, args: v8::FunctionCallbackArguments, _: v8::ReturnValue) {
    let text = args.get(0).to_rust_string_lossy(scope);
    say(scope, &text);
}

fn native_system_add(scope: &mut v8::PinScope, args: v8::FunctionCallbackArguments, _: v8::ReturnValue) {
    if refuse_in_step(scope, "engine.system") {
        return;
    }
    let (phase, order, name) = (args.get(0).to_rust_string_lossy(scope), args.get(1).int32_value(scope).unwrap_or(0), args.get(2).to_rust_string_lossy(scope));
    let replace = args.get(3).boolean_value(scope);
    let done = bridge(scope).borrow_mut().system_add(&phase, order, &name, replace);
    if let Err(e) = done {
        throw(scope, &e);
    }
}

fn native_system_gate(scope: &mut v8::PinScope, args: v8::FunctionCallbackArguments, _: v8::ReturnValue) {
    if refuse_in_step(scope, "engine.system") {
        return;
    }
    let (name, events) = (args.get(0).to_rust_string_lossy(scope), args.get(1).to_rust_string_lossy(scope));
    let done = bridge(scope).borrow_mut().system_gate(&name, &events);
    if let Err(e) = done {
        throw(scope, &e);
    }
}

fn native_command_add(scope: &mut v8::PinScope, args: v8::FunctionCallbackArguments, _: v8::ReturnValue) {
    if refuse_in_step(scope, "engine.command") {
        return;
    }
    let spec = args.get(0).to_rust_string_lossy(scope);
    let done = bridge(scope).borrow_mut().command_add(&spec);
    if let Err(e) = done {
        throw(scope, &e);
    }
}

fn native_state_add(scope: &mut v8::PinScope, args: v8::FunctionCallbackArguments, _: v8::ReturnValue) {
    if refuse_in_step(scope, "engine.state") {
        return;
    }
    let spec = args.get(0).to_rust_string_lossy(scope);
    let done = bridge(scope).borrow_mut().state_add(&spec);
    if let Err(e) = done {
        throw(scope, &e);
    }
}

fn native_view_add(scope: &mut v8::PinScope, args: v8::FunctionCallbackArguments, _: v8::ReturnValue) {
    if refuse_in_step(scope, "engine.view") {
        return;
    }
    let spec = args.get(0).to_rust_string_lossy(scope);
    let done = bridge(scope).borrow_mut().view_add(&spec);
    if let Err(e) = done {
        throw(scope, &e);
    }
}

fn native_systems_clear(scope: &mut v8::PinScope, _: v8::FunctionCallbackArguments, _: v8::ReturnValue) {
    bridge(scope).borrow_mut().systems_clear();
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
    put!("blobPut", native_blob_put);
    put!("blobTake", native_blob_take);
    put!("readFile", native_read_file);
    put!("info", native_info);
    put!("log", native_log);
    put!("now", native_now);
    put!("heap", native_heap);
    put!("systemAdd", native_system_add);
    put!("systemGate", native_system_gate);
    put!("stateAdd", native_state_add);
    put!("commandAdd", native_command_add);
    put!("viewAdd", native_view_add);
    put!("systemsClear", native_systems_clear);
    put!("stepCall", systems::native_step_call);
    put!("stepMath", systems::native_step_math);
    put!("mathNames", systems::native_math_names);
    put!("stepBulk", crate::bulk::native_step_bulk);
    put!("stepLocal", crate::local::native_step_local);
    put!("stepRev", crate::local::native_step_rev);
    Ok(())
}
