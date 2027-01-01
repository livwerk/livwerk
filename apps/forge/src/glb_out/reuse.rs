use super::{Mesh, Out, Quant, Value, json, prims};
use crate::digest::{Hash, Pack, Sink};
use crate::keep::Keep;
use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock, Mutex};

type Bytes = Arc<Vec<u8>>;
type Key = (&'static str, u128);

#[derive(Default)]
struct Hot {
    clock: u64,
    size: usize,
    entries: BTreeMap<Key, (u64, Bytes)>,
}

static HOT: LazyLock<Mutex<Hot>> = LazyLock::new(Default::default);
const LIMIT: usize = if cfg!(target_arch = "wasm32") { 12 << 20 } else { 64 << 20 };

fn retain(key: Key, bytes: &Bytes) {
    let size = bytes.capacity();
    if size > LIMIT / 2 || size < 1024 { return; }
    let Ok(mut h) = HOT.lock() else { return };
    if h.entries.contains_key(&key) { return; }
    while h.entries.len() >= 512 || h.size + size > LIMIT {
        let Some(&old) = h.entries.iter().min_by_key(|(_, x)| x.0).map(|(k, _)| k) else { break };
        if let Some((_, b)) = h.entries.remove(&old) { h.size -= b.capacity(); }
    }
    h.clock += 1;
    let tick = h.clock;
    h.entries.insert(key, (tick, bytes.clone()));
    h.size += size;
}

pub(crate) fn load(k: &Keep, key: Key) -> Option<Bytes> {
    if let Ok(mut h) = HOT.lock() {
        h.clock += 1;
        let tick = h.clock;
        if let Some((last, bytes)) = h.entries.get_mut(&key) {
            *last = tick;
            return Some(bytes.clone());
        }
    }
    let bytes = Arc::new(k.load(key.1, key.0)?);
    retain(key, &bytes);
    Some(bytes)
}

pub(crate) fn save(k: &Keep, key: Key, bytes: Bytes) {
    retain(key, &bytes);
    k.save(key.1, key.0, &bytes);
}

pub(super) fn eligible(m: &Mesh) -> bool {
    (2048..=250_000).contains(&m.nt()) && m.nv() <= 300_000 && m.mats.len() <= 32 && m.attrs.is_empty()
}

struct Chunk {
    views: Vec<Value>,
    accs: Vec<Value>,
    ps: Vec<Value>,
}

fn unpack(b: &[u8], key: u128) -> Option<(Chunk, &[u8])> {
    let b = b.strip_prefix(&key.to_le_bytes()[..])?;
    let (n, rest) = b.split_at_checked(4)?;
    let (head, bin) = rest.split_at_checked(u32::from_le_bytes(n.try_into().ok()?) as usize)?;
    let (views, accs, ps) = serde_json::from_slice(head).ok()?;
    Some((Chunk { views, accs, ps }, bin))
}

fn shift(v: &mut Value, base: usize, len: usize) -> Option<()> {
    let at = usize::try_from(v.as_u64()?).ok()?;
    if at >= len { return None; }
    *v = json!(base + at);
    Some(())
}

fn join(o: &mut Out, mut c: Chunk, bin: &[u8], m: &Mesh, pack: bool, mat_id: &mut dyn FnMut(&str) -> usize) -> Option<Vec<Value>> {
    let start = o.bin.len().next_multiple_of(4);
    for v in &mut c.views {
        let compressed = v["buffer"] == 1;
        let data = if compressed { &mut v["extensions"]["EXT_meshopt_compression"] } else { &mut *v };
        let len = usize::try_from(data["byteLength"].as_u64()?).ok()?;
        shift(&mut data["byteOffset"], start, bin.len().checked_sub(len)? + 1)?;
        if pack { v["@ready"] = json!(true); }
    }
    for a in &mut c.accs {
        shift(&mut a["bufferView"], o.views.len(), c.views.len())?;
    }
    let mut names = Vec::new();
    for p in &mut c.ps {
        names.push(m.mats.get(usize::try_from(p["material"].as_u64()?).ok()?)?);
        shift(&mut p["indices"], o.accs.len(), c.accs.len())?;
        for a in p["attributes"].as_object_mut()?.values_mut() {
            shift(a, o.accs.len(), c.accs.len())?;
        }
    }
    for (p, name) in c.ps.iter_mut().zip(names) { p["material"] = json!(mat_id(name)); }
    o.bin.resize(start, 0);
    o.bin.extend_from_slice(bin);
    o.views.extend(c.views);
    o.accs.extend(c.accs);
    Some(c.ps)
}

pub(super) fn append(k: &Keep, o: &mut Out, m: &Mesh, q: Option<Quant>, pack: bool, mat_id: &mut dyn FnMut(&str) -> usize) -> Vec<Value> {
    let mut h = Hash::default();
    k.stamp(&mut h);
    h.text("glb-primitive-1");
    h.word(q.is_some() as u32);
    h.word(pack as u32);
    m.put(&mut h);
    let key = ("gp", h.end());
    if let Some(bytes) = load(k, key) && let Some((chunk, bin)) = unpack(&bytes, key.1)
        && let Some(ps) = join(o, chunk, bin, m, pack, mat_id) {
        return ps;
    }
    let mut local = Out::default();
    let ps = prims(&mut local, m, None, q, pack, &mut |name| m.mats.iter().position(|n| n == name).unwrap_or_default());
    if pack { let _ = crate::glb_pack::pack(&mut local.views, &local.accs, &mut local.bin); }
    let Out { views, accs, bin } = local;
    if bin.len() <= LIMIT / 2 && let Ok(head) = serde_json::to_vec(&(&views, &accs, &ps)) {
        let mut bytes = Vec::with_capacity(20 + head.len() + bin.len());
        bytes.extend_from_slice(&key.1.to_le_bytes());
        bytes.extend_from_slice(&(head.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&head);
        bytes.extend_from_slice(&bin);
        save(k, key, Arc::new(bytes));
    }
    join(o, Chunk { views, accs, ps }, &bin, m, pack, mat_id).unwrap_or_else(|| prims(o, m, None, q, pack, mat_id))
}

pub(super) fn finish(doc: Value, bin: Vec<u8>, data: Vec<Bytes>, end: usize) -> Vec<u8> {
    let mut text = doc.to_string().into_bytes();
    while text.len() % 4 != 0 {
        text.push(b' ');
    }
    let len = end.next_multiple_of(4);
    let total = 12 + 8 + text.len() + 8 + len;
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(text.len() as u32).to_le_bytes());
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(&text);
    out.extend_from_slice(&(len as u32).to_le_bytes());
    out.extend_from_slice(b"BIN\0");
    out.extend_from_slice(&bin);
    for image in data {
        out.resize(out.len().next_multiple_of(4), 0);
        out.extend_from_slice(&image);
    }
    out.resize(total, 0);
    out
}
