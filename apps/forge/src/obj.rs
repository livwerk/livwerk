use crate::glb_in::Loaded;
use crate::stage::{Alpha, Mat, Obj, Stage, Tex};
use engine_api::ApiError;
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, normals};
use std::collections::HashMap;
use std::fmt::Write;

fn bad(e: impl Into<String>) -> ApiError {
    ApiError::new("bad_file", e)
}

fn nums(it: &mut dyn Iterator<Item = &str>) -> Vec<f32> {
    it.filter_map(|x| x.parse::<f32>().ok()).collect()
}

fn mtl(text: &str, dir: &std::path::Path, prefix: &str, texs: &mut Vec<(String, Tex)>, notes: &mut Vec<String>) -> Vec<(String, Mat)> {
    let mut out: Vec<(String, Mat)> = Vec::new();
    for line in text.lines() {
        let mut it = line.split_whitespace();
        let key = it.next().unwrap_or("");
        let cur = out.last_mut();
        match (key, cur) {
            ("newmtl", _) => out.push((format!("{prefix}.{}", it.collect::<Vec<_>>().join(" ")), Mat::default())),
            ("Kd", Some(c)) => {
                let k = nums(&mut it);
                if k.len() >= 3 {
                    c.1.base = [k[0], k[1], k[2], c.1.base[3]];
                }
            }
            ("d", Some(c)) => {
                if let Some(d) = nums(&mut it).first() {
                    c.1.base[3] = *d;
                    if *d < 1.0 {
                        c.1.alpha = Alpha::Blend;
                    }
                }
            }
            ("map_Kd", Some(c)) => {
                let file = it.last().unwrap_or("");
                let p = dir.join(file);
                match crate::fence::read(&p).map_err(|e| e.msg).and_then(|_| std::fs::read(&p).map_err(|e| e.to_string())).and_then(|b| engine_assets::img::decode(&b)) {
                    Ok(im) => {
                        let tn = format!("{}.base", c.0);
                        texs.push((tn.clone(), Tex { w: im.width, h: im.height, px: im.data, srgb: true }));
                        c.1.base_tex = Some(tn);
                        c.1.base = [1.0, 1.0, 1.0, c.1.base[3]];
                    }
                    Err(e) => notes.push(format!("Cannot read texture {}: {e}", p.display())),
                }
            }
            _ => {}
        }
    }
    out
}

pub fn read(bytes: &[u8], id: &str, path: &std::path::Path) -> Result<Loaded, ApiError> {
    let text = std::str::from_utf8(bytes).map_err(|_| bad("The OBJ is not UTF-8 text"))?;
    let dir = path.parent().unwrap_or(std::path::Path::new("."));
    let (mut v, mut vt, mut vn): (Vec<V3>, Vec<V2>, Vec<V3>) = Default::default();
    let mut out = Loaded { objs: Vec::new(), mats: Vec::new(), texs: Vec::new(), rigs: Vec::new(), clips: Vec::new(), notes: Vec::new(), extra: Default::default() };
    let mut m = Mesh::new();
    let mut mat = m.mat("default");
    let mut corner: HashMap<(i64, i64, i64), u32> = HashMap::new();
    let mut has_n = true;
    for (ln, line) in text.lines().enumerate() {
        let mut it = line.split_whitespace();
        match it.next() {
            Some("v") => {
                let k = nums(&mut it);
                if k.len() < 3 {
                    return Err(bad(format!("Line {}: v has fewer than three numbers", ln + 1)));
                }
                v.push([-k[0], k[1], k[2]]);
            }
            Some("vt") => {
                let k = nums(&mut it);
                vt.push([k.first().copied().unwrap_or(0.0), 1.0 - k.get(1).copied().unwrap_or(0.0)]);
            }
            Some("vn") => {
                let k = nums(&mut it);
                if k.len() >= 3 {
                    vn.push(norm_or([-k[0], k[1], k[2]], Y));
                }
            }
            Some("usemtl") => mat = m.mat(&format!("{id}.{}", it.collect::<Vec<_>>().join(" "))),
            Some("mtllib") => {
                let p = dir.join(it.collect::<Vec<_>>().join(" "));
                match crate::fence::read(&p).map_err(|e| e.msg).and_then(|_| std::fs::read_to_string(&p).map_err(|e| e.to_string())) {
                    Ok(t) => out.mats.extend(mtl(&t, p.parent().unwrap_or(dir), id, &mut out.texs, &mut out.notes)),
                    Err(e) => out.notes.push(format!("Cannot read material library {}: {e}", p.display())),
                }
            }
            Some("f") => {
                let mut ids = Vec::new();
                for c in it {
                    let mut f = c.split('/');
                    let idx = |s: Option<&str>, n: usize| -> Option<i64> {
                        let x: i64 = s.filter(|s| !s.is_empty())?.parse().ok()?;
                        Some(if x < 0 { n as i64 + x } else { x - 1 })
                    };
                    let (a, b, c) = (idx(f.next(), v.len()), idx(f.next(), vt.len()), idx(f.next(), vn.len()));
                    let a = a.filter(|a| *a >= 0 && (*a as usize) < v.len()).ok_or_else(|| bad(format!("Line {}: a face uses a vertex that does not exist", ln + 1)))?;
                    let b = b.filter(|b| *b >= 0 && (*b as usize) < vt.len()).unwrap_or(-1);
                    let c = c.filter(|c| *c >= 0 && (*c as usize) < vn.len()).unwrap_or(-1);
                    has_n &= c >= 0;
                    let key = (a, b, c);
                    let i = *corner.entry(key).or_insert_with(|| m.push(v[a as usize], if c >= 0 { vn[c as usize] } else { Y }, if b >= 0 { vt[b as usize] } else { [0.0; 2] }, [255; 4]));
                    ids.push(i);
                }
                let n = ids.len();
                for k in 1..n.saturating_sub(1) {
                    m.push_tri(ids[0], ids[n - k], ids[n - k - 1], mat);
                }
            }
            _ => {}
        }
    }
    if m.nt() == 0 {
        return Err(bad("The OBJ has no faces"));
    }
    if !has_n {
        normals::auto(&mut m, 40.0);
    }
    out.objs.push((id.to_string(), Obj::new(m)));
    Ok(out)
}

