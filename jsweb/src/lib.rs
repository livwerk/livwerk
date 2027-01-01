#[cfg(target_arch = "wasm32")]
mod host;
#[cfg(target_arch = "wasm32")]
pub use host::video_frame;
#[cfg(not(target_arch = "wasm32"))]
mod external;
#[cfg(not(target_arch = "wasm32"))]
pub use external::{drive, exchange};

use std::cell::RefCell;
use std::path::{Component, Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

pub const MATH: &[&str] = &[
    "sin", "cos", "tan", "asin", "acos", "atan", "exp", "log", "tanh", "cbrt", "atan2", "pow", "sinf", "cosf", "tanf", "asinf", "acosf", "atanf", "expf", "logf", "tanhf", "cbrtf", "atan2f", "powf",
    "std_sinf", "std_cosf", "std_atan2f", "std_asinf",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Form {
    Module,
    Common,
    Json,
    Guess,
}

pub struct Book {
    pub name: String,
    pub path: PathBuf,
    pub text: String,
    pub form: Form,
}

#[derive(Clone, Debug, Default)]
pub struct Stuck {
    pub memory: bool,
    pub stack: Vec<(String, usize)>,
}

pub trait Bridge {
    fn call(&mut self, name: &str, args_json: &str) -> String;
    fn blob_put(&mut self, id: &str, bytes: Vec<u8>);
    fn blob_take(&mut self, id: &str) -> Option<Vec<u8>>;
    fn read_file(&mut self, path: &str) -> Result<Vec<u8>, String>;
    fn info(&mut self) -> String;
    fn log(&mut self, text: &str);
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

pub fn tidy(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => drop(out.pop()),
            other => out.push(other),
        }
    }
    out
}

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
