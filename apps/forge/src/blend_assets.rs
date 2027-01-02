use crate::blend::{Blend, View};
use crate::blend_mesh::{apply, world};
use crate::cmd_blend::id_name;
use engine_api::{ApiError, Value, json};

fn bad(e: impl Into<String>) -> ApiError {
    ApiError::new("bad_file", e)
}

pub fn packed<'a>(im: &View<'a>) -> Result<Option<&'a [u8]>, ApiError> {
    let mut pf = if im.has("packedfile") { im.deref("packedfile", "PackedFile")? } else { None };
    if pf.is_none() && im.has("packedfiles") {
        for ipf in im.list("packedfiles", "ImagePackedFile", 10_000)? {
            pf = ipf.deref("packedfile", "PackedFile")?;
            if pf.is_some() {
                break;
            }
        }
    }
    let Some(pf) = pf else { return Ok(None) };
    let size = pf.int("size")?.max(0) as usize;
    let data = im.b.bytes_at(pf.ptr("data")?).ok_or_else(|| bad("The packed file has no data block"))?;
    if data.len() < size {
        return Err(bad("The packed file is shorter than recorded"));
    }
    Ok(Some(&data[..size]))
}

pub fn image_path(im: &View) -> Result<String, ApiError> {
    im.text(im.pick(&["filepath", "name"]).ok_or_else(|| bad("Image has no path field"))?)
}

pub fn magic(d: &[u8]) -> &'static str {
    match d {
        [0x89, b'P', b'N', b'G', ..] => "png",
        [0xff, 0xd8, ..] => "jpg",
        [b'D', b'D', b'S', b' ', ..] => "dds",
        [b'B', b'M', ..] => "bmp",
        [0x76, 0x2f, 0x31, 0x01, ..] => "exr",
        [b'#', b'?', ..] => "hdr",
        [b'I', b'I', 0x2a, 0, ..] | [b'M', b'M', 0, 0x2a, ..] => "tiff",
        [b'R', b'I', b'F', b'F', ..] => "webp",
        _ => "?",
    }
}

pub fn id_at(b: &Blend, addr: u64) -> Option<(String, String)> {
    let code = b.block_at(addr)?.code();
    let v = b.view_as(addr, "ID").ok()??;
    Some((code, v.text("name").ok()?.chars().skip(2).collect()))
}

pub fn ptrs(b: &Blend, addr: u64, n: usize) -> Vec<u64> {
    let Some(blk) = b.block_at(addr) else { return Vec::new() };
    let ps = if b.ptr8 { 8 } else { 4 };
    (0..n.min(blk.len / ps)).filter_map(|i| b.ptr_at(blk.start + i * ps).ok()).collect()
}

pub fn slots(ob: &View, me: &View) -> Result<Vec<u64>, ApiError> {
    let b = ob.b;
    let n = me.int("totcol")?.clamp(0, 4096) as usize;
    let mut out = ptrs(b, me.ptr("mat")?, n);
    out.resize(n, 0);
    let on = ob.int("totcol")?.clamp(0, 4096) as usize;
    let (omat, bits) = (ptrs(b, ob.ptr("mat")?, on), b.bytes_at(ob.ptr("matbits")?).unwrap_or(&[]));
    for (i, s) in out.iter_mut().enumerate() {
        if bits.get(i).is_some_and(|x| *x != 0) {
            *s = omat.get(i).copied().unwrap_or(0);
        }
    }
    Ok(out)
}

fn images(b: &Blend) -> Result<Vec<Value>, ApiError> {
    let mut out = Vec::new();
    for k in b.blocks.iter().filter(|k| &k.code == b"IM\0\0") {
        let im = b.view(k, 0)?;
        let p = packed(&im)?;
        let cs = if im.has("colorspace_settings") { im.sub("colorspace_settings")?.text("name").unwrap_or_default() } else { String::new() };
        out.push(json!({"name": id_name(&im)?, "path": image_path(&im)?, "source": im.int("source").ok(), "packed": p.map(|d| d.len()), "format": p.map(magic), "colorspace": cs}));
    }
    Ok(out)
}

