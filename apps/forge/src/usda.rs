use crate::glb_in::Loaded;
use crate::stage::{Mat, Obj};
use engine_api::ApiError;
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, normals};
use std::collections::HashMap;

fn bad(e: impl Into<String>) -> ApiError {
    ApiError::new("bad_file", e)
}

#[derive(Default, Debug)]
struct Prim {
    kind: String,
    name: String,
    attrs: Vec<(String, String, String)>,
    kids: Vec<Prim>,
}

impl Prim {
    fn get(&self, key: &str) -> Option<&(String, String, String)> {
        self.attrs.iter().find(|a| a.0 == key)
    }
}

fn floats(s: &str) -> Vec<f32> {
    let mut out = Vec::new();
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c == b'-' || c == b'+' || c == b'.' || c.is_ascii_digit() {
            let st = i;
            i += 1;
            while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'.' || b[i] == b'e' || b[i] == b'E' || ((b[i] == b'-' || b[i] == b'+') && (b[i - 1] == b'e' || b[i - 1] == b'E'))) {
                i += 1;
            }
            if let Ok(x) = s[st..i].parse::<f32>() {
                out.push(x);
            }
        } else {
            i += 1;
        }
    }
    out
}

fn skip(b: &[u8], mut i: usize, open: u8, close: u8) -> usize {
    let mut depth = 0;
    let mut quote = false;
    while i < b.len() {
        let c = b[i];
        if c == b'"' {
            quote = !quote;
        } else if !quote {
            if c == open {
                depth += 1;
            } else if c == close {
                depth -= 1;
                if depth == 0 {
                    return i + 1;
                }
            }
        }
        i += 1;
    }
    b.len()
}

fn strip(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    for line in t.lines() {
        let mut q = false;
        let mut cut = line.len();
        for (k, c) in line.char_indices() {
            if c == '"' {
                q = !q;
            } else if c == '#' && !q {
                cut = k;
                break;
            }
        }
        out.push_str(&line[..cut]);
        out.push('\n');
    }
    out
}

fn body(s: &str) -> (Vec<(String, String, String)>, Vec<Prim>) {
    let b = s.as_bytes();
    let (mut attrs, mut kids) = (Vec::new(), Vec::new());
    let mut i = 0;
    while i < b.len() {
        while i < b.len() && (b[i] as char).is_whitespace() {
            i += 1;
        }
        if i >= b.len() {
            break;
        }
        let rest = &s[i..];
        if rest.starts_with("def ") || rest.starts_with("over ") || rest.starts_with("class ") {
            let q0 = rest.find('"').map(|k| i + k);
            let Some(q0) = q0 else { break };
            let q1 = s[q0 + 1..].find('"').map(|k| q0 + 1 + k).unwrap_or(q0);
            let head: Vec<&str> = s[i..q0].split_whitespace().collect();
            let kind = if head.len() >= 2 { head[1].to_string() } else { String::new() };
            let name = s[q0 + 1..q1].to_string();
            let mut j = q1 + 1;
            while j < b.len() && b[j] != b'{' && b[j] != b'(' {
                j += 1;
            }
            if j < b.len() && b[j] == b'(' {
                j = skip(b, j, b'(', b')');
                while j < b.len() && b[j] != b'{' {
                    j += 1;
                }
            }
            let end = skip(b, j, b'{', b'}');
            let (a, k) = body(&s[(j + 1).min(end)..end.saturating_sub(1).max(j + 1)]);
            kids.push(Prim { kind, name, attrs: a, kids: k });
            i = end;
            continue;
        }
        let Some(eq) = rest.find('=').filter(|e| !rest[..*e].contains('\n')) else {
            i += rest.find('\n').map(|k| k + 1).unwrap_or(rest.len());
            continue;
        };
        let lhs: Vec<&str> = rest[..eq].split_whitespace().collect();
        let key = lhs.last().copied().unwrap_or("").to_string();
        let mut j = i + eq + 1;
        while j < b.len() && b[j] == b' ' {
            j += 1;
        }
        let vend = match b.get(j) {
            Some(b'[') => skip(b, j, b'[', b']'),
            Some(b'(') => skip(b, j, b'(', b')'),
            _ => s[j..].find('\n').map(|k| j + k).unwrap_or(b.len()),
        };
        let val = s[j..vend].to_string();
        let mut k = vend;
        while k < b.len() && (b[k] == b' ' || b[k] == b'\t') {
            k += 1;
        }
        let mut meta = String::new();
        if b.get(k) == Some(&b'(') {
            let e = skip(b, k, b'(', b')');
            meta = s[k..e].to_string();
            k = e;
        }
        let interp = meta.split("interpolation").nth(1).and_then(|x| x.split('"').nth(1)).unwrap_or("").to_string();
        attrs.push((key, val, interp));
        i = k.max(i + 1);
    }
    (attrs, kids)
}

