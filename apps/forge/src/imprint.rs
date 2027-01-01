use crate::script::Core;
use engine_api::{ApiError, Value, json};
use engine_core_mesh::v::*;
use std::path::Path;

const KEY: &[u8] = b"livwerk\0";

fn metadata(chunk: &[u8]) -> Option<&[u8]> {
    let body = chunk.strip_prefix(b"tEXt")?;
    body.strip_prefix(KEY).or_else(|| body.strip_prefix(b"forge\0"))
}

pub fn lens(ray: &dyn Fn(f32, f32) -> (V3, V3)) -> Value {
    let c = ray(0.0, 0.0).1;
    let at = |x: f32, y: f32| { let (o, d) = ray(x, y); (o, mul(d, 1.0 / dot(d, c).max(1e-6))) };
    let (a, b, e) = (at(-1.0, 1.0), at(1.0, 1.0), at(-1.0, -1.0));
    json!([a.0, a.1, sub(b.0, a.0), sub(b.1, a.1), sub(e.0, a.0), sub(e.1, a.1)])
}

pub fn ray(l: &Value, u: f32, v: f32) -> (V3, V3) {
    let g = |i: usize| [0, 1, 2].map(|k| l[i][k].as_f64().unwrap_or(0.0) as f32);
    (madd(madd(g(0), g(2), u), g(4), v), norm_or(madd(madd(g(1), g(3), u), g(5), v), Z))
}

fn crc(b: &[u8]) -> u32 {
    !b.iter().fold(!0u32, |mut c, x| {
        c ^= *x as u32;
        (0..8).for_each(|_| c = if c & 1 == 1 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 });
        c
    })
}

fn chunks(b: &[u8]) -> impl Iterator<Item = (usize, usize, &[u8])> {
    let mut at = 8;
    std::iter::from_fn(move || {
        let n = u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?) as usize;
        let from = at;
        at += 12 + n;
        Some((from, at, b.get(from + 4..from + 8 + n)?))
    })
}

fn plain(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii() { c.to_string() } else { let mut b = [0u16; 2]; c.encode_utf16(&mut b).iter().map(|u| format!("\\u{u:04x}")).collect() }).collect()
}

pub fn put(path: &Path, told: &Value) -> Option<()> {
    let b = std::fs::read(path).ok()?;
    if !b.starts_with(b"\x89PNG") {
        return None;
    }
    let mut body = b"tEXt".to_vec();
    body.extend(KEY);
    body.extend(plain(&told.to_string()).as_bytes());
    let mut out = b[..8].to_vec();
    for (i, (from, to, c)) in chunks(&b).enumerate() {
        if metadata(c).is_some() {
            continue;
        }
        out.extend(b.get(from..to)?);
        if i == 0 {
            out.extend(((body.len() - 4) as u32).to_be_bytes());
            out.extend(&body);
            out.extend(crc(&body).to_be_bytes());
        }
    }
    std::fs::write(path, out).ok()
}

pub fn get(path: &Path) -> Result<Value, ApiError> {
    let b = std::fs::read(path).map_err(|e| ApiError::not_found(format!("Cannot read {}: {e}", path.display())))?;
    chunks(&b).find_map(|x| metadata(x.2)).and_then(|data| serde_json::from_slice(data).ok()).ok_or_else(|| ApiError::bad_args(format!("{} carries no Livwerk view data. Make a new image with this version and pick again", path.display())))
}

pub fn stamp(core: &Core, src: &str, pics: &[(std::path::PathBuf, Value)]) {
    let full = std::path::absolute(src).map_or(src.to_string(), |p| p.display().to_string());
    for (p, cells) in pics {
        let _ = put(p, &json!({"src": full, "vars": core.vars, "draft": core.draft, "mark": format!("{:x}", core.libs.mark()), "cells": cells}));
    }
}
