use std::ops::Range;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

type Job = Box<dyn FnOnce() + Send>;

pub struct Crew {
    to: Mutex<Vec<Sender<Job>>>,
}

fn work(l: Receiver<Job>) {
    while let Ok(j) = l.recv() {
        j();
    }
}

impl Crew {
    pub fn new() -> Crew {
        let n = if cfg!(target_arch = "wasm32") { 0 } else { std::thread::available_parallelism().map_or(1, |n| n.get()).clamp(1, 14) };
        Crew { to: Mutex::new((0..n).map(|_| { let (a, b) = channel(); std::thread::spawn(move || work(b)); a }).collect()) }
    }

    pub fn bands<T: Send + 'static>(&self, n: usize, f: impl Fn(Range<usize>) -> T + Send + Sync + 'static) -> Vec<T> {
        let to = self.to.lock().unwrap_or_else(|e| e.into_inner());
        if to.is_empty() {
            return vec![f(0..n)];
        }
        let parts = to.len().min(n.max(1));
        let f = Arc::new(f);
        let (done, back) = channel();
        for (k, t) in to.iter().take(parts).enumerate() {
            let (f, done) = (f.clone(), done.clone());
            let r = n * k / parts..n * (k + 1) / parts;
            let _ = t.send(Box::new(move || drop(done.send((k, f(r))))));
        }
        drop(done);
        let mut l: Vec<(usize, T)> = back.iter().collect();
        l.sort_by_key(|x| x.0);
        assert_eq!(l.len(), parts, "the water thread crashed");
        l.into_iter().map(|x| x.1).collect()
    }
}