fn local_xf(p: &Prim) -> Xf {
    let order: Vec<String> = p.get("xformOpOrder").map(|a| a.1.split('"').enumerate().filter(|(k, _)| k % 2 == 1).map(|(_, x)| x.to_string()).collect()).unwrap_or_default();
    let mut m = Xf::ID;
    for op in &order {
        let Some(a) = p.get(op) else { continue };
        let f = floats(&a.1);
        let x = if op.starts_with("xformOp:translate") && f.len() >= 3 {
            Xf::translate([f[0], f[1], f[2]])
        } else if op.starts_with("xformOp:scale") && f.len() >= 3 {
            Xf::scale([f[0], f[1], f[2]])
        } else if op.starts_with("xformOp:rotateXYZ") && f.len() >= 3 {
            Xf::rotate(Z, f[2]).mul(Xf::rotate(Y, f[1])).mul(Xf::rotate(X, f[0]))
        } else if op.starts_with("xformOp:transform") && f.len() >= 16 {
            Xf { x: [f[0], f[1], f[2]], y: [f[4], f[5], f[6]], z: [f[8], f[9], f[10]], t: [f[12], f[13], f[14]] }
        } else {
            Xf::ID
        };
        m = m.mul(x);
    }
    m
}

struct Ctx<'a> {
    z_up: bool,
    unit: f32,
    id: &'a str,
    colors: HashMap<String, [f32; 3]>,
    out: Mesh,
    count: usize,
}

fn walk(p: &Prim, world: Xf, cx: &mut Ctx) {
    let world = world.mul(local_xf(p));
    if p.kind == "Mesh" {
        mesh(p, world, cx);
    }
    for k in &p.kids {
        walk(k, world, cx);
    }
}

fn mesh(p: &Prim, world: Xf, cx: &mut Ctx) {
    let pts: Vec<f32> = p.get("points").map(|a| floats(&a.1)).unwrap_or_default();
    let counts: Vec<usize> = p.get("faceVertexCounts").map(|a| floats(&a.1).iter().map(|x| *x as usize).collect()).unwrap_or_default();
    let fvi: Vec<usize> = p.get("faceVertexIndices").map(|a| floats(&a.1).iter().map(|x| *x as usize).collect()).unwrap_or_default();
    let np = pts.len() / 3;
    if np == 0 || fvi.iter().any(|i| *i >= np) {
        return;
    }
    let conv = |q: V3| -> V3 {
        let q = if cx.z_up { [q[0], q[2], -q[1]] } else { q };
        [-q[0] * cx.unit, q[1] * cx.unit, q[2] * cx.unit]
    };
    let nrm = p.get("normals").or_else(|| p.get("primvars:normals"));
    let nvals: Vec<f32> = nrm.map(|a| floats(&a.1)).unwrap_or_default();
    let ninterp = nrm.map(|a| a.2.as_str()).unwrap_or("vertex");
    let st = p.attrs.iter().find(|a| a.0.starts_with("primvars:") && !a.0.ends_with(":indices") && (a.0.ends_with(":st") || a.0.ends_with(":UVMap") || a.0.ends_with(":uv") || a.0 == "primvars:st"));
    let svals: Vec<f32> = st.map(|a| floats(&a.1)).unwrap_or_default();
    let sinterp = st.map(|a| if a.2.is_empty() { "vertex".to_string() } else { a.2.clone() }).unwrap_or_default();
    let sidx: Vec<usize> = st.and_then(|a| p.get(&format!("{}:indices", a.0))).map(|a| floats(&a.1).iter().map(|x| *x as usize).collect()).unwrap_or_default();
    let left = p.get("orientation").is_some_and(|a| a.1.contains("leftHanded"));
    let mat_rel = p.get("material:binding").map(|a| a.1.trim().trim_matches(['<', '>']).to_string());
    let mname = format!("{}.{}", cx.id, mat_rel.as_ref().and_then(|r| r.rsplit('/').next()).unwrap_or("default"));
    let mi = cx.out.mat(&mname);
    let mut corner: HashMap<(usize, usize, usize), u32> = HashMap::new();
    let (mut fv, mut face) = (0usize, 0usize);
    for &c in &counts {
        let mut ids = Vec::with_capacity(c);
        for k in 0..c {
            let Some(&pi) = fvi.get(fv + k) else { break };
            let ni = match ninterp { "faceVarying" => fv + k, "uniform" => face, _ => pi };
            let si0 = match sinterp.as_str() { "faceVarying" => fv + k, "uniform" => face, _ => pi };
            let si = if sidx.is_empty() { si0 } else { sidx.get(si0).copied().unwrap_or(0) };
            let key = (pi, if nvals.len() >= (ni + 1) * 3 { ni } else { usize::MAX }, if svals.len() >= (si + 1) * 2 { si } else { usize::MAX });
            let id = *corner.entry(key).or_insert_with(|| {
                let q = conv(world.point([pts[pi * 3], pts[pi * 3 + 1], pts[pi * 3 + 2]]));
                let n = if key.1 != usize::MAX { let n = world.normal([nvals[ni * 3], nvals[ni * 3 + 1], nvals[ni * 3 + 2]]); let n = if cx.z_up { [n[0], n[2], -n[1]] } else { n }; norm_or([-n[0], n[1], n[2]], Y) } else { Y };
                let uv = if key.2 != usize::MAX { [svals[si * 2], 1.0 - svals[si * 2 + 1]] } else { [0.0; 2] };
                cx.out.push(q, n, uv, [255; 4])
            });
            ids.push(id);
        }
        let flip = !left ^ (world.det() < 0.0);
        for k in 1..ids.len().saturating_sub(1) {
            if flip { cx.out.push_tri(ids[0], ids[k + 1], ids[k], mi) } else { cx.out.push_tri(ids[0], ids[k], ids[k + 1], mi) }
        }
        fv += c;
        face += 1;
    }
    if nvals.is_empty() {
        cx.count += 1;
    }
}

