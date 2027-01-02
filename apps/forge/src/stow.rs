use crate::script::Core;
use crate::stage::Stage;
use engine_api::{ApiError, Value, json};
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;

const MOST: usize = 2_000_000;
const ROW: usize = 36;
const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn text(b: &[u8]) -> String {
    let mut out = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (c.get(1).copied().unwrap_or(0) as u32) << 8 | c.get(2).copied().unwrap_or(0) as u32;
        for k in 0..4 {
            out.push(if k <= c.len() { LETTERS[(n >> (18 - 6 * k) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

fn planes(b: &[u8], row: usize) -> impl Iterator<Item = u8> + '_ {
    (0..row).flat_map(move |k| b.iter().skip(k).step_by(row).copied())
}

fn rows(b: &[u8], row: usize) -> Vec<u8> {
    let n = b.len() / row;
    (0..n * row).map(|i| b[i % row * n + i / row]).collect()
}

fn stow(m: &Mesh) -> String {
    let mut m = m.clone();
    m.nrm.iter_mut().flatten().for_each(|x| *x = (*x * 4096.0).round() / 4096.0);
    for i in (1..m.idx.len()).rev() {
        m.idx[i] = m.idx[i].wrapping_sub(m.idx[i - 1]);
    }
    let raw = crate::drift::write(&m);
    let (at, to) = (8 + m.nv() * ROW, 8 + m.nv() * ROW + m.nt() * 12);
    let mut out = raw[..8].to_vec();
    out.extend(planes(&raw[8..at], ROW).chain(planes(&raw[at..to], 4)).chain(raw[to..].iter().copied()));
    text(&miniz_oxide::deflate::compress_to_vec(&out, 6))
}

fn open(s: &str) -> Option<Mesh> {
    let raw = miniz_oxide::inflate::decompress_to_vec_with_limit(&crate::gltf_in::base64(s).ok()?, MOST * 200).ok()?;
    let [nv, nt] = [0, 4].map(|k| raw.get(k..k + 4).and_then(|x| x.try_into().ok()).map_or(0, |x| u32::from_le_bytes(x) as usize));
    let at = nv.checked_mul(ROW)?.checked_add(8)?;
    let to = nt.checked_mul(12)?.checked_add(at)?;
    if raw.len() != to.checked_add(nt)? {
        return None;
    }
    let mut b = raw[..8].to_vec();
    b.extend(rows(&raw[8..at], ROW));
    b.extend(rows(&raw[at..to], 4));
    b.extend(raw[to..].iter().map(|k| (*k).min(1)));
    let mut m = crate::drift::read(&b)?;
    for i in 1..m.idx.len() {
        m.idx[i] = m.idx[i].wrapping_add(m.idx[i - 1]);
    }
    let sound = m.idx.iter().all(|i| (*i as usize) < nv) && m.pos.iter().chain(&m.nrm).flatten().chain(m.uv.iter().flatten()).all(|x| x.is_finite());
    sound.then_some(m)
}

pub fn pack(core: &Core, a: &Value) -> Result<Value, ApiError> {
    let m = match a["id"].as_str() {
        None => crate::feel::made(a).map(|m| (*m).clone()),
        Some(id) => core.ctx.get::<Stage>().objs.peek(id).map(|o| {
            let mut all = Mesh::new();
            o.places().into_iter().for_each(|x| all.append(&o.mesh, x));
            all.tri_mat.fill(0);
            all
        }),
    };
    let Some(mut m) = m.filter(|m| m.nt() > 0) else { return Ok(Value::Null) };
    if a["frame"].is_object() {
        let mut x = crate::feel::xf(&a["frame"]);
        let k = [0, 1, 2].map(|i| a["stretch"][i].as_f64().unwrap_or(1.0) as f32);
        (x.x, x.y, x.z) = (mul(x.x, k[0]), mul(x.y, k[1]), mul(x.z, k[2]));
        m.transform(x.inverse().ok_or_else(|| ApiError::bad_args("This part is scaled to zero and cannot be saved"))?);
    }
    let (lo, hi) = m.bounds();
    Ok(json!({"box": [lo, hi], "data": if m.nt() > MOST { Value::Null } else { json!(stow(&m)) }}))
}

pub fn unpack(core: &Core, a: &Value) -> Result<Value, ApiError> {
    let data = a["data"].as_str().unwrap_or_default();
    crate::feel::kept(core, &format!("存{data}"), || open(data).ok_or_else(|| ApiError::bad_args("The saved mesh is damaged")))
}
