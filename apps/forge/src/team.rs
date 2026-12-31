#[cfg(not(target_arch = "wasm32"))]
pub use std::thread::scope;

#[cfg(target_arch = "wasm32")]
pub struct Turn;

#[cfg(target_arch = "wasm32")]
impl Turn {
    pub fn spawn<T>(&self, f: impl FnOnce() -> T) {
        f();
    }
}

#[cfg(target_arch = "wasm32")]
pub fn scope<R>(f: impl FnOnce(&Turn) -> R) -> R {
    f(&Turn)
}
