use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, check, topo};
use engine_api::{ApiError, json};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Op {
    Union,
    Subtract,
    Intersect,
}

pub fn at(p: V3) -> String {
    format!("[{:.4}, {:.4}, {:.4}]", p[0], p[1], p[2])
}

pub fn torn(m: &Mesh) -> V3 {
    let w = topo::weld(&m.pos, crate::bool_solid::SAME);
    let mut e: Vec<(u32, u32)> = (0..m.nt()).flat_map(|t| { let c = m.tri(t).map(|v| w.class[v]); [0, 1, 2].map(|k| (c[k].min(c[(k + 1) % 3]), c[k].max(c[(k + 1) % 3]))) }).collect();
    e.sort_unstable();
    e.chunk_by(|a, b| a == b).find(|l| l.len() != 2).map_or(m.bounds().0, |l| mul(add(m.pos[w.rep[l[0].0 as usize] as usize], m.pos[w.rep[l[0].1 as usize] as usize]), 0.5))
}

pub fn broken(what: &str, m: &Mesh, hint: &str) -> ApiError {
    let p = torn(m);
    ApiError::new("boolean", format!("{what} does not give a closed result: broken near {}", at(p))).with("at", json!(p)).hint(hint)
}

pub fn boolean(what: &str, a: &Mesh, b: &Mesh, op: Op, crease: f32) -> Result<Mesh, ApiError> {
    let m = crate::bool_sure::sure(a, b, op, Some(crease), false).map_err(|(_, p)| ApiError::new("open", format!("{what} needs a closed solid: it has an open edge near {}", at(p))).with("at", json!(p)).hint("Give a thin sheet a thickness first, or close the opening"))?.mesh;
    if m.nt() == 0 || check::check(&m, 1e-5).closed() { Ok(m) } else { Err(broken(what, &m, "Try another seed, or move the cut a little")) }
}
