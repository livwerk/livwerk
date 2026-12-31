use crate::scenery::StaticTexture;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, Weak};

type Made = HashMap<(u64, usize), Weak<StaticTexture>>;

fn files() -> &'static Mutex<HashMap<String, Arc<Vec<u8>>>> {
    static FILES: OnceLock<Mutex<HashMap<String, Arc<Vec<u8>>>>> = OnceLock::new();
    FILES.get_or_init(Default::default)
}

fn made() -> &'static Mutex<Made> {
    static MADE: OnceLock<Mutex<Made>> = OnceLock::new();
    MADE.get_or_init(Default::default)
}

type Files = HashMap<String, (std::path::PathBuf, Weak<Vec<u8>>)>;

fn paths() -> &'static Mutex<Files> {
    static PATHS: OnceLock<Mutex<Files>> = OnceLock::new();
    PATHS.get_or_init(Default::default)
}

pub fn put(name: &str, bytes: Vec<u8>) {
    files().lock().unwrap().insert(name.to_string(), Arc::new(bytes));
}

pub fn put_path(name: &str, path: std::path::PathBuf) {
    paths().lock().unwrap().insert(name.to_string(), (path, Weak::new()));
}

pub fn has(name: &str) -> bool {
    files().lock().unwrap().contains_key(name) || paths().lock().unwrap().contains_key(name)
}

pub fn get(name: &str) -> Option<Arc<Vec<u8>>> {
    if let Some(b) = files().lock().unwrap().get(name) {
        return Some(b.clone());
    }
    let (path, held) = paths().lock().unwrap().get(name).cloned()?;
    if let Some(b) = held.upgrade() {
        return Some(b);
    }
    let b = intern(std::fs::read(path).ok()?);
    if let Some(p) = paths().lock().unwrap().get_mut(name) {
        p.1 = Arc::downgrade(&b);
    }
    Some(b)
}

pub fn path(name: &str) -> Option<std::path::PathBuf> {
    paths().lock().unwrap().get(name).map(|p| p.0.clone())
}

pub fn made_of(sum: u64, len: usize) -> Option<Arc<StaticTexture>> {
    made().lock().unwrap().get(&(sum, len)).and_then(Weak::upgrade)
}

pub fn keep(sum: u64, len: usize, t: StaticTexture) -> Arc<StaticTexture> {
    let mut all = made().lock().unwrap();
    if let Some(first) = all.get(&(sum, len)).and_then(Weak::upgrade) {
        return first;
    }
    all.retain(|_, w| w.strong_count() > 0);
    let t = Arc::new(t);
    all.insert((sum, len), Arc::downgrade(&t));
    t
}

pub fn intern(bytes: Vec<u8>) -> Arc<Vec<u8>> {
    static KEPT: OnceLock<Mutex<HashMap<(u64, usize), Weak<Vec<u8>>>>> = OnceLock::new();
    let key = (digest(&bytes), bytes.len());
    let mut all = KEPT.get_or_init(Default::default).lock().unwrap();
    if let Some(b) = all.get(&key).and_then(Weak::upgrade).filter(|b| **b == bytes) {
        return b;
    }
    all.retain(|_, w| w.strong_count() > 0);
    let b = Arc::new(bytes);
    all.insert(key, Arc::downgrade(&b));
    b
}

pub fn clear() -> usize {
    let mut f = files().lock().unwrap();
    let mut p = paths().lock().unwrap();
    let n = f.len() + p.len();
    f.clear();
    p.clear();
    n
}

pub fn digest(b: &[u8]) -> u64 {
    let mut words = b.chunks_exact(8);
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for w in &mut words {
        h = (h ^ u64::from_le_bytes(w.try_into().unwrap())).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        h ^= h >> 32;
    }
    words.remainder().iter().fold(h, |h, x| (h ^ *x as u64).wrapping_mul(0x100_0000_01b3))
}

pub fn texture(name: &str, bytes: &Arc<Vec<u8>>) -> Result<Arc<StaticTexture>, String> {
    let key = (digest(bytes), bytes.len());
    if let Some(t) = made().lock().unwrap().get(&key).and_then(Weak::upgrade) {
        return Ok(t);
    }
    let t = Arc::new(StaticTexture::from_bytes(name, bytes)?);
    let mut all = made().lock().unwrap();
    all.retain(|_, w| w.strong_count() > 0);
    if let Some(first) = all.get(&key).and_then(Weak::upgrade) {
        return Ok(first);
    }
    all.insert(key, Arc::downgrade(&t));
    Ok(t)
}