fn shader_colors(p: &Prim, mat: Option<&str>, out: &mut HashMap<String, [f32; 3]>) {
    let mat = if p.kind == "Material" { Some(p.name.as_str()) } else { mat };
    if p.kind == "Shader" {
        if let (Some(m), Some(a)) = (mat, p.get("inputs:diffuseColor")) {
            let f = floats(&a.1);
            if f.len() >= 3 {
                out.insert(m.to_string(), [f[0], f[1], f[2]]);
            }
        }
    }
    for k in &p.kids {
        shader_colors(k, mat, out);
    }
}

pub fn read(bytes: &[u8], id: &str) -> Result<crate::glb_in::Loaded, ApiError> {
    let text = std::str::from_utf8(bytes).map_err(|_| bad("The USD text is not UTF-8"))?;
    let text = strip(text);
    let head = &text[..text.find("def ").unwrap_or(text.len())];
    let meta = |k: &str| head.split(k).nth(1).map(|x| x.split('\n').next().unwrap_or("").to_string());
    let z_up = meta("upAxis").is_some_and(|x| x.contains('Z'));
    let unit = meta("metersPerUnit").and_then(|x| floats(&x).first().copied()).unwrap_or(0.01);
    let (_, prims) = body(&text[head.len()..]);
    let mut colors = HashMap::new();
    for p in &prims {
        shader_colors(p, None, &mut colors);
    }
    let mut cx = Ctx { z_up, unit, id, colors, out: Mesh::new(), count: 0 };
    for p in &prims {
        walk(p, Xf::ID, &mut cx);
    }
    if cx.out.nt() == 0 {
        return Err(bad("The USD has no readable Mesh"));
    }
    let mut m = cx.out;
    if cx.count > 0 {
        normals::auto(&mut m, 40.0);
    }
    let mats = cx.colors.iter().filter(|(k, _)| m.mats.contains(&format!("{id}.{k}"))).map(|(k, c)| (format!("{id}.{k}"), Mat { base: [c[0], c[1], c[2], 1.0], ..Mat::default() })).collect();
    Ok(Loaded { objs: vec![(id.to_string(), Obj::new(m))], mats, texs: Vec::new(), rigs: Vec::new(), clips: Vec::new(), notes: Vec::new(), extra: Default::default() })
}
