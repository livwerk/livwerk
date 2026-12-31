use crate::model::{Material, MeshPart, Model, Node};
use engine_core_base::fm;
use engine_core_mesh::sweep::Sweep;
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, bevel, csg, lattice, modify, noise, normals, prims, sweep};
use glam::{Quat, Vec3};
use serde_json::Value;

pub const MAX_STEPS: usize = 512;
pub const MAX_TRIS: usize = 2_000_000;

fn f(a: &Value, k: &str, d: f32) -> f32 {
    a[k].as_f64().map_or(d, |x| x as f32)
}
fn u(a: &Value, k: &str, d: u32) -> u32 {
    a[k].as_u64().map_or(d, |x| x.min(u32::MAX as u64) as u32)
}
fn b(a: &Value, k: &str, d: bool) -> bool {
    a[k].as_bool().unwrap_or(d)
}
fn nums(v: &Value) -> Vec<f32> {
    v.as_array().map(|a| a.iter().filter_map(Value::as_f64).map(|x| x as f32).collect()).unwrap_or_default()
}
fn v3(a: &Value, k: &str, d: V3) -> V3 {
    match &a[k] {
        Value::Number(n) => [n.as_f64().unwrap_or(1.0) as f32; 3],
        v => match nums(v)[..] {
            [x, y, z] => [x, y, z],
            _ => d,
        },
    }
}
fn pts<const N: usize>(a: &Value, k: &str, least: usize) -> Result<Vec<[f32; N]>, String> {
    let list = a[k].as_array().ok_or_else(|| format!("{k} 要是一串点"))?;
    let out: Vec<[f32; N]> = list.iter().filter_map(|p| nums(p).try_into().ok()).collect();
    if out.len() != list.len() || out.len() < least {
        return Err(format!("{k} 要是至少 {least} 个 {N} 个数的点"));
    }
    Ok(out)
}
fn axis(a: &Value, k: &str, d: usize) -> Result<usize, String> {
    match a[k].as_str() {
        None => Ok(d),
        Some("x") => Ok(0),
        Some("y") => Ok(1),
        Some("z") => Ok(2),
        Some(s) => Err(format!("{k} 要是 x / y / z(给的是 {s})")),
    }
}
fn place(a: &Value) -> Xf {
    Xf::trs(v3(a, "at", [0.0; 3]), v3(a, "rot", [0.0; 3]), v3(a, "scale", [1.0; 3]))
}

pub fn mesh(steps: &Value, colors: &mut Vec<(String, [f32; 4])>) -> Result<Mesh, String> {
    let mut budget = MAX_STEPS;
    build(steps, colors, &mut budget)
}