fn tree(nt: &View) -> Result<Value, ApiError> {
    let b = nt.b;
    let mut nodes = Vec::new();
    for n in nt.list("nodes", "bNode", 100_000)? {
        let val = |s: &View| -> Value {
            let p = s.ptr("default_value").unwrap_or(0);
            let st = b.block_at(p).map_or("", |k| b.dna.type_name(k.sdna));
            match b.view_as(p, st).ok().flatten() {
                Some(v) if st == "bNodeSocketValueFloat" => json!(v.f32("value").ok()),
                Some(v) if st == "bNodeSocketValueRGBA" => json!(v.f32n("value", 4).ok()),
                Some(v) if st == "bNodeSocketValueVector" => json!(v.f32n("value", 3).ok()),
                _ => Value::Null,
            }
        };
        let ins: Vec<Value> = n.list("inputs", "bNodeSocket", 10_000)?.iter().map(|s| json!({"name": s.text("name").unwrap_or_default(), "ident": if s.has("identifier") { s.text("identifier").unwrap_or_default() } else { String::new() }, "value": val(s)})).collect();
        let outs: Vec<String> = n.list("outputs", "bNodeSocket", 10_000)?.iter().map(|s| s.text("name").unwrap_or_default()).collect();
        nodes.push(json!({"idname": n.text("idname")?, "name": n.text("name")?, "label": n.text("label")?, "muted": n.int("flag")? & (1 << 9) != 0,
            "id": id_at(b, n.ptr("id")?).map(|(c, n)| format!("{c}:{n}")), "custom1": n.int("custom1").ok(), "inputs": ins, "outputs": outs}));
    }
    let name = |addr: u64, ty: &str| b.view_as(addr, ty).ok().flatten().and_then(|v| v.text("name").ok()).unwrap_or_default();
    let mut links = Vec::new();
    for l in nt.list("links", "bNodeLink", 1_000_000)? {
        let ident = |addr: u64| b.view_as(addr, "bNodeSocket").ok().flatten().filter(|v| v.has("identifier")).and_then(|v| v.text("identifier").ok()).unwrap_or_default();
        links.push(json!([name(l.ptr("fromnode")?, "bNode"), name(l.ptr("fromsock")?, "bNodeSocket"), name(l.ptr("tonode")?, "bNode"), name(l.ptr("tosock")?, "bNodeSocket"), ident(l.ptr("tosock")?)]));
    }
    Ok(json!({"nodes": nodes, "links": links}))
}

fn materials(b: &Blend) -> Result<Vec<Value>, ApiError> {
    let mut users: std::collections::HashMap<u64, usize> = std::collections::HashMap::new();
    for k in b.blocks.iter().filter(|k| &k.code == b"OB\0\0") {
        let ob = b.view(k, 0)?;
        let data = ob.ptr("data")?;
        if b.block_at(data).map(|d| &d.code[..2]) == Some(b"ME") {
            if let Some(me) = b.view_as(data, "Mesh")? {
                for m in slots(&ob, &me)? {
                    *users.entry(m).or_default() += 1;
                }
            }
        }
    }
    let mut out = Vec::new();
    for k in b.blocks.iter().filter(|k| &k.code == b"MA\0\0") {
        let ma = b.view(k, 0)?;
        let nt = if ma.has("nodetree") { ma.deref("nodetree", "bNodeTree")? } else { None };
        out.push(json!({"name": id_name(&ma)?, "users": users.get(&k.old).copied().unwrap_or(0), "use_nodes": ma.int("use_nodes").ok(),
            "blend_method": ma.int("blend_method").ok(), "blend_flag": ma.int("blend_flag").ok(), "alpha_threshold": ma.f32("alpha_threshold").ok(), "blend_shadow": ma.int("blend_shadow").ok(),
            "color": [ma.f32("r").ok(), ma.f32("g").ok(), ma.f32("b").ok(), ma.f32("a").ok()], "metallic": ma.f32("metallic").ok(), "roughness": ma.f32("roughness").ok(),
            "tree": nt.map(|t| tree(&t)).transpose()?}));
    }
    Ok(out)
}

pub fn to_engine(p: [f32; 3]) -> [f32; 3] {
    [-p[0], p[2], -p[1]]
}

