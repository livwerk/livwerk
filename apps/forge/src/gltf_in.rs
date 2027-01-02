use engine_api::{ApiError, Value, json};
use std::path::Path;

fn bad(e: impl Into<String>) -> ApiError {
    ApiError::new("bad_file", e)
}

pub(crate) fn base64(s: &str) -> Result<Vec<u8>, ApiError> {
    let val = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        } as u32)
    };
    let (mut out, mut acc, mut n) = (Vec::with_capacity(s.len() * 3 / 4), 0u32, 0u32);
    for c in s.bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=') {
        acc = (acc << 6) | val(c).ok_or_else(|| bad("data: URI with invalid base64 characters"))?;
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((acc >> n) as u8);
        }
    }
    Ok(out)
}

fn unescape(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(x) = u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("zz"), 16) {
                out.push(x);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn load(uri: &str, dir: &Path) -> Result<Vec<u8>, ApiError> {
    if let Some(rest) = uri.strip_prefix("data:") {
        let (head, body) = rest.split_once(',').ok_or_else(|| bad("data: URI without a comma"))?;
        if !head.ends_with(";base64") {
            return Err(bad("Only base64 data: URIs are supported"));
        }
        return base64(body);
    }
    let rel = unescape(uri);
    let p = Path::new(&rel);
    let escapes = p.components().any(|c| !matches!(c, std::path::Component::Normal(_) | std::path::Component::CurDir));
    if rel.contains(':') || escapes {
        return Err(bad(format!("External files must be paths relative to the .gltf: {uri}")));
    }
    let full = dir.join(p);
    std::fs::read(&full).map_err(|e| bad(format!("Cannot read {}: {e}", full.display())))
}

fn mime(uri: &str) -> &'static str {
    let l = uri.to_ascii_lowercase();
    if l.ends_with(".jpg") || l.ends_with(".jpeg") { "image/jpeg" } else if l.ends_with(".ktx2") { "image/ktx2" } else if l.ends_with(".webp") { "image/webp" } else { "image/png" }
}

fn moved(v: &mut Value, base: &[u64]) -> Result<(), ApiError> {
    let b0 = base.get(v["buffer"].as_u64().unwrap_or(0) as usize).copied().filter(|b| *b != u64::MAX).ok_or_else(|| bad("A bufferView points to a buffer that does not exist or has no uri"))?;
    v["byteOffset"] = json!(b0 + v["byteOffset"].as_u64().unwrap_or(0));
    v["buffer"] = json!(0);
    Ok(())
}

fn pad4(v: &mut Vec<u8>, fill: u8) {
    while v.len() % 4 != 0 {
        v.push(fill);
    }
}

pub fn to_glb(json_bytes: &[u8], dir: &Path) -> Result<Vec<u8>, ApiError> {
    let mut doc: Value = serde_json::from_slice(json_bytes).map_err(|e| bad(format!("The .gltf is not valid JSON: {e}")))?;
    let mut bin: Vec<u8> = Vec::new();
    let mut base = Vec::new();
    for b in doc["buffers"].as_array().cloned().unwrap_or_default() {
        let Some(uri) = b["uri"].as_str() else {
            base.push(u64::MAX);
            continue;
        };
        let bytes = load(uri, dir)?;
        let want = b["byteLength"].as_u64().unwrap_or(bytes.len() as u64) as usize;
        if bytes.len() < want {
            return Err(bad(format!("Buffer {uri} is shorter than its byteLength")));
        }
        pad4(&mut bin, 0);
        base.push(bin.len() as u64);
        bin.extend_from_slice(&bytes[..want]);
    }
    for bv in doc["bufferViews"].as_array_mut().into_iter().flatten() {
        let mut squeezed = false;
        for key in ["KHR_meshopt_compression", "EXT_meshopt_compression"] {
            if bv["extensions"][key].is_object() {
                moved(&mut bv["extensions"][key], &base)?;
                squeezed = true;
            }
        }
        if !squeezed {
            moved(bv, &base)?;
        }
    }
    let mut new_views = Vec::new();
    let nviews = doc["bufferViews"].as_array().map_or(0, |v| v.len());
    for im in doc["images"].as_array_mut().into_iter().flatten() {
        let Some(uri) = im["uri"].as_str().map(str::to_string) else { continue };
        let bytes = load(&uri, dir)?;
        pad4(&mut bin, 0);
        new_views.push(json!({"buffer": 0, "byteOffset": bin.len(), "byteLength": bytes.len()}));
        bin.extend_from_slice(&bytes);
        let m = if uri.starts_with("data:") { uri[5..].split([';', ',']).next().unwrap_or("image/png").to_string() } else { mime(&uri).to_string() };
        let obj = im.as_object_mut().ok_or_else(|| bad("images holds an entry that is not an object"))?;
        obj.remove("uri");
        obj.insert("bufferView".into(), json!(nviews + new_views.len() - 1));
        obj.insert("mimeType".into(), json!(m));
    }
    if !new_views.is_empty() {
        match doc["bufferViews"].as_array_mut() {
            Some(v) => v.extend(new_views),
            None => doc["bufferViews"] = Value::Array(new_views),
        }
    }
    pad4(&mut bin, 0);
    doc["buffers"] = json!([{"byteLength": bin.len()}]);
    let mut js = serde_json::to_vec(&doc).map_err(|e| bad(e.to_string()))?;
    pad4(&mut js, b' ');
    let total = 12 + 8 + js.len() + 8 + bin.len();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(js.len() as u32).to_le_bytes());
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(&js);
    out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    out.extend_from_slice(b"BIN\0");
    out.extend_from_slice(&bin);
    Ok(out)
}
