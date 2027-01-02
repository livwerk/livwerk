#[cfg(target_arch = "wasm32")]
mod host;
#[cfg(target_arch = "wasm32")]
pub use host::{cache_get, cache_has, cache_put, video_frame};
#[cfg(not(target_arch = "wasm32"))]
mod external;
#[cfg(not(target_arch = "wasm32"))]
pub use external::{drive, exchange};

pub use engine_jsabi::{Book, Bridge, Form, MATH, Stuck, tidy};
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

type Shared = Rc<RefCell<Box<dyn Bridge>>>;

thread_local! {
    static BRIDGE: RefCell<Option<Shared>> = const { RefCell::new(None) };
}

pub fn with<R>(f: impl FnOnce(&mut dyn Bridge) -> R) -> Option<R> {
    let shared = BRIDGE.with(|b| b.borrow().clone())?;
    let mut bridge = shared.borrow_mut();
    Some(f(&mut **bridge))
}

pub struct Js(Shared);

impl Drop for Js {
    fn drop(&mut self) {
        BRIDGE.with(|b| { b.borrow_mut().take_if(|active| Rc::ptr_eq(active, &self.0)); });
    }
}

impl Js {
    pub fn model(bridge: Box<dyn Bridge>, code: &str) -> Result<Js, String> {
        let js = Js(Rc::new(RefCell::new(bridge)));
        BRIDGE.with(|b| *b.borrow_mut() = Some(js.0.clone()));
        #[cfg(not(target_arch = "wasm32"))]
        external::dispatch("model", code)?;
        #[cfg(target_arch = "wasm32")]
        host::run(code)?;
        Ok(js)
    }

    pub fn action(&mut self, name: &str, data: &str) -> Result<String, String> {
        let request = format!("{name}\n{data}");
        #[cfg(not(target_arch = "wasm32"))]
        return external::dispatch("action", &request);
        #[cfg(target_arch = "wasm32")]
        return host::run(&request);
    }

    pub fn guard(&mut self, _limit: Duration, _room: usize, _tell: fn(&Stuck) -> String) {}

    pub fn main(&mut self, _path: &Path) {}

    pub fn import(&mut self, entry: &Path) -> Result<(), String> {
        #[cfg(target_arch = "wasm32")]
        return Err(format!("Cannot load {} synchronously on the web", entry.display()));
        #[cfg(not(target_arch = "wasm32"))]
        external::dispatch("import", &std::path::absolute(entry).map_err(|e| e.to_string())?.to_string_lossy()).map(drop)
    }

    pub fn import_result(&mut self, entry: &Path) -> Result<String, String> {
        #[cfg(target_arch = "wasm32")]
        return Err(format!("Cannot load {} synchronously on the web", entry.display()));
        #[cfg(not(target_arch = "wasm32"))]
        external::dispatch("importResult", &std::path::absolute(entry).map_err(|e| e.to_string())?.to_string_lossy())
    }

    pub fn eval(&mut self, code: &str) -> Result<String, String> {
        #[cfg(target_arch = "wasm32")]
        return host::run(code);
        #[cfg(not(target_arch = "wasm32"))]
        external::dispatch("eval", code)
    }
}
