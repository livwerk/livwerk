use std::io::{ErrorKind, Write};
use std::sync::Mutex;

static HELD: Mutex<Option<[String; 2]>> = Mutex::new(None);

fn put(k: usize, s: &str) -> bool {
    match HELD.lock().ok().as_mut().and_then(|h| h.as_mut()) {
        Some(h) => {
            h[k].push_str(s);
            true
        }
        None => false,
    }
}

pub fn nap(ms: u64) {
    #[cfg(not(target_arch = "wasm32"))]
    std::thread::sleep(std::time::Duration::from_millis(ms));
    #[cfg(target_arch = "wasm32")]
    let _ = ms;
}

fn patient(mut go: impl FnMut() -> std::io::Result<usize>) -> Option<usize> {
    loop {
        match go() {
            Ok(n) => return Some(n),
            Err(e) if e.kind() == ErrorKind::WouldBlock => nap(2),
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(_) => return None,
        }
    }
}

pub fn pour(to: &mut impl Write, b: &[u8]) {
    let mut at = 0;
    while at < b.len() {
        match patient(|| to.write(&b[at..])) {
            Some(n) if n > 0 => at += n,
            _ => return,
        }
    }
    patient(|| to.flush().map(|_| 0));
}

pub fn out(s: impl AsRef<str>) {
    let s = format!("{}\n", s.as_ref());
    if !put(0, &s) {
        pour(&mut std::io::stdout().lock(), s.as_bytes());
    }
}

pub fn err(s: impl AsRef<str>) {
    let s = format!("{}\n", s.as_ref());
    if !put(1, &s) {
        pour(&mut std::io::stderr().lock(), s.as_bytes());
    }
}

pub fn hold() {
    if let Ok(mut h) = HELD.lock() {
        *h = Some(Default::default());
    }
}

pub fn take() -> [String; 2] {
    HELD.lock().ok().and_then(|mut h| h.take()).unwrap_or_default()
}

macro_rules! tell {
    ($($t:tt)*) => { $crate::voice::out(format!($($t)*)) };
}
macro_rules! cry {
    ($($t:tt)*) => { $crate::voice::err(format!($($t)*)) };
}
pub(crate) use {cry, tell};

static CLOCK: Mutex<Option<std::time::Instant>> = Mutex::new(None);

pub fn slow(what: &str, ms: f64) {
    if ms > 5.0 && crate::setting("CLOCK").is_some() {
        err(format!("            {ms:>8.1} ms  {what}"));
    }
}

pub fn lap(what: &str) {
    if crate::setting("CLOCK").is_some()
        && let Ok(mut c) = CLOCK.lock()
    {
        let now = std::time::Instant::now();
        if let Some(t) = c.replace(now) {
            drop(c);
            err(format!("{:>8.1} ms  {what}", (now - t).as_secs_f64() * 1000.0));
        }
    }
}
