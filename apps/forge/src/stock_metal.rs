use crate::args;
use crate::stage::Stage;
use engine_api::{ApiError, Value, json};
use engine_core_base::fm;
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use std::collections::HashMap;

enum Way {
    Around { at: V3, axis: V3, x: V3, y: V3 },
    Run { at: V3, go: V3, sides: [V3; 2] },
    Path { knots: Vec<Knot>, closed: bool },
}

struct Knot {
    p: V3,
    far: f32,
    side: V3,
    up: V3,
}

fn square(n: V3) -> [V3; 2] {
    let seed = if n[1].abs() < 0.8 { Y } else { X };
    let x = norm(cross(seed, n));
    [x, cross(n, x)]
}

fn knots(l: &[V3], closed: bool) -> Vec<Knot> {
    let n = l.len();
    let go = |i: usize| {
        let (a, b) = if closed { ((i + n - 1) % n, (i + 1) % n) } else { (i.saturating_sub(1), (i + 1).min(n - 1)) };
        norm_or(sub(l[b], l[a]), Z)
    };
    let mut side = square(go(0))[0];
    let mut far = 0.0;
    (0..n).map(|i| {
        let g = go(i);
        side = norm_or(madd(side, g, -dot(side, g)), square(g)[0]);
        if i > 0 {
            far += len(sub(l[i], l[i - 1]));
        }
        Knot { p: l[i], far, side, up: cross(g, side) }
    }).collect()
}

impl Way {
    fn read(a: &Value) -> Result<Way, ApiError> {
        let at = args::v3(a, "at", [0.0; 3])?;
        match args::s(a, "way", "run") {
            "around" => {
                let axis = norm_or(args::v3(a, "axis", Y)?, Y);
                let [x, y] = square(axis);
                Ok(Way::Around { at, axis, x, y })
            }
            "path" => {
                let l: Vec<V3> = a["path"].as_array().into_iter().flatten().map(|p| args::v3(&json!({"p": p}), "p", [0.0; 3])).collect::<Result<_, _>>()?;
                if l.len() < 2 {
                    return Err(args::bad("path", "needs at least two points", &a["path"]));
                }
                let closed = args::b(a, "loop", false);
                Ok(Way::Path { knots: knots(&l, closed), closed })
            }
            _ => {
                let go = norm_or(args::v3(a, "axis", Z)?, Z);
                Ok(Way::Run { at, go, sides: square(go) })
            }
        }
    }

    fn lay(&self, p: [V3; 3], n: V3) -> [V2; 3] {
        match self {
            Way::Around { at, axis, x, y } => {
                let flat = dot(n, *axis).abs() > 0.72;
                let q = p.map(|p| {
                    let d = sub(p, *at);
                    let (u, v, h) = (dot(d, *x), dot(d, *y), dot(d, *axis));
                    (fm::sqrtf(u * u + v * v), fm::atan2f(v, u), h)
                });
                let turn = |i: usize| {
                    let base = if q[0].0 > 1e-6 { q[0].1 } else if q[1].0 > 1e-6 { q[1].1 } else { q[2].1 };
                    if q[i].0 < 1e-6 { return base; }
                    let d = q[i].1 - base;
                    base + d - if d > core::f32::consts::PI { core::f32::consts::TAU } else if d < -core::f32::consts::PI { -core::f32::consts::TAU } else { 0.0 }
                };
                [0, 1, 2].map(|i| [if flat { q[i].0 + 0.31 } else { q[i].2 }, turn(i) * q[i].0])
            }
            Way::Run { at, go, sides } => {
                let k = if dot(n, sides[1]).abs() >= dot(n, sides[0]).abs() { 0 } else { 1 };
                p.map(|p| { let d = sub(p, *at); [dot(d, sides[k]) + 0.17 * k as f32, dot(d, *go)] })
            }
            Way::Path { knots, closed } => {
                let m = knots.len();
                let near = |p: V3| {
                    let mut best = (f32::MAX, 0usize, 0f32);
                    for i in 0..if *closed { m } else { m - 1 } {
                        let (a, b) = (knots[i].p, knots[(i + 1) % m].p);
                        let d = sub(b, a);
                        let t = (dot(sub(p, a), d) / dot(d, d).max(1e-12)).clamp(0.0, 1.0);
                        let l = len(sub(p, madd(a, d, t)));
                        if l < best.0 {
                            best = (l, i, t);
                        }
                    }
                    let (r, i, t) = best;
                    let (a, b) = (&knots[i], &knots[(i + 1) % m]);
                    let (c, s, u) = (lerp(a.p, b.p, t), lerp(a.side, b.side, t), lerp(a.up, b.up, t));
                    let d = sub(p, c);
                    (r, fm::atan2f(dot(d, u), dot(d, s)), a.far + t * len(sub(b.p, a.p)))
                };
                let q = p.map(near);
                let mean = (q[0].0 + q[1].0 + q[2].0) / 3.0;
                [0, 1, 2].map(|i| {
                    let d = q[i].1 - q[0].1;
                    let w = d - if d > core::f32::consts::PI { core::f32::consts::TAU } else if d < -core::f32::consts::PI { -core::f32::consts::TAU } else { 0.0 };
                    [(q[0].1 + w) * mean, q[i].2]
                })
            }
        }
    }
}

pub fn grain(st: &mut Stage, a: &Value) -> Result<Value, ApiError> {
    let id = args::s(a, "id", "");
    let (way, only) = (Way::read(a)?, args::strs(a, "only"));
    let ob = st.obj_mut(id)?;
    let (m, xf) = (&ob.mesh, ob.xf);
    let mut out = Mesh::new();
    let mut seen: HashMap<[u32; 9], u32> = HashMap::new();
    for t in 0..m.nt() {
        let name = m.mats.get(m.tri_mat[t] as usize).cloned().unwrap_or_default();
        let slot = out.mat(&name);
        let tri = m.tri(t);
        let p = tri.map(|i| xf.point(m.pos[i]));
        let uv = if only.is_empty() || only.contains(&name) { way.lay(p, norm_or(cross(sub(p[1], p[0]), sub(p[2], p[0])), Y)) } else { tri.map(|i| m.uv[i]) };
        let ids = [0, 1, 2].map(|k| {
            let (i, q) = (tri[k], uv[k]);
            let col = u32::from_le_bytes(m.col[i]);
            let key = [m.pos[i][0], m.pos[i][1], m.pos[i][2], m.nrm[i][0], m.nrm[i][1], m.nrm[i][2], q[0], q[1], f32::from_bits(col)].map(|x| x.to_bits());
            *seen.entry(key).or_insert_with(|| out.push(m.pos[i], m.nrm[i], q, m.col[i]))
        });
        if ids[0] != ids[1] && ids[1] != ids[2] && ids[2] != ids[0] {
            out.push_tri(ids[0], ids[1], ids[2], slot);
        }
    }
    let tris = out.nt();
    ob.mesh = out;
    Ok(json!({"id": id, "tris": tris}))
}
