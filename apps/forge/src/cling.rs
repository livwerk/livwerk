use crate::mass::Body;
use crate::solid::Solid;
use crate::warp::{slice, turned};
use engine_core_base::fm;
use engine_core_mesh::Mesh;
use engine_core_mesh::normals::corner_angles;
use engine_core_mesh::v::*;
use std::collections::HashMap;
use std::sync::Arc;

struct Coat<'a> {
    body: &'a Body,
    soft: Vec<Arc<Soft>>,
}

struct Near {
    at: V3,
    face: V3,
    soft: Option<(V3, f32)>,
}

struct Foot {
    at: V3,
    n: V3,
    t: V3,
    soft: V3,
}

type Soft = Vec<Option<[(V3, f32); 3]>>;

fn softened(s: &Solid) -> Soft {
    let key = |p: V3| p.map(|x| (x + 0.0).to_bits());
    let face: Vec<Option<V3>> = s.tris.iter().map(|[a, b, c]| {
        let (n, long) = (cross(sub(*b, *a), sub(*c, *a)), dist(*a, *b).max(dist(*b, *c)).max(dist(*c, *a)));
        (len(n) > long * 3e-6_f32.max(long * 1e-3)).then(|| norm(n))
    }).collect();
    let mut at: HashMap<[u32; 3], Vec<V3>> = HashMap::new();
    for (t, n) in s.tris.iter().zip(&face) {
        if let Some(n) = n {
            let (a, big) = (corner_angles(*t), len(cross(sub(t[1], t[0]), sub(t[2], t[0]))));
            (0..3).for_each(|k| at.entry(key(t[k])).or_default().push(mul(*n, a[k] * big)));
        }
    }
    s.tris.iter().zip(&face).map(|(t, n)| n.map(|n| t.map(|p| {
        let all = &at[&key(p)];
        let near = |q: &&V3| dot(**q, n) > 0.8 * len(**q);
        (norm_or(all.iter().filter(near).fold([0.0; 3], |s, q| add(s, *q)), n), if all.iter().all(|q| near(&q)) { 0.0 } else { 1.0 })
    }))).collect()
}

fn closest(p: V3, t: [V3; 3]) -> V3 {
    let w = |p: V3| p.map(|x| x as f64);
    let [p, a, b, c] = [w(p), w(t[0]), w(t[1]), w(t[2])];
    let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let (u, v, q) = (sub(b, a), sub(c, a), sub(p, a));
    let (uu, uv, vv, qu, qv) = (dot(u, u), dot(u, v), dot(v, v), dot(q, u), dot(q, v));
    let k = uu * vv - uv * uv;
    let (y, z) = ((vv * qu - uv * qv) / k, (uu * qv - uv * qu) / k);
    let at = |y: f64, z: f64| [0, 1, 2].map(|i| a[i] + u[i] * y + v[i] * z);
    let r = if k > 0.0 && y >= 0.0 && z >= 0.0 && y + z <= 1.0 {
        at(y, z)
    } else {
        let side = |s: [f64; 3], e: [f64; 3]| { let d = sub(e, s); let t = (dot(sub(p, s), d) / dot(d, d).max(1e-300)).clamp(0.0, 1.0); let r = [0, 1, 2].map(|i| s[i] + d[i] * t); let g = sub(p, r); (dot(g, g), r) };
        [side(a, b), side(b, c), side(c, a)].into_iter().min_by(|x, y| x.0.total_cmp(&y.0)).map_or(a, |x| x.1)
    };
    r.map(|x| x as f32)
}

impl Coat<'_> {
    fn new(body: &Body) -> Coat<'_> {
        let mut had: HashMap<*const Solid, Arc<Soft>> = HashMap::new();
        let soft = body.puts.iter().map(|p| had.entry(Arc::as_ptr(&p.s)).or_insert_with(|| Arc::new(softened(&p.s))).clone()).collect();
        Coat { body, soft }
    }

    fn near(&self, p: V3) -> Option<Near> {
        let (_, _, face, put, tri) = self.body.near(p, f32::MAX)?;
        let q = &self.body.puts[put as usize];
        let [a, b, c] = q.s.tris[tri as usize];
        let l = closest(q.inv.point(p), [a, b, c]);
        let at = q.x.point(l);
        let (u, v, w) = (sub(b, a), sub(c, a), sub(l, a));
        let (uu, uv, vv, wu, wv) = (dot(u, u), dot(u, v), dot(v, v), dot(w, u), dot(w, v));
        let k = (uu * vv - uv * uv).max(1e-30);
        let (y, z) = ((vv * wu - uv * wv) / k, (uu * wv - uv * wu) / k);
        let w = [1.0 - y - z, y, z];
        Some(Near { at, face, soft: self.soft[put as usize][tri as usize].map(|n| (norm_or(q.x.dir((0..3).fold([0.0; 3], |s, i| madd(s, n[i].0, w[i]))), face), (0..3).map(|i| n[i].1 * w[i]).sum())) })
    }

    fn away(q: V3, s: &Near, n: V3, h: f32) -> V3 {
        let d = sub(q, s.at);
        if len(d) < h * 0.05 {
            return n;
        }
        mul(norm(d), if dot(d, n) < 0.0 { -1.0 } else { 1.0 })
    }

    fn walk(&self, from: V3, up: V3, dir: V3, far: f32, h: f32) -> Foot {
        let level = |t: V3, n: V3| madd(t, n, -dot(t, n));
        let (mut n, mut t) = (up, norm_or(level(dir, up), dir));
        let mut p = madd(from, n, h);
        let mut last = self.near(p).unwrap_or(Near { at: from, face: up, soft: None });
        let (fine, wide) = (h * 0.05, (far / 24.0).max(h * 0.05));
        let (mut left, mut step) = (far, wide);
        for _ in 0..20_000 {
            if left <= far * 1e-5 {
                break;
            }
            let ds = step.min(left);
            let q = madd(p, t, ds);
            let Some(s) = self.near(q) else { break };
            let m = Coat::away(q, &s, n, h);
            if dot(m, n) < 0.9976 && ds > fine * 1.01 {
                step = (ds * 0.5).max(fine);
                continue;
            }
            let to = madd(s.at, m, h);
            t = norm_or(level(madd(t, add(n, m), -dot(t, m) / (1.0 + dot(n, m)).max(0.01)), m), t);
            left -= dist(to, p).max(ds * 0.05);
            (p, n, last) = (to, m, s);
            step = (step * 1.5).min(wide);
        }
        Foot { at: last.at, n, t, soft: last.soft.map_or(n, |(s, hard)| norm_or(madd(s, sub(n, last.face), hard), n)) }
    }
}

