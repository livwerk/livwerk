use crate::stage::Stage;
use engine_api::ApiError;
use engine_core_mesh::topo;
use engine_core_mesh::v::*;

pub struct Part {
    pub name: String,
    pub tris: Vec<[V3; 3]>,
}

pub fn parts(st: &Stage, ids: &[String]) -> Vec<Part> {
    ids.iter().map(|id| {
        let ob = &st.objs[id];
        let mirror = |x: Xf, t: [V3; 3]| if x.det() < 0.0 { [t[0], t[2], t[1]] } else { t };
        Part { name: id.clone(), tris: ob.places().into_iter().flat_map(|x| (0..ob.mesh.nt()).map(move |t| mirror(x, ob.mesh.tri_pos(t).map(|p| x.point(p))))).collect() }
    }).collect()
}

pub fn unit_scale(u: &str) -> Option<(f32, &'static str)> {
    match u {
        "mm" | "millimeter" => Some((1000.0, "millimeter")),
        "cm" | "centimeter" => Some((100.0, "centimeter")),
        "m" | "meter" => Some((1.0, "meter")),
        "inch" | "in" => Some((1000.0 / 25.4, "inch")),
        _ => None,
    }
}

fn to_print(p: V3, s: f32) -> V3 {
    [-p[0] * s, -p[2] * s, p[1] * s]
}

pub fn stl(parts: &[Part], scale: f32) -> Vec<u8> {
    let n: usize = parts.iter().map(|p| p.tris.len()).sum();
    let mut out = Vec::with_capacity(84 + n * 50);
    let mut head = b"Livwerk STL (right-handed, Z up)".to_vec();
    head.resize(80, b' ');
    out.extend_from_slice(&head);
    out.extend_from_slice(&(n as u32).to_le_bytes());
    for p in parts {
        for t in &p.tris {
            let [a, b, c] = [to_print(t[0], scale), to_print(t[2], scale), to_print(t[1], scale)];
            let nrm = norm_or(cross(sub(b, a), sub(c, a)), [0.0, 0.0, 1.0]);
            for v in [nrm, a, b, c] {
                for x in v {
                    out.extend_from_slice(&x.to_le_bytes());
                }
            }
            out.extend_from_slice(&[0, 0]);
        }
    }
    out
}

fn num(x: f32) -> String {
    let x = if x == 0.0 { 0.0 } else { x };
    let s = format!("{x}");
    s
}

pub fn threemf(parts: &[Part], scale: f32, unit: &str) -> Vec<u8> {
    let mut xml = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<model unit=\"{unit}\" xml:lang=\"en-US\" xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\">\n <metadata name=\"Application\">Livwerk</metadata>\n <resources>\n");
    for (k, p) in parts.iter().enumerate() {
        let flat: Vec<V3> = p.tris.iter().flat_map(|t| t.iter().copied()).collect();
        let w = topo::weld(&flat, 0.0);
        let name: String = p.name.chars().map(|c| if c == '"' || c == '<' || c == '>' || c == '&' { '_' } else { c }).collect();
        xml.push_str(&format!("  <object id=\"{}\" type=\"model\" name=\"{name}\">\n   <mesh>\n    <vertices>\n", k + 1));
        for &r in &w.rep {
            let q = to_print(flat[r as usize], scale);
            xml.push_str(&format!("     <vertex x=\"{}\" y=\"{}\" z=\"{}\"/>\n", num(q[0]), num(q[1]), num(q[2])));
        }
        xml.push_str("    </vertices>\n    <triangles>\n");
        for t in 0..p.tris.len() {
            let [a, b, c] = [w.class[t * 3], w.class[t * 3 + 1], w.class[t * 3 + 2]];
            if a == b || b == c || a == c {
                continue;
            }
            xml.push_str(&format!("     <triangle v1=\"{a}\" v2=\"{c}\" v3=\"{b}\"/>\n"));
        }
        xml.push_str("    </triangles>\n   </mesh>\n  </object>\n");
    }
    xml.push_str(" </resources>\n <build>\n");
    for k in 0..parts.len() {
        xml.push_str(&format!("  <item objectid=\"{}\"/>\n", k + 1));
    }
    xml.push_str(" </build>\n</model>\n");
    let types = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"model\" ContentType=\"application/vnd.ms-package.3dmanufacturing-3dmodel+xml\"/></Types>\n";
    let rels = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Target=\"/3D/3dmodel.model\" Id=\"rel0\" Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/></Relationships>\n";
    zip(&[("[Content_Types].xml", types.as_bytes()), ("_rels/.rels", rels.as_bytes()), ("3D/3dmodel.model", xml.as_bytes())])
}

fn crc32(d: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, e) in table.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
        }
        *e = c;
    }
    let mut c = 0xffff_ffffu32;
    for &b in d {
        c = table[((c ^ b as u32) & 0xff) as usize] ^ (c >> 8);
    }
    c ^ 0xffff_ffff
}

