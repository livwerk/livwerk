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

pub fn fill<T: Send>(out: &mut [T], wide: usize, f: &(dyn Fn(u32, &mut [T]) + Sync)) {
    let lines: Vec<std::sync::Mutex<&mut [T]>> = out.chunks_mut(wide.max(1)).map(std::sync::Mutex::new).collect();
    rows(lines.len() as u32, 0, &|y| f(y, &mut lines[y as usize].lock().unwrap_or_else(|e| e.into_inner())));
}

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
    let next = AtomicU32::new(0);
    let work = || {
        let mut out = Vec::new();
        loop {
            let y = next.fetch_add(1, Relaxed);
            if y >= h {
                break;
            }
            out.push((y, f(y)));
        }
        out
    };
    #[cfg(target_arch = "wasm32")]
    let mut parts = web::together(threads, &work);
    #[cfg(not(target_arch = "wasm32"))]
    let mut parts: Vec<Vec<(u32, T)>> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..threads).map(|_| s.spawn(work)).collect();
        handles.into_iter().map(|t| t.join().expect("a render thread crashed")).collect()
    });
    let mut all: Vec<(u32, T)> = parts.drain(..).flatten().collect();
    all.sort_by_key(|r| r.0);
    all.into_iter().map(|r| r.1).collect()
}
