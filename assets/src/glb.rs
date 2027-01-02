use serde_json::Value;
use std::borrow::Cow;

pub struct Glb<'a> {
    pub json: Value,
    pub bin: Cow<'a, [u8]>,
}

fn u32le(b: &[u8], at: usize) -> Result<u32, String> {
    b.get(at..at + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]])).ok_or_else(|| "The GLB file is cut off".to_string())
}

impl<'a> Glb<'a> {
    pub fn parse(bytes: &'a [u8]) -> Result<Glb<'a>, String> {
        if bytes.len() < 20 || &bytes[0..4] != b"glTF" {
            return Err("Not a GLB file (it does not start with glTF)".into());
        }
        if u32le(bytes, 4)? != 2 {
            return Err("Only glTF 2.0 is supported".into());
        }
        let json_len = u32le(bytes, 12)? as usize;
        if &bytes[16..20] != b"JSON" {
            return Err("The first GLB chunk is not JSON".into());
        }
        let json_end = 20 + json_len;
        let mut json: Value = serde_json::from_slice(bytes.get(20..json_end).ok_or("The JSON chunk of the GLB is cut off")?).map_err(|e| format!("Cannot parse the JSON of the GLB: {e}"))?;
        let mut bin: &[u8] = &[];
        if json_end + 8 <= bytes.len() {
            let n = u32le(bytes, json_end)? as usize;
            if &bytes[json_end + 4..json_end + 8] == b"BIN\0" {
                bin = bytes.get(json_end + 8..json_end + 8 + n).ok_or("The binary chunk of the GLB is cut off")?;
            }
        }
        let bin = crate::gltf_open::open(&mut json, bin)?;
        Ok(Glb { json, bin })
    }

    pub fn arr(&self, key: &str) -> &[Value] {
        self.json[key].as_array().map(|v| v.as_slice()).unwrap_or(&[])
    }

    pub fn view(&self, index: usize) -> Result<(&[u8], usize), String> {
        let v = self.arr("bufferViews").get(index).ok_or_else(|| format!("No bufferView {index}"))?;
        if v["buffer"].as_u64().unwrap_or(0) != 0 {
            return Err("Only the buffer embedded in the GLB is supported".into());
        }
        let off = v["byteOffset"].as_u64().unwrap_or(0) as usize;
        let len = v["byteLength"].as_u64().unwrap_or(0) as usize;
        let s = self.bin.get(off..off + len).ok_or_else(|| format!("bufferView {index} is out of range"))?;
        Ok((s, v["byteStride"].as_u64().unwrap_or(0) as usize))
    }

    pub fn floats(&self, index: usize) -> Result<(usize, Vec<f32>), String> {
        let a = self.arr("accessors").get(index).ok_or_else(|| format!("No accessor {index}"))?;
        let ncomp = comps(a["type"].as_str().unwrap_or(""))?;
        let count = a["count"].as_u64().unwrap_or(0) as usize;
        let ct = a["componentType"].as_u64().unwrap_or(0) as u32;
        let norm = a["normalized"].as_bool().unwrap_or(false);
        let mut out = vec![0f32; count * ncomp];
        if let Some(bv) = a["bufferView"].as_u64() {
            let (bytes, stride) = self.view(bv as usize)?;
            let base = a["byteOffset"].as_u64().unwrap_or(0) as usize;
            read_into(&mut out, bytes, base, stride, ct, ncomp, count, norm)?;
        }
        if let Some(sp) = a.get("sparse") {
            let n = sp["count"].as_u64().unwrap_or(0) as usize;
            let (ib, _) = self.view(sp["indices"]["bufferView"].as_u64().ok_or("A sparse accessor lacks indices")? as usize)?;
            let mut idx = vec![0f32; n];
            let ict = sp["indices"]["componentType"].as_u64().unwrap_or(0) as u32;
            read_into(&mut idx, ib, sp["indices"]["byteOffset"].as_u64().unwrap_or(0) as usize, 0, ict, 1, n, false)?;
            let (vb, _) = self.view(sp["values"]["bufferView"].as_u64().ok_or("A sparse accessor lacks values")? as usize)?;
            let mut vals = vec![0f32; n * ncomp];
            read_into(&mut vals, vb, sp["values"]["byteOffset"].as_u64().unwrap_or(0) as usize, 0, ct, ncomp, n, norm)?;
            for (k, i) in idx.iter().enumerate() {
                let i = *i as usize;
                if i >= count {
                    return Err("Index out of range in a sparse accessor".into());
                }
                out[i * ncomp..(i + 1) * ncomp].copy_from_slice(&vals[k * ncomp..(k + 1) * ncomp]);
            }
        }
        Ok((ncomp, out))
    }

    pub fn uints(&self, index: usize) -> Result<(usize, Vec<u32>), String> {
        let a = self.arr("accessors").get(index).ok_or_else(|| format!("No accessor {index}"))?;
        let ncomp = comps(a["type"].as_str().unwrap_or(""))?;
        let count = a["count"].as_u64().unwrap_or(0) as usize;
        let ct = a["componentType"].as_u64().unwrap_or(0) as u32;
        let (bytes, stride) = self.view(a["bufferView"].as_u64().ok_or("An integer accessor lacks its bufferView")? as usize)?;
        let base = a["byteOffset"].as_u64().unwrap_or(0) as usize;
        let size = comp_size(ct)?;
        let stride = if stride == 0 { size * ncomp } else { stride };
        let mut out = Vec::with_capacity(count * ncomp);
        for i in 0..count {
            for c in 0..ncomp {
                let at = base + i * stride + c * size;
                let b = bytes.get(at..at + size).ok_or("Accessor out of range")?;
                out.push(match ct {
                    5121 => b[0] as u32,
                    5123 => u16::from_le_bytes([b[0], b[1]]) as u32,
                    5125 => u32::from_le_bytes([b[0], b[1], b[2], b[3]]),
                    _ => return Err(format!("Component type {ct} is not supported in an integer accessor")),
                });
            }
        }
        Ok((ncomp, out))
    }
}

fn comps(ty: &str) -> Result<usize, String> {
    Ok(match ty {
        "SCALAR" => 1,
        "VEC2" => 2,
        "VEC3" => 3,
        "VEC4" => 4,
        "MAT4" => 16,
        _ => return Err(format!("Accessor type {ty} is not supported")),
    })
}

fn comp_size(ct: u32) -> Result<usize, String> {
    Ok(match ct {
        5120 | 5121 => 1,
        5122 | 5123 => 2,
        5125 | 5126 => 4,
        _ => return Err(format!("Component type {ct} is not supported")),
    })
}

#[allow(clippy::too_many_arguments)]
fn read_into(out: &mut [f32], bytes: &[u8], base: usize, stride: usize, ct: u32, ncomp: usize, count: usize, norm: bool) -> Result<(), String> {
    let size = comp_size(ct)?;
    let stride = if stride == 0 { size * ncomp } else { stride };
    for i in 0..count {
        for c in 0..ncomp {
            let at = base + i * stride + c * size;
            let b = bytes.get(at..at + size).ok_or("Accessor out of range")?;
            let v = match ct {
                5126 => f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
                5121 => b[0] as f32 / if norm { 255.0 } else { 1.0 },
                5120 => (b[0] as i8 as f32 / if norm { 127.0 } else { 1.0 }).max(if norm { -1.0 } else { f32::MIN }),
                5123 => u16::from_le_bytes([b[0], b[1]]) as f32 / if norm { 65535.0 } else { 1.0 },
                5122 => (i16::from_le_bytes([b[0], b[1]]) as f32 / if norm { 32767.0 } else { 1.0 }).max(if norm { -1.0 } else { f32::MIN }),
                _ => u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32,
            };
            out[i * ncomp + c] = v;
        }
    }
    Ok(())
}