pub fn cling(m: &mut Mesh, body: &Body, x: &Xf, pivot: V3, gap: f32) {
    let k = len(x.x).max(1e-9);
    let (lo, hi) = m.bounds();
    let coat = Coat::new(body);
    let [ex, ey, ez] = [x.x, x.y, x.z].map(|a| mul(a, 1.0 / k));
    let hand = if dot(cross(ex, ey), ez) < 0.0 { -1.0 } else { 1.0 };
    let h = (gap + (hi[2] - lo[2]) * 0.5).max(dist(lo, hi) * 1e-4) * k;
    let from = x.point(pivot);
    let first = coat.near(madd(from, ez, h));
    let (from, up) = first.map_or((from, ez), |s| (s.at, Coat::away(madd(from, ez, h), &s, ez, h)));
    let step = |p: V3| -> (V3, [V3; 3]) {
        let (a, b) = (p[0] - pivot[0], p[1] - pivot[1]);
        let far = fm::sqrtf(a * a + b * b);
        let (c, s) = if far > 1e-9 { (a / far, b / far) } else { (1.0, 0.0) };
        let f = coat.walk(from, up, add(mul(ex, c), mul(ey, s)), far * k, h);
        let t = norm_or(madd(f.t, f.soft, -dot(f.t, f.soft)), f.t);
        let side = mul(cross(f.soft, t), hand);
        (madd(f.at, f.n, (p[2] - pivot[2] + gap) * k), [sub(mul(t, c), mul(side, s)), add(mul(t, s), mul(side, c)), f.soft])
    };
    let back = x.inverse().unwrap_or(Xf::ID);
    let place = |p: V3| back.point(step(p).0);
    let (slack, least) = ((gap * 0.35).max(dist(lo, hi) * 3e-4), gap.max(dist(lo, hi) * 1.5e-3));
    let planes = [(0, X), (1, Y)].map(|(k, axis)| {
        let line = |t: f32| (0..=16).map(|i| { let u = lerp(lo, hi, i as f32 / 16.0); place(if k == 0 { [t, u[1], hi[2]] } else { [u[0], t, hi[2]] }) }).collect::<Vec<_>>();
        let start: Vec<f32> = (0..=6).map(|i| lo[k] + (hi[k] - lo[k]) * i as f32 / 6.0).collect();
        let mut all: Vec<(f32, Vec<V3>, bool)> = start.iter().zip(crate::par::rows(7, &|i| line(start[i as usize]))).map(|(t, l)| (*t, l, false)).collect();
        loop {
            let todo: Vec<usize> = (1..all.len()).filter(|i| !all[*i].2 && all[*i].0 - all[i - 1].0 > least).collect();
            if todo.is_empty() || all.len() > 2000 {
                break;
            }
            let got = crate::par::rows(todo.len() as u32, &|j| line((all[todo[j as usize]].0 + all[todo[j as usize] - 1].0) * 0.5));
            for (i, l) in todo.into_iter().zip(got).rev() {
                let off = l.iter().zip(&all[i - 1].1).zip(&all[i].1).map(|((m, a), b)| dist(*m, mul(add(*a, *b), 0.5))).fold(0.0, f32::max);
                if off > slack { all.insert(i, ((all[i].0 + all[i - 1].0) * 0.5, l, false)) } else { all[i].2 = true }
            }
        }
        (axis, all[1..all.len() - 1].iter().map(|x| x.0).collect::<Vec<_>>(), least * 0.05)
    });
    slice(m, [0.0; 3], &planes);
    let got = crate::par::rows(m.nv().div_ceil(64) as u32, &|j| (j as usize * 64..(j as usize * 64 + 64).min(m.nv())).map(|i| { let (p, f) = step(m.pos[i]); (back.point(p), turned(f.map(|a| mul(back.dir(a), k)), m.nrm[i])) }).collect::<Vec<_>>());
    (m.pos, m.nrm) = got.into_iter().flatten().unzip();
}