pub(crate) fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let (mut out, mut central) = (Vec::new(), Vec::new());
    for (name, data) in files {
        let packed = miniz_oxide::deflate::compress_to_vec(data, 6);
        let (crc, off) = (crc32(data), out.len() as u32);
        let head = |sig: u32, central: bool| {
            let mut h = Vec::new();
            h.extend_from_slice(&sig.to_le_bytes());
            if central {
                h.extend_from_slice(&20u16.to_le_bytes());
            }
            for x in [20u16, 0, 8, 0, 0x21] {
                h.extend_from_slice(&x.to_le_bytes());
            }
            for x in [crc, packed.len() as u32, data.len() as u32] {
                h.extend_from_slice(&x.to_le_bytes());
            }
            h.extend_from_slice(&(name.len() as u16).to_le_bytes());
            h.extend_from_slice(&0u16.to_le_bytes());
            if central {
                for x in [0u16, 0, 0] {
                    h.extend_from_slice(&x.to_le_bytes());
                }
                h.extend_from_slice(&0u32.to_le_bytes());
                h.extend_from_slice(&off.to_le_bytes());
            }
            h.extend_from_slice(name.as_bytes());
            h
        };
        out.extend_from_slice(&head(0x0403_4b50, false));
        out.extend_from_slice(&packed);
        central.extend_from_slice(&head(0x0201_4b50, true));
    }
    let (cd_off, cd_len) = (out.len() as u32, central.len() as u32);
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    for x in [0u16, 0, files.len() as u16, files.len() as u16] {
        out.extend_from_slice(&x.to_le_bytes());
    }
    out.extend_from_slice(&cd_len.to_le_bytes());
    out.extend_from_slice(&cd_off.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

pub struct Wall {
    pub min: f32,
    pub p5: f32,
    pub median: f32,
    pub thin_share: f32,
    pub no_hit: usize,
    pub worst: Vec<(V3, f32)>,
}

pub fn wall(tris: &[[V3; 3]], min_wall: f32, samples: usize) -> Result<Wall, ApiError> {
    let areas: Vec<f64> = tris.iter().map(|t| len(cross(sub(t[1], t[0]), sub(t[2], t[0]))) as f64 * 0.5).collect();
    let total: f64 = areas.iter().sum();
    if total <= 0.0 || samples == 0 {
        return Err(ApiError::bad_args("No surface area: empty mesh"));
    }
    let bvh = crate::ray::Bvh::build(tris);
    let (lo, hi) = tris.iter().flatten().fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| (vmin(lo, *p), vmax(hi, *p)));
    let reach = dist(lo, hi) * 2.0;
    let eps = dist(lo, hi) * 1e-6;
    let mut got: Vec<(f32, V3)> = Vec::new();
    let mut no_hit = 0;
    let (mut acc, mut t) = (0.0f64, 0usize);
    for k in 0..samples {
        let target = (k as f64 + 0.5) / samples as f64 * total;
        while t + 1 < tris.len() && acc + areas[t] < target {
            acc += areas[t];
            t += 1;
        }
        let (mut u, mut v) = (((k as f64 * 0.754_877_666_246_692_7) % 1.0) as f32, ((k as f64 * 0.569_840_290_998_053_3) % 1.0) as f32);
        if u + v > 1.0 {
            (u, v) = (1.0 - u, 1.0 - v);
        }
        let tr = tris[t];
        let p = add(tr[0], add(mul(sub(tr[1], tr[0]), u), mul(sub(tr[2], tr[0]), v)));
        let n = norm_or(cross(sub(tr[1], tr[0]), sub(tr[2], tr[0])), [0.0, 1.0, 0.0]);
        let d = mul(n, -1.0);
        match bvh.closest(p, d, eps, reach, &mut |tri, _, _, _| tri as usize != t) {
            Some(h) => got.push((h.t, p)),
            None => no_hit += 1,
        }
    }
    if got.is_empty() {
        return Err(ApiError::new("check_failed", "No inward rays hit the mesh. It may be open or have inward-facing normals").hint("Check for open edges and reversed faces with mesh.check {solid: true}"));
    }
    let mut th: Vec<f32> = got.iter().map(|g| g.0).collect();
    th.sort_by(|a, b| a.total_cmp(b));
    let pick = |q: f32| th[((th.len() - 1) as f32 * q) as usize];
    let thin = th.iter().filter(|x| **x < min_wall).count();
    let mut worst: Vec<(f32, V3)> = got.clone();
    worst.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1[0].total_cmp(&b.1[0])));
    Ok(Wall { min: th[0], p5: pick(0.05), median: pick(0.5), thin_share: thin as f32 / th.len() as f32, no_hit, worst: worst.into_iter().take(5).map(|(w, p)| (p, w)).collect() })
}
