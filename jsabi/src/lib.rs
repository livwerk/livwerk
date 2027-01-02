use std::path::{Component, Path, PathBuf};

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
