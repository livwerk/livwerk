use serde_json::{Value, json};
use std::borrow::Cow;

const READS: [&str; 25] = [
    "EXT_mesh_gpu_instancing",
    "EXT_meshopt_compression",
    "EXT_texture_webp",
    "KHR_draco_mesh_compression",
    "KHR_gaussian_splatting",
    "KHR_implicit_shapes",
    "KHR_lights_punctual",
    "KHR_mesh_quantization",
    "KHR_meshopt_compression",
    "KHR_physics_rigid_bodies",
    "KHR_texture_basisu",
    "KHR_texture_transform",
    "KHR_materials_anisotropy",
    "KHR_materials_clearcoat",
    "KHR_materials_diffuse_transmission",
    "KHR_materials_dispersion",
    "KHR_materials_emissive_strength",
    "KHR_materials_ior",
    "KHR_materials_iridescence",
    "KHR_materials_sheen",
    "KHR_materials_specular",
    "KHR_materials_transmission",
    "KHR_materials_unlit",
    "KHR_materials_variants",
    "KHR_materials_volume",
];

const PACKED: [&str; 2] = ["KHR_meshopt_compression", "EXT_meshopt_compression"];
const PICTURES: [&str; 2] = ["KHR_texture_basisu", "EXT_texture_webp"];
const DRACO: &str = "KHR_draco_mesh_compression";
const MOST: usize = 2 << 30;

fn num(v: &Value) -> usize {
    v.as_u64().unwrap_or(0) as usize
}

fn list<'a>(json: &'a Value, key: &str) -> &'a [Value] {
    json[key].as_array().map_or(&[], |v| v.as_slice())
}

fn put(bin: &mut Vec<u8>, bytes: &[u8]) -> Result<usize, String> {
    while bin.len() % 4 != 0 {
        bin.push(0);
    }
    if bin.len() + bytes.len() > MOST {
        return Err("More than 2 GB after decompression".into());
    }
    bin.extend_from_slice(bytes);
    Ok(bin.len() - bytes.len())
}

fn meshopt(json: &mut Value, bin: &mut Cow<[u8]>) -> Result<(), String> {
    let find = |v: &Value| PACKED.iter().find_map(|k| v["extensions"].get(*k)).cloned();
    for i in 0..list(json, "bufferViews").len() {
        let Some(e) = find(&json["bufferViews"][i]) else { continue };
        if num(&e["buffer"]) != 0 {
            return Err(format!("bufferView {i}: its meshopt data is not in the binary chunk of the GLB"));
        }
        let (off, len, stride, count) = (num(&e["byteOffset"]), num(&e["byteLength"]), num(&e["byteStride"]), num(&e["count"]));
        if count.checked_mul(stride).is_none_or(|n| n > MOST) {
            return Err(format!("bufferView {i}: too large after decompression"));
        }
        let src = off.checked_add(len).and_then(|end| bin.get(off..end)).ok_or_else(|| format!("bufferView {i} is out of range"))?;
        let mode = e["mode"].as_str().unwrap_or("");
        let out = crate::meshopt_dec::decode(src, count, stride, mode, e["filter"].as_str().unwrap_or("NONE")).map_err(|e| format!("bufferView {i}:{e}"))?;
        let at = put(bin.to_mut(), &out)?;
        let mut v = json!({"buffer": 0, "byteOffset": at, "byteLength": out.len()});
        if mode == "ATTRIBUTES" {
            v["byteStride"] = json!(stride);
        }
        json["bufferViews"][i] = v;
    }
    Ok(())
}

fn packed(values: &[f32], ct: u64) -> Vec<u8> {
    values.iter().flat_map(|x| match ct {
        5120 => (*x as i8).to_le_bytes().to_vec(),
        5121 => (*x as u8).to_le_bytes().to_vec(),
        5122 => (*x as i16).to_le_bytes().to_vec(),
        5123 => (*x as u16).to_le_bytes().to_vec(),
        5125 => (*x as u32).to_le_bytes().to_vec(),
        _ => x.to_le_bytes().to_vec(),
    }).collect()
}

