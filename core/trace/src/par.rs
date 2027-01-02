#[cfg(target_arch = "wasm32")]
thread_local! {
    static WIDTH: std::cell::Cell<usize> = const { std::cell::Cell::new(1) };
}

#[cfg(target_arch = "wasm32")]
pub fn set_width(n: usize) {
    WIDTH.set(n.clamp(1, 8));
}

pub fn fill<T: Send>(out: &mut [T], wide: usize, f: &(dyn Fn(u32, &mut [T]) + Sync)) {
    let lines: Vec<std::sync::Mutex<&mut [T]>> = out.chunks_mut(wide.max(1)).map(std::sync::Mutex::new).collect();
    rows(lines.len() as u32, 0, &|y| f(y, &mut lines[y as usize].lock().unwrap_or_else(|e| e.into_inner())));
}

pub fn rows<T: Send>(h: u32, threads: usize, f: &(dyn Fn(u32) -> T + Sync)) -> Vec<T> {
    #[cfg(target_arch = "wasm32")]
    let want = if h < 16 { 1 } else { WIDTH.get().min(if threads == 0 { usize::MAX } else { threads }) };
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
    let next = std::sync::atomic::AtomicU32::new(0);
    let mut parts: Vec<Vec<(u32, T)>> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                s.spawn(|| {
                    let mut out = Vec::new();
                    loop {
                        let y = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if y >= h {
                            break;
                        }
                        out.push((y, f(y)));
                    }
                    out
                })
            })
            .collect();
        handles.into_iter().map(|t| t.join().expect("出图线程崩了")).collect()
    });
    let mut all: Vec<(u32, T)> = parts.drain(..).flatten().collect();
    all.sort_by_key(|r| r.0);
    all.into_iter().map(|r| r.1).collect()
}
