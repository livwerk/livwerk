use engine_api::{Value, json};

const EXT: &str = "EXT_meshopt_compression";

fn vertices(b: &[u8], stride: usize) -> Option<Vec<u8>> {
    fn go<const N: usize>(b: &[u8]) -> Option<Vec<u8>> {
        meshopt::encode_vertex_buffer_level(b.as_chunks::<N>().0, 2, Some(0)).ok()
    }
    match stride {
        4 => go::<4>(b),
        8 => go::<8>(b),
        12 => go::<12>(b),
        16 => go::<16>(b),
        64 => go::<64>(b),
        _ => None,
    }
}

fn size(a: &Value) -> usize {
    let n = match a["type"].as_str() { Some("SCALAR") => 1, Some("VEC2") => 2, Some("VEC3") => 3, Some("VEC4") => 4, _ => 16 };
    n * match a["componentType"].as_u64() { Some(5120 | 5121) => 1, Some(5122 | 5123) => 2, _ => 4 }
}

pub fn rough(data: &[f32], bits: i32) -> Vec<u8> {
    data.iter().flat_map(|x| {
        let top = if *x == 0.0 || !x.is_finite() { -100 } else { ((x.to_bits() >> 23 & 255) as i32 - 126 - bits).clamp(-100, 100) };
        let m = if x.is_finite() { (*x as f64 * 2f64.powi(-top)).round() as i32 } else { 0 };
        (top << 24 | m & 0xff_ffff).to_le_bytes()
    }).collect()
}

pub fn order(idx: Vec<u32>, verts: Vec<usize>) -> (Vec<usize>, Vec<u32>) {
    let idx = meshopt::optimize_vertex_cache(&idx, verts.len());
    let mut to = vec![u32::MAX; verts.len()];
    let mut out = Vec::with_capacity(verts.len());
    let idx = idx.into_iter().map(|i| {
        let i = i as usize;
        if to[i] == u32::MAX {
            to[i] = out.len() as u32;
            out.push(verts[i]);
        }
        to[i]
    }).collect();
    (out, idx)
}

pub fn pack(views: &mut [Value], accs: &[Value], bin: &mut Vec<u8>) -> Option<usize> {
    let old = std::mem::take(bin);
    let mut of: Vec<Option<&Value>> = vec![None; views.len()];
    for a in accs {
        if let Some(v) = a["bufferView"].as_u64() {
            of[v as usize] = Some(a);
        }
    }
    let mut spare = 0usize;
    for (v, a) in views.iter_mut().zip(of) {
        if v.as_object_mut().and_then(|o| o.remove("@ready")).is_some() {
            if v["buffer"] == 1 {
                v["byteOffset"] = json!(spare);
                spare += (v["byteLength"].as_u64().unwrap_or_default() as usize).next_multiple_of(4);
            }
            let data = if v["buffer"] == 1 { &mut v["extensions"][EXT] } else { v };
            let off = data["byteOffset"].as_u64().unwrap_or_default() as usize;
            let len = data["byteLength"].as_u64().unwrap_or_default() as usize;
            bin.resize(bin.len().next_multiple_of(4), 0);
            data["byteOffset"] = json!(bin.len());
            bin.extend_from_slice(&old[off..off + len]);
            continue;
        }
        let (off, len) = (v["byteOffset"].as_u64().unwrap_or(0) as usize, v["byteLength"].as_u64().unwrap_or(0) as usize);
        let src = &old[off..off + len];
        while bin.len() % 4 != 0 {
            bin.push(0);
        }
        let how = v.as_object_mut().and_then(|o| o.remove("@filter"));
        let made = a.and_then(|a| {
            let count = a["count"].as_u64()? as usize;
            if v["target"].as_u64() == Some(34963) {
                let wide = a["componentType"].as_u64() == Some(5125);
                let idx: Vec<u32> = if wide { src.as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes(*c)).collect() } else { src.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c) as u32).collect() };
                let nv = idx.iter().max().map_or(0, |m| *m as usize + 1);
                return Some((meshopt::encode_index_buffer(&idx, nv).ok()?, "TRIANGLES", if wide { 4 } else { 2 }, count));
            }
            let stride = v["byteStride"].as_u64().map_or_else(|| size(a), |s| s as usize);
            Some((vertices(&src[..count * stride], stride)?, "ATTRIBUTES", stride, count))
        }).filter(|m| m.0.len() < len || how.is_some());
        match made {
            Some((data, mode, stride, count)) => {
                let mut e = json!({"buffer": 0, "byteOffset": bin.len(), "byteLength": data.len(), "byteStride": stride, "mode": mode, "count": count});
                if let Some(f) = how {
                    e["filter"] = f;
                }
                bin.extend_from_slice(&data);
                (v["buffer"], v["byteOffset"], v["byteLength"]) = (json!(1), json!(spare), json!(stride * count));
                spare += (stride * count).div_ceil(4) * 4;
                v["extensions"] = json!({EXT: e});
            }
            None => {
                v["byteOffset"] = json!(bin.len());
                bin.extend_from_slice(src);
            }
        }
    }
    (spare > 0).then_some(spare)
}

pub fn fallback(len: usize) -> Value {
    json!({"byteLength": len, "extensions": {EXT: {"fallback": true}}})
}
