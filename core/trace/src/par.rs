pub fn rows<T: Send>(h: u32, threads: usize, f: &(dyn Fn(u32) -> T + Sync)) -> Vec<T> {
    let want = if cfg!(target_arch = "wasm32") {
        1
    } else if threads == 0 {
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
