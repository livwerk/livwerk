use std::cell::Cell;

thread_local!(static SOLO: Cell<bool> = const { Cell::new(false) });

pub fn solo<T>(f: impl FnOnce() -> T) -> T {
    let was = SOLO.replace(true);
    let out = f();
    SOLO.set(was);
    out
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn spread<T: Send>(list: &[usize], f: impl Fn(usize) -> T + Sync) -> Vec<(usize, T)> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let next = AtomicUsize::new(0);
    let crew = if SOLO.get() { 1 } else { std::thread::available_parallelism().map_or(1, |n| n.get()).min(8).min(list.len()) };
    let work = || std::iter::from_fn(|| list.get(next.fetch_add(1, Ordering::Relaxed)).map(|i| (*i, f(*i)))).collect::<Vec<_>>();
    if crew < 2 {
        return work();
    }
    let back = engine_core_lane::is_back();
    let help = || {
        engine_core_lane::follow(back);
        work()
    };
    std::thread::scope(|s| {
        let crew: Vec<_> = (1..crew).filter_map(|_| std::thread::Builder::new().spawn_scoped(s, help).ok()).collect();
        let mine = work();
        mine.into_iter().chain(crew.into_iter().flat_map(|h| h.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))).collect()
    })
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn spread<T: Send>(list: &[usize], f: impl Fn(usize) -> T + Sync) -> Vec<(usize, T)> {
    list.iter().map(|i| (*i, f(*i))).collect()
}

pub fn ordered<T: Send>(n: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let mut got = spread(&(0..n).collect::<Vec<_>>(), f);
    got.sort_unstable_by_key(|x| x.0);
    got.into_iter().map(|x| x.1).collect()
}