fn build(steps: &Value, colors: &mut Vec<(String, [f32; 4])>, budget: &mut usize) -> Result<Mesh, String> {
    let list = steps.as_array().ok_or("配方要是一串 [步骤, {参数}]")?;
    let mut m = Mesh::new();
    let mut mat = "object".to_string();
    for (i, s) in list.iter().enumerate() {
        let (op, a) = (s[0].as_str().ok_or_else(|| format!("第 {} 步要写成 [\"步骤\", {{参数}}]", i + 1))?, &s[1]);
        *budget = budget.checked_sub(1).ok_or(format!("配方超过 {MAX_STEPS} 步"))?;
        let at = |e: String| format!("第 {} 步 {op}:{e}", i + 1);
        let part = match op {
            "box" => Some(prims::boxy(&mat, v3(a, "size", [1.0; 3]), f(a, "bevel", 0.0), u(a, "segs", 3))),
            "sphere" => Some(prims::sphere(&mat, v3(a, "r", [0.5; 3]), u(a, "segs", 32).clamp(3, 512), u(a, "rings", 16).clamp(2, 256))),
            "cylinder" => {
                let r = f(a, "r", 0.5);
                Some(prims::cylinder(&mat, r, f(a, "r_top", r), f(a, "h", 1.0), u(a, "segs", 32).clamp(3, 512), (b(a, "caps", true), b(a, "caps", true))))
            }
            "capsule" => Some(prims::capsule(&mat, f(a, "r", 0.25), f(a, "h", 1.0), u(a, "segs", 24).clamp(3, 512), u(a, "rings", 8).clamp(1, 128))),
            "torus" => Some(prims::torus(&mat, f(a, "r", 0.5), f(a, "tube", 0.1), u(a, "segs", 48).clamp(3, 512), u(a, "sides", 16).clamp(3, 256))),
            "plane" => {
                let c = nums(&a["cuts"]);
                Some(prims::plane(&mat, f(a, "w", 1.0), f(a, "d", 1.0), c.first().map_or(1, |x| *x as u32).clamp(1, 512), c.get(1).or(c.first()).map_or(1, |x| *x as u32).clamp(1, 512)))
            }
            "lathe" => Some(sweep::lathe(&mat, &pts::<2>(a, "profile", 2).map_err(at)?, u(a, "segs", 32).clamp(3, 512), b(a, "caps", true), f(a, "crease", 40.0))),
            "sweep" => {
                let path = pts::<3>(a, "path", 2).map_err(at)?;
                let section: Vec<V2> = if a["section"].is_array() {
                    pts::<2>(a, "section", 2).map_err(at)?
                } else {
                    let (r, n) = (f(a, "radius", 0.05), u(a, "sides", 12).clamp(3, 256));
                    (0..n).map(|i| {
                        let t = 2.0 * fm::PIF * i as f32 / n as f32;
                        [r * fm::cosf(t), r * fm::sinf(t)]
                    }).collect()
                };
                let scales = nums(&a["scales"]);
                let o = Sweep { scales: &scales, twist_deg: f(a, "twist", 0.0), closed: b(a, "closed", true), looped: b(a, "loop", false), caps: b(a, "caps", true), up: v3(a, "up", Y), crease_deg: f(a, "crease", 40.0), miter: b(a, "miter", false) };
                Some(sweep::sweep(&mat, &path, &section, &o))
            }
            "extrude" => {
                let holes: Vec<Vec<V2>> = a["holes"].as_array().into_iter().flatten().map(|h| pts::<2>(&serde_json::json!({ "h": h }), "h", 3)).collect::<Result<_, _>>().map_err(at)?;
                Some(sweep::extrude(&mat, &pts::<2>(a, "outline", 3).map_err(at)?, &holes, f(a, "depth", 0.1), f(a, "crease", 40.0)))
            }
            "group" => Some(build(&a["steps"], colors, budget).map_err(at)?),
            _ => None,
        };
        if let Some(p) = part {
            m.append(&p, place(a));
        } else {
            modify_step(&mut m, op, a, &mut mat, colors, budget).map_err(at)?;
        }
        if m.nt() > MAX_TRIS {
            return Err(format!("第 {} 步之后三角形超过 {MAX_TRIS} 个", i + 1));
        }
    }
    Ok(m)
}