fn lights_cameras(b: &Blend) -> Result<(Vec<Value>, Vec<Value>), ApiError> {
    let (mut lights, mut cams) = (Vec::new(), Vec::new());
    let hidden = crate::blend_vis::hidden(b)?.unwrap_or_default();
    for k in b.blocks.iter().filter(|k| &k.code == b"OB\0\0") {
        let ob = b.view(k, 0)?;
        let data = ob.ptr("data")?;
        let Some(code) = b.block_at(data).map(|d| d.code()) else { continue };
        if code != "LA" && code != "CA" {
            continue;
        }
        let m = world(&ob)?;
        let dir = |v: [f32; 3]| to_engine([m[0][0] * v[0] + m[1][0] * v[1] + m[2][0] * v[2], m[0][1] * v[0] + m[1][1] * v[1] + m[2][1] * v[2], m[0][2] * v[0] + m[1][2] * v[1] + m[2][2] * v[2]]);
        let pos = to_engine(apply(&m, [0.0; 3]));
        let unit = |v: [f32; 3]| { let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-12); [v[0] / l, v[1] / l, v[2] / l] };
        let len = |c: usize| (m[c][0] * m[c][0] + m[c][1] * m[c][1] + m[c][2] * m[c][2]).sqrt();
        let scale = [len(0), len(1), len(2)];
        let (fwd, up) = (unit(dir([0.0, 0.0, -1.0])), unit(dir([0.0, 1.0, 0.0])));
        if code == "LA" {
            let Some(la) = b.view_as(data, if b.dna.find("Light").is_some() { "Light" } else { "Lamp" })? else { continue };
            lights.push(json!({"name": id_name(&ob)?, "data": id_name(&la)?, "type": la.int("type").ok(), "color": [la.f32("r").ok(), la.f32("g").ok(), la.f32("b").ok()],
                "energy": la.f32("energy").ok(), "spotsize": la.f32("spotsize").ok(), "spotblend": la.f32("spotblend").ok(),
                "radius": la.f32("radius").ok().or_else(|| (la.int("type").ok() != Some(4)).then(|| la.f32("area_size").ok()).flatten()),
                "shadow": la.int("mode").ok().map(|m| m & 1 != 0),
                "area": [la.f32("area_size").ok(), la.f32("area_sizey").ok()], "area_shape": la.int("area_shape").ok(), "sun_angle": la.f32("sun_angle").ok(),
                "position": pos, "forward": fwd, "scale": scale, "axis_x": unit(dir([1.0, 0.0, 0.0])), "axis_y": unit(dir([0.0, 1.0, 0.0])), "hidden": hidden.get(&k.old)}));
        } else if let Some(ca) = b.view_as(data, "Camera")? {
            cams.push(json!({"name": id_name(&ob)?, "position": pos, "forward": fwd, "up": up, "lens": ca.f32("lens").ok(), "sensor_x": ca.f32("sensor_x").ok(),
                "sensor_y": ca.f32("sensor_y").ok(), "sensor_fit": ca.int("sensor_fit").ok(), "clip": [ca.f32("clipsta").ok(), ca.f32("clipend").ok()]}));
        }
    }
    Ok((lights, cams))
}

fn volumes(b: &Blend) -> Result<Vec<Value>, ApiError> {
    let hidden = crate::blend_vis::hidden(b)?.unwrap_or_default();
    let mut out = Vec::new();
    for k in b.blocks.iter().filter(|k| &k.code == b"OB\0\0") {
        let ob = b.view(k, 0)?;
        let data = ob.ptr("data")?;
        if b.block_at(data).map(|d| &d.code[..2]) != Some(b"ME") {
            continue;
        }
        let Some(me) = b.view_as(data, "Mesh")? else { continue };
        for addr in slots(&ob, &me)? {
            let Some(ma) = b.view_as(addr, "Material")? else { continue };
            let Some(nt) = (if ma.has("nodetree") { ma.deref("nodetree", "bNodeTree")? } else { None }) else { continue };
            let t = crate::blend_tree::Tree::read(&nt)?;
            let Some(v) = t.volume() else { continue };
            let num = |n: &str| v.input(n).and_then(|s| t.float(v, s));
            let col = |n: &str| v.input(n).and_then(|s| t.rgba(s)).map(|c| [c[0], c[1], c[2]]);
            let (sm, m) = (crate::blend_smesh::read(&me)?, world(&ob)?);
            let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
            for p in &sm.pos {
                let q = to_engine(apply(&m, *p));
                for c in 0..3 {
                    lo[c] = lo[c].min(q[c]);
                    hi[c] = hi[c].max(q[c]);
                }
            }
            out.push(json!({"object": id_name(&ob)?, "material": id_name(&ma)?, "node": v.idname, "density": num("Density"), "anisotropy": num("Anisotropy"), "color": col("Color"),
                "absorption_color": col("Absorption Color"), "emission_strength": num("Emission Strength"), "emission_color": col("Emission Color"),
                "min": lo, "max": hi, "surface_too": !t.volume_only(), "hidden": hidden.get(&k.old)}));
        }
    }
    Ok(out)
}

pub fn assets(b: &Blend) -> Result<Value, ApiError> {
    let groups: Vec<Value> = b.blocks.iter().filter(|k| &k.code == b"NT\0\0").map(|k| { let t = b.view(k, 0)?; Ok(json!({"name": id_name(&t)?, "tree": tree(&t)?})) }).collect::<Result<_, ApiError>>()?;
    let (lights, cameras) = lights_cameras(b)?;
    let worlds: Vec<Value> = b.blocks.iter().filter(|k| &k.code == b"WO\0\0").map(|k| {
        let w = b.view(k, 0)?;
        let nt = if w.has("nodetree") { w.deref("nodetree", "bNodeTree")? } else { None };
        Ok(json!({"name": id_name(&w)?, "color": [w.f32("horr").ok(), w.f32("horg").ok(), w.f32("horb").ok()], "tree": nt.map(|t| tree(&t)).transpose()?}))
    }).collect::<Result<_, ApiError>>()?;
    Ok(json!({"version": b.version, "images": images(b)?, "materials": materials(b)?, "node_groups": groups, "lights": lights, "cameras": cameras, "volumes": volumes(b)?, "worlds": worlds}))
}