fn draco_prim(json: &mut Value, bin: &mut Cow<[u8]>, prim: &mut Value) -> Result<(), String> {
    let e = prim["extensions"][DRACO].clone();
    let v = list(json, "bufferViews").get(num(&e["bufferView"])).cloned().ok_or("Draco bufferView out of range")?;
    let (off, len) = (num(&v["byteOffset"]), num(&v["byteLength"]));
    let src = off.checked_add(len).and_then(|end| bin.get(off..end)).ok_or("Draco data out of range")?;
    let mut mesh = draco_core::Mesh::new();
    draco_core::MeshDecoder::new().decode(&mut draco_core::DecoderBuffer::new(src), &mut mesh).map_err(|e| format!("Cannot decompress Draco: {e}"))?;
    let n = mesh.num_points();
    let mut add = |bin: &mut Cow<[u8]>, bytes: &[u8], count: usize, ct: u64, ty: &str, norm: bool| -> Result<usize, String> {
        let at = put(bin.to_mut(), bytes)?;
        let doc = json.as_object_mut().ok_or("The JSON of the GLB is not an object")?;
        let views = doc.entry("bufferViews").or_insert(json!([])).as_array_mut().ok_or("bufferViews is not an array")?;
        views.push(json!({"buffer": 0, "byteOffset": at, "byteLength": bytes.len()}));
        let view = views.len() - 1;
        let accs = doc.entry("accessors").or_insert(json!([])).as_array_mut().ok_or("accessors is not an array")?;
        accs.push(json!({"bufferView": view, "componentType": ct, "count": count, "type": ty, "normalized": norm}));
        Ok(accs.len() - 1)
    };
    for (name, id) in e["attributes"].as_object().into_iter().flatten() {
        let a = mesh.attribute_by_unique_id(num(id) as u32).ok_or_else(|| format!("Draco has no attribute {name}"))?;
        let k = a.num_components() as usize;
        let ty = ["SCALAR", "VEC2", "VEC3", "VEC4"].get(k.wrapping_sub(1)).ok_or_else(|| format!("Draco attribute {name} has {k} components"))?;
        use draco_core::DataType as D;
        let ct = match a.data_type() {
            D::Int8 => 5120,
            D::Uint8 => 5121,
            D::Int16 => 5122,
            D::Uint16 => 5123,
            D::Uint32 => 5125,
            _ => 5126,
        };
        let i = add(bin, &packed(&a.read_f32s(n, k), ct), n, ct, ty, a.normalized())?;
        prim["attributes"][name.as_str()] = json!(i);
    }
    let idx: Vec<u8> = mesh.faces().iter().flatten().flat_map(|p| p.0.to_le_bytes()).collect();
    prim["indices"] = json!(add(bin, &idx, mesh.num_faces() * 3, 5125, "SCALAR", false)?);
    prim["mode"] = json!(4);
    Ok(())
}

fn draco(json: &mut Value, bin: &mut Cow<[u8]>) -> Result<(), String> {
    for m in 0..list(json, "meshes").len() {
        for p in 0..list(&json["meshes"][m], "primitives").len() {
            if json["meshes"][m]["primitives"][p]["extensions"][DRACO].is_object() {
                let mut prim = json["meshes"][m]["primitives"][p].take();
                draco_prim(json, bin, &mut prim).map_err(|e| format!("Mesh {m}, part {p}: {e}"))?;
                json["meshes"][m]["primitives"][p] = prim;
            }
        }
    }
    Ok(())
}

pub fn open<'a>(json: &mut Value, bin: &'a [u8]) -> Result<Cow<'a, [u8]>, String> {
    let strange: Vec<&str> = list(json, "extensionsRequired").iter().filter_map(Value::as_str).filter(|k| !READS.contains(k)).collect();
    if !strange.is_empty() {
        return Err(format!("This GLB requires extension {}, which is not supported yet", strange.join("、")));
    }
    let mut bin = Cow::Borrowed(bin);
    meshopt(json, &mut bin)?;
    draco(json, &mut bin)?;
    for t in json["textures"].as_array_mut().into_iter().flatten() {
        if let Some(s) = PICTURES.iter().find_map(|k| t["extensions"][*k]["source"].as_u64()) {
            t["source"] = json!(s);
        }
    }
    Ok(bin)
}