fn modify_step(m: &mut Mesh, op: &str, a: &Value, mat: &mut String, colors: &mut Vec<(String, [f32; 4])>, budget: &mut usize) -> Result<(), String> {
    let crease = f(a, "crease", 40.0);
    match op {
        "mat" => {
            *mat = a["name"].as_str().unwrap_or("object").to_string();
            let c = nums(&a["color"]);
            let rgba = match c[..] {
                [r, g, bb] => [r, g, bb, 1.0],
                [r, g, bb, al] => [r, g, bb, al.clamp(0.0, 1.0)],
                _ => [0.8, 0.8, 0.8, 1.0],
            };
            match colors.iter_mut().find(|x| x.0 == *mat) {
                Some(x) => x.1 = rgba,
                None => colors.push((mat.clone(), rgba)),
            }
        }
        "subdivide" => {
            for _ in 0..u(a, "levels", 1).clamp(1, 5) {
                modify::subdivide(m, b(a, "smooth", true), f(a, "crease", 180.0));
            }
        }
        "solidify" => modify::solidify(m, f(a, "thickness", 0.01), crease),
        "displace" => {
            let (amount, freq, seed, oct, cells) = (f(a, "amount", 0.02), f(a, "freq", 4.0), u(a, "seed", 1), u(a, "octaves", 4).clamp(1, 8), a["kind"].as_str() == Some("cells"));
            let g = move |p: V3| -> f32 {
                let q = mul(p, freq);
                amount * if cells { noise::cells(q, seed).0 } else { noise::fbm(q, oct, 2.0, 0.5, seed) }
            };
            modify::displace(m, &g, f(a, "crease", 60.0));
        }
        "relax" => modify::relax(m, u(a, "iters", 5).min(1000), f(a, "amount", 0.5).clamp(0.0, 1.0), f(a, "crease", 180.0)),
        "twist" => modify::twist(m, axis(a, "axis", 1)?, f(a, "deg_per_m", 90.0)),
        "taper" => modify::taper(m, axis(a, "axis", 1)?, f(a, "from", 1.0), f(a, "to", 0.5), crease),
        "bend" => {
            let (k, t) = (axis(a, "axis", 1)?, axis(a, "toward", 0)?);
            if k == t {
                return Err("toward 不能和 axis 是同一根轴".into());
            }
            modify::bend(m, k, t, f(a, "deg", 45.0));
        }
        "bevel" => {
            bevel::bevel(m, f(a, "width", 0.01).max(0.0), u(a, "segments", 3), f(a, "angle", 30.0), f(a, "crease", 30.0));
        }
        "lattice" => {
            let r = nums(&a["res"]);
            let res = if r.len() == 3 { [r[0] as usize, r[1] as usize, r[2] as usize] } else { [3, 3, 3] };
            let (lo, hi) = m.bounds();
            let mut lat = lattice::Lattice::new(res, v3(a, "lo", lo), v3(a, "hi", hi));
            for mv in a["move"].as_array().into_iter().flatten() {
                let x = nums(mv);
                let i = (x.len() == 6).then(|| lat.at(x[0] as usize, x[1] as usize, x[2] as usize)).flatten().ok_or("move 的每项要写成 [i, j, k, dx, dy, dz](i j k 在格子里)")?;
                lat.pts[i] = add(lat.pts[i], [x[3], x[4], x[5]]);
            }
            lattice::deform(m, &lat, crease);
        }
        "mirror" => {
            let mut s = [1.0f32; 3];
            s[axis(a, "axis", 0)?] = -1.0;
            let copy = m.clone();
            m.append(&copy, Xf::scale(s));
        }
        "array" => {
            let (step, src) = (place(a), m.clone());
            let mut xf = step;
            for _ in 1..u(a, "count", 2).clamp(1, 10_000) {
                m.append(&src, xf);
                xf = step.mul(xf);
            }
        }
        "move" => m.transform(place(a)),
        "normals" => normals::auto(m, crease),
        "boolean" => {
            let op = match a["op"].as_str().unwrap_or("subtract") {
                "union" => csg::Op::Union,
                "subtract" => csg::Op::Subtract,
                "intersect" => csg::Op::Intersect,
                s => return Err(format!("op 要是 union / subtract / intersect(给的是 {s})")),
            };
            let other = build(&a["with"], colors, budget)?;
            *m = csg::boolean(m, &other, op, crease);
        }
        _ => return Err("不认识的步骤(造形:box sphere cylinder capsule torus plane lathe sweep extrude group;材质 mat;修改:subdivide solidify displace relax twist taper bend bevel lattice mirror array move normals boolean)".into()),
    }
    Ok(())
}

pub fn model(steps: &Value) -> Result<Model, String> {
    let mut colors = Vec::new();
    let m = mesh(steps, &mut colors)?;
    if m.nt() == 0 {
        return Err("配方造出来一个三角形也没有".into());
    }
    let node = Node { name: "recipe".to_string(), parent: -1, t: Vec3::ZERO, r: Quat::IDENTITY, s: Vec3::ONE };
    let mut parts = Vec::new();
    let mut materials = Vec::new();
    for (mi, name) in m.mats.iter().enumerate() {
        let (mut pos, mut nrm, mut uv, mut idx, mut map) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), vec![u32::MAX; m.nv()]);
        for t in (0..m.nt()).filter(|t| m.tri_mat[*t] as usize == mi) {
            for v in m.tri(t) {
                if map[v] == u32::MAX {
                    map[v] = pos.len() as u32;
                    (pos.push(m.pos[v]), nrm.push(m.nrm[v]), uv.push(m.uv[v]));
                }
                idx.push(map[v]);
            }
        }
        if idx.is_empty() {
            continue;
        }
        let n = pos.len();
        let color = colors.iter().find(|c| c.0 == *name).map_or([0.8, 0.8, 0.8, 1.0], |c| c.1);
        materials.push(Material { name: name.clone(), base_color: color, alpha_mode: if color[3] < 1.0 { "BLEND" } else { "OPAQUE" }.to_string(), ..Default::default() });
        parts.push(MeshPart { name: name.clone(), node: 0, material: materials.len() as i32 - 1, skin: -1, positions: pos, normals: nrm, uvs: uv, joints: vec![[0; 4]; n], weights: vec![[1.0, 0.0, 0.0, 0.0]; n], indices: idx, morphs: Vec::new(), morph_default: Vec::new(), dirs: Vec::new(), colors: Vec::new() });
    }
    let mut model = Model::new(vec![node], parts);
    model.materials = materials;
    Ok(model)
}