pub fn write(st: &Stage, ids: &[String], mtl_name: &str) -> Result<(String, String, Vec<(String, String)>), ApiError> {
    let (mut o, mut mt) = (String::new(), String::new());
    let mut texs: Vec<(String, String)> = Vec::new();
    let _ = writeln!(o, "# Livwerk\nmtllib {mtl_name}");
    let mut base = 1usize;
    let mut done: Vec<String> = Vec::new();
    for id in ids {
        let ob = st.obj(id)?;
        let m = ob.whole();
        let _ = writeln!(o, "o {id}");
        for p in &m.pos {
            let _ = writeln!(o, "v {} {} {}", -p[0], p[1], p[2]);
        }
        for u in &m.uv {
            let _ = writeln!(o, "vt {} {}", u[0], 1.0 - u[1]);
        }
        for n in &m.nrm {
            let _ = writeln!(o, "vn {} {} {}", -n[0], n[1], n[2]);
        }
        for (mi, name) in m.mats.iter().enumerate() {
            let _ = writeln!(o, "usemtl {name}");
            let tris: Vec<usize> = (0..m.nt()).filter(|t| m.tri_mat[*t] as usize == mi).collect();
            let mut k = 0;
            while k < tris.len() {
                let [a, b, c] = m.tri(tris[k]).map(|x| x + base);
                if let Some(&t2) = tris.get(k + 1).filter(|t| **t == tris[k] + 1) {
                    let [a2, c2, d] = m.tri(t2).map(|x| x + base);
                    if a2 == a && c2 == c && d != b {
                        let _ = writeln!(o, "f {a}/{a}/{a} {d}/{d}/{d} {c}/{c}/{c} {b}/{b}/{b}");
                        k += 2;
                        continue;
                    }
                }
                let _ = writeln!(o, "f {a}/{a}/{a} {c}/{c}/{c} {b}/{b}/{b}");
                k += 1;
            }
            if !done.contains(name) {
                done.push(name.clone());
                let k = st.mat(name);
                let _ = writeln!(mt, "newmtl {name}\nKd {} {} {}\nd {}", k.base[0], k.base[1], k.base[2], k.base[3]);
                if let Some(t) = k.base_tex.as_ref().filter(|t| st.texs.contains_key(*t)) {
                    let file = format!("{}.png", t.replace(['/', '\\', ' '], "_"));
                    let _ = writeln!(mt, "map_Kd {file}");
                    texs.push((file, t.clone()));
                }
            }
        }
        base += m.nv();
    }
    Ok((o, mt, texs))
}
