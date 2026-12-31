use crate::args;
use crate::stage::Stage;
use engine_api::{ApiError, Value};
use engine_core_mesh::select;
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, Xf};

pub struct Sel {
    pub tris: Vec<bool>,
    pub soft: f32,
}

impl Sel {
    pub fn count(&self) -> usize {
        self.tris.iter().filter(|x| **x).count()
    }
    pub fn weights(&self, m: &Mesh) -> Vec<f32> {
        select::weights(m, &self.tris, self.soft)
    }
}

pub const TY: &str = "object";
pub const DOC: &str = "Selection: restrict the operation to part of an object. Omit for the entire object. See livwerk help mesh.select.";

fn bad(why: impl Into<String>, v: &Value) -> ApiError {
    args::bad("sel", why, v).hint("See livwerk help mesh.select for selection syntax.")
}

fn num3(v: &Value) -> Option<V3> {
    let a = v.as_array().filter(|a| a.len() == 3)?;
    Some([a[0].as_f64()? as f32, a[1].as_f64()? as f32, a[2].as_f64()? as f32])
}

pub fn opt(st: &Stage, id: &str, a: &Value) -> Result<Option<Sel>, ApiError> {
    if a["sel"].is_null() {
        return Ok(None);
    }
    let ob = st.obj(id)?;
    let tris = eval(st, &ob.mesh, ob.xf, &a["sel"])?;
    let soft = a["sel"]["soft"].as_f64().map_or(0.0, |x| x as f32);
    if !(soft >= 0.0 && soft.is_finite()) {
        return Err(bad("soft must be a non-negative number in meters.", &a["sel"]));
    }
    Ok(Some(Sel { tris, soft }))
}

pub fn need(st: &Stage, id: &str, a: &Value) -> Result<Option<Sel>, ApiError> {
    let s = opt(st, id, a)?;
    if let Some(x) = &s {
        if x.count() == 0 {
            let ob = st.obj(id)?;
            let (lo, hi) = ob.mesh.bounds();
            return Err(bad("No faces matched this selection.", &a["sel"])
                .with("bounds_world", serde_json::json!([ob.xf.point(lo), ob.xf.point(hi)]))
                .with("mats", ob.mesh.mats.clone())
                .with("groups", select::groups(&ob.mesh)));
        }
    }
    Ok(s)
}

