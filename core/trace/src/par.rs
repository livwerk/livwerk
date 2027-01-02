use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

#[cfg(target_arch = "wasm32")]
mod web {
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
    use std::sync::{Mutex, OnceLock};

    pub type Share = fn(usize, &(dyn Fn() + Sync));

    static WIDTH: AtomicUsize = AtomicUsize::new(1);
    static SHARE: OnceLock<Share> = OnceLock::new();

    pub fn set_width(n: usize) {
        WIDTH.store(n.clamp(1, 8), Relaxed);
    }

    pub fn set_share(f: Share) {
        let _ = SHARE.set(f);
    }

    pub fn width() -> usize {
        if SHARE.get().is_some() { WIDTH.load(Relaxed) } else { 1 }
    }

    pub fn together<T: Send>(threads: usize, work: &(dyn Fn() -> T + Sync)) -> Vec<T> {
        let out = Mutex::new(Vec::new());
        let one = || {
            let x = work();
            out.lock().unwrap_or_else(|e| e.into_inner()).push(x);
        };
        match SHARE.get() {
            Some(share) => share(threads, &one),
            None => one(),
        }
        out.into_inner().unwrap_or_else(|e| e.into_inner())
    }
}
#[cfg(target_arch = "wasm32")]
pub use web::{set_share, set_width, width};

pub fn rows<T: Send>(h: u32, threads: usize, f: &(dyn Fn(u32) -> T + Sync)) -> Vec<T> {
    #[cfg(target_arch = "wasm32")]
    let want = web::width().min(if threads == 0 { usize::MAX } else { threads });
    #[cfg(not(target_arch = "wasm32"))]
    let want = if threads == 0 {
        std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1).clamp(1, 16)
    } else {
        threads
    };
    let threads = want.min(h.max(1) as usize);
    if threads <= 1 {
        return (0..h).map(f).collect();
    }
    let step = if cfg!(target_arch = "wasm32") { (h / (threads as u32 * 16)).max(1) } else { 1 };
    let next = AtomicU32::new(0);
    let work = || {
        let mut out = Vec::new();
        loop {
            let y = next.fetch_add(step, Relaxed);
            if y >= h {
                break;
            }
            out.extend((y..(y + step).min(h)).map(|y| (y, f(y))));
        }
        out
    };
    #[cfg(target_arch = "wasm32")]
    let mut parts = web::together(threads, &work);
    #[cfg(not(target_arch = "wasm32"))]
    let mut parts: Vec<Vec<(u32, T)>> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..threads).map(|_| s.spawn(work)).collect();
        handles.into_iter().map(|t| t.join().expect("出图线程崩了")).collect()
    });
    let mut all: Vec<(u32, T)> = parts.drain(..).flatten().collect();
    all.sort_by_key(|r| r.0);
    all.into_iter().map(|r| r.1).collect()
}
