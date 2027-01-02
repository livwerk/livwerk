use crate::bool_class::{Frag, select};
pub use crate::bool_class::Op;
use crate::bool_isect::{P3, Points, Soup, cuts, dot, sub};
use crate::bool_split::{edge_points, split};
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, check, normals, topo};
use engine_api::{ApiError, json};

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
    let m = crate::bool_sure::sure(a, b, op, Some(crease), false).map_err(|(_, p)| ApiError::new("open", format!("{what} needs a closed solid: open edges near {}", at(p))).with("at", json!(p)).hint("Close the openings first, or thicken sheets with mesh.solidify"))?.mesh;
    if m.nt() == 0 || check::check(&m, 1e-5).closed() { Ok(m) } else { Err(broken(what, &m, "Try another seed, or move the cut a little")) }
}

fn bary(a: P3, b: P3, c: P3, q: P3) -> [f64; 3] {
    let (v0, v1, v2) = (sub(b, a), sub(c, a), sub(q, a));
    let (d00, d01, d11, d20, d21) = (dot(v0, v0), dot(v0, v1), dot(v1, v1), dot(v2, v0), dot(v2, v1));
    let den = d00 * d11 - d01 * d01;
    if den == 0.0 {
        return [1.0, 0.0, 0.0];
    }
    let v = (d11 * d20 - d01 * d21) / den;
    let w = (d00 * d21 - d01 * d20) / den;
    [1.0 - v - w, v, w]
}

pub fn sheets(a: &Mesh, b: &Mesh, op: Op, crease_deg: f32) -> Mesh {
    let (lo, hi) = {
        let (a0, a1) = a.bounds();
        let (b0, b1) = b.bounds();
        (vmin(a0, b0), vmax(a1, b1))
    };
    let eps = (dist(lo, hi) as f64 * 1e-7).max(1e-12);
    let mut pts = Points::new(eps);
    let sa = Soup::new(&mut pts, &a.pos, (0..a.nt()).map(|t| a.tri(t)));
    let sb = Soup::new(&mut pts, &b.pos, (0..b.nt()).map(|t| b.tri(t)));
    let c = cuts(&mut pts, &sa, &sb);
    let all: Vec<[u32; 3]> = sa.tri.iter().chain(sb.tri.iter()).copied().collect();
    let normals_all: Vec<P3> = sa.n.iter().chain(sb.n.iter()).copied().collect();
    let on_edges = edge_points(&pts, &all, &c.segs);
    let (mut frags, mut cut_edges) = (Vec::new(), Vec::new());
    for (t, tri) in all.iter().enumerate() {
        let piece = split(&mut pts, *tri, normals_all[t], &c.segs[t], &on_edges);
        cut_edges.extend(piece.cuts.iter().map(|e| (e[0], e[1])));
        frags.extend(piece.tris.into_iter().map(|v| Frag { tri: t as u32, v }));
    }
    let keep = select(&pts, &sa, &sb, &c, &frags, &cut_edges, op);
    let mut out = Mesh::new();
    out.mats = a.mats.clone();
    if out.mats.is_empty() {
        out.mats.push(String::new());
    }
    let map_b: Vec<u16> = (0..b.mats.len().max(1)).map(|i| out.mat(b.mats.get(i).map_or("", |s| s.as_str()))).collect();
    let na = sa.tri.len() as u32;
    let mut used: Vec<u32> = keep.iter().flat_map(|(i, _)| frags[*i].v).collect();
    used.sort_unstable();
    used.dedup();
    let fpos: Vec<V3> = used.iter().map(|k| pts.p[*k as usize].map(|x| x as f32)).collect();
    let tol = (dist(lo, hi) * 2e-6).min(1e-5);
    let w = engine_core_mesh::topo::weld(&fpos, tol);
    let class = |k: u32| w.class[used.binary_search(&k).unwrap_or(0)];
    for (i, flip) in keep {
        let f = &frags[i];
        let cls = f.v.map(class);
        if cls[0] == cls[1] || cls[1] == cls[2] || cls[0] == cls[2] {
            continue;
        }
        let (m, s, t, mat) = if f.tri < na {
            let src = sa.src[f.tri as usize] as usize;
            (a, &sa, src, a.tri_mat[src])
        } else {
            let src = sb.src[(f.tri - na) as usize] as usize;
            (b, &sb, src, map_b[b.tri_mat[src] as usize])
        };
        let _ = s;
        let oc = m.tri(t);
        let op3 = oc.map(|k| m.pos[k].map(|x| x as f64));
        let p = f.v.map(|k| pts.p[k as usize]);
        let pf = cls.map(|c| fpos[w.rep[c as usize] as usize]);
        let fn_ = crate::bool_isect::cross(sub(p[1], p[0]), sub(p[2], p[0]));
        if len(cross(sub3(pf[1], pf[0]), sub3(pf[2], pf[0]))) <= 0.0 {
            continue;
        }
        let nrm = normalize3(fn_.map(|x| x as f32));
        let ids = [0, 1, 2].map(|k| {
            let w = bary(op3[0], op3[1], op3[2], p[k]);
            let uv = [0, 1].map(|j| (w[0] * m.uv[oc[0]][j] as f64 + w[1] * m.uv[oc[1]][j] as f64 + w[2] * m.uv[oc[2]][j] as f64) as f32);
            let col = [0, 1, 2, 3].map(|j| (w[0] * m.col[oc[0]][j] as f64 + w[1] * m.col[oc[1]][j] as f64 + w[2] * m.col[oc[2]][j] as f64 + 0.5).clamp(0.0, 255.0) as u8);
            out.push(pf[k], if flip { nrm.map(|x| -x) } else { nrm }, uv, col)
        });
        if flip {
            out.push_tri(ids[0], ids[2], ids[1], mat);
        } else {
            out.push_tri(ids[0], ids[1], ids[2], mat);
        }
    }
    engine_core_mesh::tjunc::seal(&mut out, (eps * 10.0) as f32);
    normals::auto(&mut out, crease_deg);
    normals::merge_same(&mut out);
    out
}

fn sub3(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn normalize3(v: V3) -> V3 {
    let l = len(v);
    if l > 0.0 { [v[0] / l, v[1] / l, v[2] / l] } else { [0.0, 1.0, 0.0] }
}