pub fn eval(st: &Stage, m: &Mesh, xf: Xf, s: &Value) -> Result<Vec<bool>, ApiError> {
    let o = s.as_object().ok_or_else(|| bad("must be an object, e.g. {\"mat\": \"wood\"} or {\"y\": [null, 0.05]}", s))?;
    let nt = m.nt();
    let mut out = vec![true; nt];
    let cent: Vec<V3> = (0..nt).map(|t| {
        let [a, b, c] = m.tri_pos(t);
        xf.point(mul(add(add(a, b), c), 1.0 / 3.0))
    }).collect();
    let mut and = |f: &dyn Fn(usize) -> bool| {
        for (t, x) in out.iter_mut().enumerate() {
            *x = *x && f(t);
        }
    };
    for (k, v) in o {
        match k.as_str() {
            "grow" | "shrink" | "soft" => {}
            "all" => {
                let all = v.as_bool().ok_or_else(|| bad("all must be true or false.", s))?;
                and(&|_| all);
            }
            "mat" => {
                let names: Vec<String> = match v {
                    Value::String(x) => vec![x.clone()],
                    Value::Array(l) => l.iter().filter_map(|x| x.as_str().map(str::to_string)).collect(),
                    _ => return Err(bad("mat must be a material name or a list of material names.", s)),
                };
                for n in &names {
                    if !m.mats.contains(n) {
                        return Err(bad(format!("This object has no material named {n}."), s).with("mats", m.mats.clone()));
                    }
                }
                and(&|t| names.contains(&m.mats[m.tri_mat[t] as usize]));
            }
            "group" => {
                let name = v.as_str().ok_or_else(|| bad("group must name a vertex group.", s))?;
                let g = select::group(m, name).ok_or_else(|| bad(format!("This object has no vertex group named {name}. Pass name to mesh.select to save one."), s).with("groups", select::groups(m)))?;
                and(&|t| g[t]);
            }
            "tris" => {
                let list: Vec<usize> = v.as_array().map(|l| l.iter().filter_map(|x| x.as_u64().map(|x| x as usize)).collect()).unwrap_or_default();
                let mut pick = vec![false; nt];
                for t in list.into_iter().filter(|t| *t < nt) {
                    pick[t] = true;
                }
                and(&|t| pick[t]);
            }
            "box" => {
                let (lo, hi) = (num3(&v["min"]), num3(&v["max"]));
                let (Some(lo), Some(hi)) = (lo, hi) else { return Err(bad("box must be {min: [x, y, z], max: [x, y, z]}", s)) };
                and(&|t| (0..3).all(|i| cent[t][i] >= lo[i] && cent[t][i] <= hi[i]));
            }
            "sphere" => {
                let (Some(at), Some(r)) = (num3(&v["at"]), v["r"].as_f64()) else { return Err(bad("sphere must be {at: [x, y, z], r: radius}", s)) };
                let r2 = (r * r) as f32;
                and(&|t| { let d = sub(cent[t], at); dot(d, d) <= r2 });
            }
            "x" | "y" | "z" => {
                let i = (k.as_bytes()[0] - b'x') as usize;
                let r = v.as_array().filter(|r| r.len() == 2).ok_or_else(|| bad(format!("{k} must be [min, max]. Use null for an unbounded end."), s))?;
                let (lo, hi) = (r[0].as_f64().map_or(f32::MIN, |x| x as f32), r[1].as_f64().map_or(f32::MAX, |x| x as f32));
                and(&|t| cent[t][i] >= lo && cent[t][i] <= hi);
            }
            "facing" => {
                let d = num3(&v["dir"]).or_else(|| num3(v)).ok_or_else(|| bad("facing must be {dir: [x, y, z], deg: degrees}", s))?;
                let d = norm_or(d, Y);
                let c = engine_core_base::fm::cosf(rad(v["deg"].as_f64().unwrap_or(45.0) as f32));
                and(&|t| dot(norm(xf.normal(m.face_normal(t))), d) >= c);
            }
            "part" => {
                let want: Vec<u32> = match v {
                    Value::Number(n) => vec![n.as_u64().unwrap_or(0) as u32],
                    Value::Array(l) => l.iter().filter_map(|x| x.as_u64().map(|x| x as u32)).collect(),
                    _ => return Err(bad("part must be a component index or a list of indices. Index 0 is the largest component.", s)),
                };
                let (pa, _) = select::parts(m);
                and(&|t| want.contains(&pa[t]));
            }
            "near" => {
                let (Some(other), Some(d)) = (v["obj"].as_str(), v["dist"].as_f64()) else { return Err(bad("near must be {obj: objectName, dist: meters}", s)) };
                let ob = st.obj(other)?;
                let soup: Vec<[V3; 3]> = (0..ob.mesh.nt()).map(|t| ob.mesh.tri_pos(t).map(|p| ob.xf.point(p))).collect();
                let bvh = crate::ray::Bvh::build(&soup);
                let hit: Vec<bool> = cent.iter().map(|c| bvh.nearest(*c, d as f32).is_some()).collect();
                and(&|t| hit[t]);
            }
            "inside" => {
                let Some(other) = v["obj"].as_str() else { return Err(bad("inside must be {obj: objectName, reach?: meters}", s)) };
                let reach = v["reach"].as_f64().unwrap_or(0.05) as f32;
                let ob = st.obj(other)?;
                let soup: Vec<[V3; 3]> = (0..ob.mesh.nt()).map(|t| ob.mesh.tri_pos(t).map(|p| ob.xf.point(p))).collect();
                let bvh = crate::ray::Bvh::build(&soup);
                let hit: Vec<bool> = cent.iter().map(|c| bvh.nearest(*c, reach).is_some_and(|(t, q, _)| {
                    let f = soup[t as usize];
                    dot(sub(*c, q), cross(sub(f[1], f[0]), sub(f[2], f[0]))) < 0.0
                })).collect();
                and(&|t| hit[t]);
            }
            "color" => {
                let pick = crate::selcolor::tris(st, m, v).map_err(|e| bad(e, s))?;
                and(&|t| pick[t]);
            }
            "not" => {
                let inner = eval(st, m, xf, v)?;
                and(&|t| !inner[t]);
            }
            "any" | "and" => {
                let l = v.as_array().filter(|l| !l.is_empty()).ok_or_else(|| bad(format!("{k} must be a non-empty array of selections."), s))?;
                let subs = l.iter().map(|x| eval(st, m, xf, x)).collect::<Result<Vec<_>, _>>()?;
                let any = k == "any";
                and(&|t| if any { subs.iter().any(|x| x[t]) } else { subs.iter().all(|x| x[t]) });
            }
            _ => return Err(bad(format!("Unknown selection key: {k}"), s).hint("Available keys: mat group tris all box sphere x y z facing part near inside color not any and grow shrink soft")),
        }
    }
    let rings = |key: &str| o.get(key).and_then(|x| x.as_u64()).unwrap_or(0).min(1000) as u32;
    select::grow(m, &mut out, rings("grow"));
    select::shrink(m, &mut out, rings("shrink"));
    Ok(out)
}
