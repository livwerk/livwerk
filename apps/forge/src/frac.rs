use crate::boolean::{Op, boolean};
use engine_api::ApiError;
use engine_core_base::fm;
use engine_core_mesh::Mesh;
use engine_core_mesh::noise::Rng;
use engine_core_mesh::v::*;

type Face = Vec<V3>;

fn cross_at(a: V3, b: V3, p: V3, n: V3) -> V3 {
    let (a, b) = if a < b { (a, b) } else { (b, a) };
    let (da, db) = (dot(sub(a, p), n), dot(sub(b, p), n));
    lerp(a, b, da / (da - db))
}

fn clip(faces: Vec<Face>, p: V3, n: V3) -> Vec<Face> {
    let (mut out, mut rim): (Vec<Face>, Vec<V3>) = (Vec::new(), Vec::new());
    for f in faces {
        let d: Vec<f32> = f.iter().map(|q| dot(sub(*q, p), n)).collect();
        let mut g = Vec::new();
        for i in 0..f.len() {
            let j = (i + 1) % f.len();
            if d[i] <= 0.0 {
                g.push(f[i]);
            }
            if (d[i] <= 0.0) != (d[j] <= 0.0) {
                let x = cross_at(f[i], f[j], p, n);
                g.push(x);
                if !rim.contains(&x) {
                    rim.push(x);
                }
            }
        }
        if g.len() >= 3 {
            out.push(g);
        }
    }
    if rim.len() >= 3 {
        let c = mul(rim.iter().fold([0f32; 3], |s, q| add(s, *q)), 1.0 / rim.len() as f32);
        let u = norm(cross(if n[1].abs() < 0.9 { Y } else { X }, n));
        let w = cross(n, u);
        rim.sort_by(|a, b| {
            let k = |q: &V3| fm::atan2f(dot(sub(*q, c), w), dot(sub(*q, c), u));
            k(a).total_cmp(&k(b))
        });
        out.push(rim);
    }
    out
}

fn block(lo: V3, hi: V3) -> Vec<Face> {
    let q = |k: usize| [0, 1, 2].map(|a| if k >> a & 1 == 0 { lo[a] } else { hi[a] });
    [[0, 4, 6, 2], [1, 3, 7, 5], [0, 1, 5, 4], [2, 6, 7, 3], [0, 2, 3, 1], [4, 5, 7, 6]].iter().map(|f| f.iter().map(|k| q(*k)).collect()).collect()
}

fn solid(faces: &[Face], mat: &str, tile: f32) -> Mesh {
    let mut m = Mesh::new();
    let k = m.mat(mat);
    for f in faces {
        let n = norm_or(cross(sub(f[1], f[0]), sub(f[2], f[0])), Y);
        let u = norm(cross(if n[1].abs() < 0.9 { Y } else { X }, n));
        let w = cross(n, u);
        let ids: Vec<u32> = f.iter().map(|p| m.push(*p, n, [dot(*p, u) / tile, dot(*p, w) / tile], [255; 4])).collect();
        (1..ids.len() - 1).for_each(|i| m.push_tri(ids[0], ids[i], ids[i + 1], k));
    }
    if m.volume() < 0.0 {
        m.flip();
    }
    m
}

fn seeds(m: &Mesh, n: usize, focus: Option<V3>, seed: u32) -> Vec<V3> {
    let tris: Vec<[V3; 3]> = (0..m.nt()).map(|t| m.tri_pos(t)).collect();
    let mut acc = Vec::with_capacity(tris.len());
    let mut sum = 0f32;
    for t in &tris {
        sum += len(cross(sub(t[1], t[0]), sub(t[2], t[0])));
        acc.push(sum);
    }
    let mut r = Rng::new(seed as u64 * 7919 + 17);
    let (lo, hi) = m.bounds();
    let c = mul(add(lo, hi), 0.5);
    let gap = dist(lo, hi) * 0.55 / fm::sqrtf(n as f32);
    let mut out: Vec<V3> = Vec::new();
    for tries in 0..n * 60 {
        let t = tris[acc.partition_point(|a| *a < r.f32() * sum).min(tris.len() - 1)];
        let (mut u, mut v) = (r.f32(), r.f32());
        if u + v > 1.0 {
            (u, v) = (1.0 - u, 1.0 - v);
        }
        let mut p = add(t[0], add(mul(sub(t[1], t[0]), u), mul(sub(t[2], t[0]), v)));
        p = lerp(p, c, r.f32() * 0.35);
        let need = match focus {
            Some(f) => gap * (0.35 + 1.4 * (dist(p, f) / dist(lo, hi)).min(1.0)),
            None => gap * (0.45 + 0.9 * r.f32()),
        } * (1.0 - tries as f32 / (n * 60) as f32);
        if out.iter().all(|q| dist(*q, p) > need) {
            out.push(p);
            if out.len() >= n {
                break;
            }
        }
    }
    out
}

pub fn shatter(id: &str, m: &Mesh, n: usize, focus: Option<V3>, seed: u32, inner: &str, tile: f32) -> Result<Vec<Mesh>, ApiError> {
    let (lo, hi) = m.bounds();
    let pad = dist(lo, hi) * 0.05 + 1e-3;
    let (lo, hi) = (sub(lo, [pad; 3]), add(hi, [pad * 1.013; 3]));
    let pts = seeds(m, n.clamp(2, 400), focus, seed);
    let whole = m.volume().abs();
    let found = crate::par::rows(pts.len() as u32, &|i| {
        let p = pts[i as usize];
        let mut near: Vec<V3> = pts.iter().copied().filter(|q| *q != p).collect();
        near.sort_by(|a, b| dist(*a, p).total_cmp(&dist(*b, p)));
        let mut faces = block(lo, hi);
        for q in near {
            let far = faces.iter().flatten().map(|x| dist(*x, p)).fold(0f32, f32::max);
            if dist(q, p) > far * 2.0 {
                break;
            }
            faces = clip(faces, mul(add(p, q), 0.5), norm(sub(q, p)));
        }
        if faces.len() < 4 {
            return Ok(Vec::new());
        }
        let r = boolean(&format!("Breaking {id}"), m, &solid(&faces, inner, tile), Op::Intersect, 30.0)?;
        if r.nt() == 0 {
            return Ok(Vec::new());
        }
        let (part, k) = engine_core_mesh::select::parts(&r);
        Ok((0..k).map(|c| engine_core_mesh::select::take(&r, &part.iter().map(|x| *x as usize == c).collect::<Vec<bool>>())).filter(|s| s.volume().abs() > whole * 2e-5).collect::<Vec<Mesh>>())
    });
    Ok(found.into_iter().collect::<Result<Vec<_>, ApiError>>()?.concat())
}
