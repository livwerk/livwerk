#![cfg(target_arch = "wasm32")]

use engine_forge::web::{self, Run};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::path::Path;

#[cfg(shared_memory)]
mod crew;
#[cfg(shared_memory)]
mod room;

thread_local! {
    static RUN: RefCell<Option<Run>> = const { RefCell::new(None) };
    static OUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

fn give(text: String) -> usize {
    OUT.with(|o| {
        *o.borrow_mut() = text.into_bytes();
        o.borrow().len()
    })
}

fn tell(res: Result<Value, String>) -> usize {
    give(match res {
        Ok(v) => json!({"ok": v}).to_string(),
        Err(e) => json!({"err": e}).to_string(),
    })
}

fn text(ptr: *mut u8, len: usize) -> String {
    let bytes = unsafe { Vec::from_raw_parts(ptr, len, len.max(1)) };
    String::from_utf8_lossy(&bytes).into_owned()
}

fn asked(ptr: *mut u8, len: usize) -> Value {
    serde_json::from_str(&text(ptr, len)).unwrap_or_default()
}

#[unsafe(export_name = "forge_room")]
pub extern "C" fn room(len: usize) -> *mut u8 {
    let mut v = Vec::with_capacity(len.max(1));
    let ptr = v.as_mut_ptr();
    std::mem::forget(v);
    ptr
}

#[unsafe(export_name = "forge_out")]
pub extern "C" fn out() -> *const u8 {
    OUT.with(|o| o.borrow().as_ptr())
}

#[unsafe(export_name = "forge_boot")]
pub extern "C" fn boot(ptr: *mut u8, len: usize) -> usize {
    let ask = asked(ptr, len);
    RUN.with(|r| r.borrow_mut().take());
    #[cfg(shared_memory)]
    crew::open();
    tell(Run::boot(&ask).map(|run| {
        RUN.with(|r| *r.borrow_mut() = Some(run));
        web::version()
    }))
}

#[unsafe(export_name = "forge_start")]
pub extern "C" fn start(ptr: *mut u8, len: usize) -> usize {
    let ask = asked(ptr, len);
    tell(RUN.with(|r| r.borrow_mut().as_mut().map_or_else(|| Err("Not started yet".into()), |run| run.start(&ask))))
}

#[unsafe(export_name = "forge_link")]
pub extern "C" fn link(ptr: *mut u8, len: usize) -> usize {
    let ask = asked(ptr, len);
    let (spec, from) = (ask["spec"].as_str().unwrap_or_default(), Path::new(ask["from"].as_str().unwrap_or_default()));
    tell(engine_jsweb::with(|b| web::link(b, spec, from)).unwrap_or_else(|| Err("Not started yet".into())))
}

#[unsafe(export_name = "forge_linked")]
pub extern "C" fn linked() -> usize {
    tell(engine_jsweb::with(|b| b.linked()).unwrap_or(Ok(())).map(|_| Value::Null))
}

#[unsafe(export_name = "forge_call")]
pub extern "C" fn call(name: *mut u8, name_len: usize, args: *mut u8, args_len: usize) -> usize {
    let (name, args) = (text(name, name_len), text(args, args_len));
    give(engine_jsweb::with(|b| b.call(&name, &args)).unwrap_or_else(|| json!({"err": {"code": "closed", "msg": "This run has already finished"}}).to_string()))
}

#[unsafe(export_name = "forge_log")]
pub extern "C" fn log(ptr: *mut u8, len: usize) {
    let line = text(ptr, len);
    engine_jsweb::with(|b| b.log(&line));
}

#[unsafe(export_name = "forge_finish")]
pub extern "C" fn finish(ptr: *mut u8, len: usize) -> i32 {
    let ask = asked(ptr, len);
    let code = RUN.with(|r| r.borrow_mut().take()).map_or(1, |run| run.finish(ask["error"].as_str().map(String::from)));
    #[cfg(shared_memory)]
    crew::rest();
    code
}

#[unsafe(export_name = "forge_hunt")]
pub extern "C" fn hunt(ptr: *mut u8, len: usize) -> usize {
    let ask = asked(ptr, len);
    tell(Ok(RUN.with(|r| Run::hunt(r.borrow().as_ref(), &ask))))
}

#[unsafe(export_name = "forge_world")]
pub extern "C" fn world(ptr: *mut u8, len: usize) -> usize {
    let ask = asked(ptr, len);
    tell(RUN.with(|r| r.borrow_mut().as_mut().map_or_else(|| Err("No run is open".into()), |run| run.world(&ask))))
}

#[unsafe(export_name = "forge_types")]
pub extern "C" fn types() -> usize {
    give(web::types())
}

#[unsafe(export_name = "forge_help")]
pub extern "C" fn help(ptr: *mut u8, len: usize) -> usize {
    let words = text(ptr, len);
    tell(web::help(&words).map(Value::from))
}

unsafe extern "C" {
    fn malloc(n: usize) -> *mut u8;
    fn free(p: *mut u8);
}

#[unsafe(no_mangle)]
unsafe extern "C" fn _Znwm(n: usize) -> *mut u8 {
    let p = unsafe { malloc(n.max(1)) };
    #[cfg(shared_memory)]
    room::reach(p, n);
    p
}

#[unsafe(no_mangle)]
unsafe extern "C" fn _ZdlPv(p: *mut u8) {
    unsafe { free(p) }
}
