use crate::args;
use crate::stage::Stage;
use crate::stock_wood::ACROSS;
use engine_api::{ApiError, Value, json};
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use std::collections::HashMap;

struct Leaf {
    to: f32,
    at: V3,
    u: V3,
    v: V3,
    n: V3,
    row: f32,
}

struct Edge {
    at: V3,
    row: f32,
}

#[derive(Clone, Copy)]
pub struct Dot3 {
    pub p: V3,
    pub q: V3,
    pub n: V3,
    pub c: [u8; 4],
}

fn between(a: &Dot3, b: &Dot3, s: impl Fn(V3) -> f32, at: f32) -> Dot3 {
    let (a, b) = if a.p.partial_cmp(&b.p).is_some_and(|o| o.is_gt()) { (b, a) } else { (a, b) };
    let (x, y) = (s(a.q), s(b.q));
    let k = ((at - x) / (y - x)).clamp(0.0, 1.0);
    Dot3 { p: lerp(a.p, b.p, k), q: lerp(a.q, b.q, k), n: norm_or(lerp(a.n, b.n, k), a.n), c: a.c }
}

pub fn below(poly: &[Dot3], s: &impl Fn(V3) -> f32, at: f32, keep_low: bool) -> Vec<Dot3> {
    let side = |d: &Dot3| if keep_low { at - s(d.q) } else { s(d.q) - at };
    let mut out = Vec::with_capacity(poly.len() + 1);
    for i in 0..poly.len() {
        let (a, b) = (&poly[i], &poly[(i + 1) % poly.len()]);
        let (x, y) = (side(a), side(b));
        if x >= 0.0 {
            out.push(*a);
        }
        if (x > 0.0 && y < 0.0) || (x < 0.0 && y > 0.0) {
            out.push(between(a, b, s, at));
        }
    }
    out
}

fn leaves(v: &Value) -> Result<Vec<Leaf>, ApiError> {
    let l = v.as_array().filter(|l| !l.is_empty()).ok_or_else(|| args::bad("leaves", "needs at least one sheet", v))?;
    l.iter().map(|x| Ok(Leaf { to: args::f(x, "to", f32::MAX), at: args::v3(x, "at", [0.0; 3])?, u: args::v3(x, "u", X)?, v: args::v3(x, "v", Z)?, n: args::v3(x, "n", Y)?, row: args::f(x, "row", 0.5) })).collect()
}

pub fn cut(st: &mut Stage, a: &Value) -> Result<Value, ApiError> {
    let (id, mat) = (args::s(a, "id", ""), args::s(a, "mat", ""));
    let face = &a["face"];
    let (from, u, v) = (args::v3(face, "from", [0.0; 3])?, args::v3(face, "u", X)?, args::v3(face, "v", Y)?);
    let n = cross(u, v);
    let leaves = leaves(&a["leaves"])?;
    let edge = if a["edge"].is_object() { Some(Edge { at: args::v3(&a["edge"], "at", [0.0; 3])?, row: args::f(&a["edge"], "row", 0.5) }) } else { None };
    let only = args::strs(a, "only");
    let ob = st.obj_mut(id)?;
    let (m, xf) = (&ob.mesh, ob.xf);
    let mut out = Mesh::new();
    let mut seen: HashMap<[u32; 10], u32> = HashMap::new();
    let wrap = args::b(a, "wrap", false);
    let (turn, low) = (args::b(a, "turn", false), m.uv.iter().fold([f32::MAX; 2], |l, q| [l[0].min(q[0]), l[1].min(q[1])]));
    let spot = |i: u32, p: V3| if wrap { let [x, y] = [m.uv[i as usize][0] - low[0], m.uv[i as usize][1] - low[1]]; if turn { [y, x, 0.0] } else { [x, y, 0.0] } } else { let r = sub(p, from); [dot(r, u), dot(r, v), dot(r, n)] };
    let along = |q: V3| q[0];
    let (mut reach, mut deep) = ([f32::MAX, f32::MIN], [f32::MAX, f32::MIN]);
    for t in 0..m.nt() {
        let name = m.mats.get(m.tri_mat[t] as usize).cloned().unwrap_or_default();
        let mine = only.is_empty() || only.contains(&name);
        let tri = m.tri(t).map(|i| { let p = xf.point(m.pos[i]); Dot3 { p, q: spot(i as u32, p), n: xf.normal(m.nrm[i]), c: m.col[i] } });
        let flat = cross(sub(tri[1].p, tri[0].p), sub(tri[2].p, tri[0].p));
        let fl = norm_or(flat, n);
        let front = wrap || edge.is_none() || dot(fl, n).abs() > 0.5;
        let slot = out.mat(if mine { mat } else { &name });
        let mut rest = tri.to_vec();
        for l in &leaves {
            let poly = below(&rest, &along, l.to, true);
            rest = below(&rest, &along, l.to, false);
            if poly.len() < 3 {
                continue;
            }
            let ids: Vec<u32> = poly.iter().map(|d| {
                let [x, y, z] = d.q;
                let (q, row) = match &edge {
                    Some(e) if !front => {
                        let long = if dot(fl, u).abs() > dot(fl, v).abs() { y } else { x };
                        (add(e.at, [z, 0.0, long]), e.row)
                    }
                    _ => (madd(madd(madd(l.at, l.u, x), l.v, y), l.n, z), l.row),
                };
                if mine && front {
                    (reach, deep) = ([reach[0].min(q[0]), reach[1].max(q[0])], [deep[0].min(q[1]), deep[1].max(q[1])]);
                }
                let (uv, uv2) = ([q[0] / ACROSS, row + q[2] * 0.0005], [q[2], q[1]]);
                let key = [d.p[0], d.p[1], d.p[2], d.n[0], d.n[1], d.n[2], uv[0], uv[1], uv2[0], uv2[1]].map(|x| (x + 0.0).to_bits());
                *seen.entry(key).or_insert_with(|| {
                    let i = out.push(d.p, d.n, uv, d.c);
                    out.uv2.resize(out.pos.len(), [0.0; 2]);
                    out.uv2[i as usize] = uv2;
                    i
                })
            }).collect();
            for k in 1..ids.len() - 1 {
                let [p, q, r] = [ids[0], ids[k], ids[k + 1]].map(|i| out.pos[i as usize]);
                if p != q && q != r && r != p {
                    out.push_tri(ids[0], ids[k], ids[k + 1], slot);
                }
            }
        }
    }
    let tris = out.nt();
    ob.mesh = out;
    ob.xf = engine_core_mesh::Xf::ID;
    Ok(json!({"id": id, "tris": tris, "across": reach, "deep": deep}))
}
