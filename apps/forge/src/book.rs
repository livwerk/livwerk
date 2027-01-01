use crate::digest::{In, Out, Pack, Sink};
use crate::keep::Keep;
use crate::solid::Memo;
use crate::touch::Meet;
use std::sync::Arc;

pub static CHECKS: Memo<Arc<String>> = Memo::new();

fn key(src: &str) -> u128 {
    let at = std::path::absolute(src).map_or_else(|_| src.to_string(), |p| p.display().to_string());
    crate::fnv(at.as_bytes()) as u128 | 0xB00C << 64
}

fn wide(s: &mut Out, k: u128) {
    (0..4).for_each(|i| s.word((k >> (i * 32)) as u32));
}

fn tall(r: &mut In) -> Option<u128> {
    (0..4).try_fold(0u128, |h, k| Some(h | (r.word()? as u128) << (k * 32)))
}

fn read(b: &[u8]) -> Option<(Vec<(u128, Arc<String>)>, Vec<(u128, Option<Meet>)>)> {
    let mut r = In(b);
    let n = r.word()?;
    let checks = (0..n).map(|_| Some((tall(&mut r)?, Arc::new(r.text()?)))).collect::<Option<_>>()?;
    let n = r.word()?;
    let meets = (0..n).map(|_| Some((tall(&mut r)?, Pack::get(&mut r)?))).collect::<Option<_>>()?;
    Some((checks, meets))
}

pub fn open(k: &Keep, src: &str) {
    if let Some((checks, meets)) = k.load(k.own(key(src)), "k").and_then(|b| read(&b)) {
        checks.into_iter().for_each(|(k, v)| CHECKS.learn(k, v));
        crate::touch::learn(meets);
    }
}

pub fn close(k: &Keep, src: &str) {
    let mut o = Out::default();
    let checks = CHECKS.now();
    o.word(checks.len() as u32);
    for (k, v) in checks {
        wide(&mut o, k);
        o.text(&v);
    }
    let meets = crate::touch::kept();
    o.word(meets.len() as u32);
    for (k, v) in meets {
        wide(&mut o, k);
        v.put(&mut o);
    }
    k.save(k.own(key(src)), "k", &o.0);
}

pub fn trim() {
    CHECKS.trim(2);
    crate::touch::trim();
    crate::solid::trim();
    crate::shade_memo::trim();
    crate::rays::trim();
    crate::flaw::trim();
    crate::mass::trim();
    crate::drift::trim();
    crate::unit::trim();
    crate::keep::trim();
    crate::scene::trim();
    crate::glb_bake::trim();
    crate::stock_wood::trim();
    crate::lscm::trim();
}
