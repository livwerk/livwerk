use crate::mesh::{Mb, Mesh};
use crate::normals;
use crate::poly;
use crate::v::*;
use engine_core_base::fm;

fn sides(p: &[V2], closed: bool) -> (Vec<V2>, Vec<f32>) {
    let n = p.len();
    let seg = |a: V2, b: V2| -> V2 {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l = fm::sqrtf(dx * dx + dy * dy);
        if l > 1e-12 { [dy / l, -dx / l] } else { [0.0, 0.0] }
    };
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let prev = if i > 0 { Some(seg(p[i - 1], p[i])) } else if closed { Some(seg(p[n - 1], p[0])) } else { None };
        let next = if i + 1 < n { Some(seg(p[i], p[i + 1])) } else if closed { Some(seg(p[i], p[0])) } else { None };
        let (a, b) = (prev.unwrap_or([0.0; 2]), next.unwrap_or([0.0; 2]));
        let s = [a[0] + b[0], a[1] + b[1]];
        let l = fm::sqrtf(s[0] * s[0] + s[1] * s[1]);
        out.push(if l > 1e-12 { [s[0] / l, s[1] / l] } else if prev.is_some() { a } else { b });
    }
    let mut acc = vec![0f32; n];
    for i in 1..n {
        acc[i] = acc[i - 1] + fm::sqrtf((p[i][0] - p[i - 1][0]) * (p[i][0] - p[i - 1][0]) + (p[i][1] - p[i - 1][1]) * (p[i][1] - p[i - 1][1]));
    }
    (out, acc)
}

pub fn lathe(mat: &str, profile: &[V2], segs: u32, caps: bool, crease_deg: f32) -> Mesh {
    let mut m = Mesh::new();
    if profile.len() < 2 {
        return m;
    }
    let mut mb = Mb::new(&mut m, mat);
    let segs = segs.max(3);
    let (side, acc) = sides(profile, false);
    let total = acc[profile.len() - 1];
    let rmax = profile.iter().fold(0f32, |a, p| fm::maxf(a, fm::absf(p[0])));
    let table: Vec<(f32, f32)> = (0..=segs).map(|i| {
        let a = 2.0 * fm::PIF * (i % segs) as f32 / segs as f32;
        (fm::cosf(a), fm::sinf(a))
    }).collect();
    for (j, p) in profile.iter().enumerate() {
        for (i, &(c, s)) in table.iter().enumerate() {
            let n = norm_or([side[j][0] * c, side[j][1], side[j][0] * s], Y);
            mb.v([p[0] * c, p[1], p[0] * s], n, [2.0 * fm::PIF * rmax * i as f32 / segs as f32, total - acc[j]]);
        }
    }
    mb.grid(0, segs + 1, profile.len() as u32, false);
    if caps {
        let last = profile.len() - 1;
        for (end, other, sign) in [(0, 1, -1.0f32), (last, last - 1, 1.0)] {
            let (r, y) = (profile[end][0], profile[end][1]);
            if fm::absf(r) < 1e-9 {
                continue;
            }
            let up = if sign < 0.0 { y > profile[other][1] } else { y >= profile[other][1] };
            let n = if up { Y } else { [0.0, -1.0, 0.0] };
            let c = mb.v([0.0, y, 0.0], n, [r, r]);
            let base = mb.m.nv() as u32;
            for &(cs, sn) in &table {
                mb.v([r * cs, y, r * sn], n, [r + r * cs, r - r * sn]);
            }
            for i in 0..segs {
                mb.tri_o(c, base + i, base + i + 1, n);
            }
        }
    }
    normals::auto(&mut m, crease_deg);
    m
}

#[derive(Clone, Debug)]
pub struct Sweep<'a> {
    pub scales: &'a [f32],
    pub twist_deg: f32,
    pub closed: bool,
    pub looped: bool,
    pub caps: bool,
    pub up: V3,
    pub crease_deg: f32,
    pub miter: bool,
}

impl Default for Sweep<'_> {
    fn default() -> Self {
        Sweep { scales: &[], twist_deg: 0.0, closed: true, looped: false, caps: true, up: Y, crease_deg: 40.0, miter: false }
    }
}

pub fn sweep(mat: &str, path: &[V3], section: &[V2], o: &Sweep) -> Mesh {
    let mut m = Mesh::new();
    let (np, ns) = (path.len(), section.len());
    if np < 2 || ns < 2 {
        return m;
    }
    let mut sec: Vec<V2> = section.to_vec();
    if o.closed && poly::area2(&sec) < 0.0 {
        sec.reverse();
    }
    let (side, acc) = sides(&sec, o.closed);
    let around = acc[ns - 1] + if o.closed { fm::sqrtf((sec[0][0] - sec[ns - 1][0]) * (sec[0][0] - sec[ns - 1][0]) + (sec[0][1] - sec[ns - 1][1]) * (sec[0][1] - sec[ns - 1][1])) } else { 0.0 };
    let tangent = |i: usize| -> V3 {
        let (a, b) = if o.looped { (path[(i + np - 1) % np], path[(i + 1) % np]) } else { (path[i.saturating_sub(1)], path[(i + 1).min(np - 1)]) };
        norm_or(sub(b, a), Z)
    };
    let bend = |i: usize| -> Option<(V3, V3, f32)> {
        let (a, b) = if o.looped { ((i + np - 1) % np, (i + 1) % np) } else if i == 0 || i + 1 == np { return None } else { (i - 1, i + 1) };
        let (d, e) = (norm(sub(path[i], path[a])), norm(sub(path[b], path[i])));
        let (t, n) = (add(d, e), sub(d, e));
        (len(n) > 1e-4 && len(t) > 0.2).then(|| { let t = norm(t); (t, norm(n), 1.0 / dot(t, d)) })
    };
    let mut frames: Vec<(V3, V3, V3)> = Vec::with_capacity(np + 1);
    let mut up = o.up;
    let rows = if o.looped { np + 1 } else { np };
    for r in 0..rows {
        if r == np {
            frames.push(frames[0]);
            continue;
        }
        let t = if o.miter { bend(r).map_or_else(|| tangent(r), |b| b.0) } else { tangent(r) };
        up = madd(up, t, -dot(up, t));
        up = if len(up) < 1e-6 { perp(t) } else { norm(up) };
        frames.push((cross(up, t), up, t));
    }
    let mut mb = Mb::new(&mut m, mat);
    let cols = if o.closed { ns + 1 } else { ns };
    let mut along = 0f32;
    for r in 0..rows {
        let i = r % np;
        if r > 0 {
            along += dist(path[i], path[(r - 1) % np]);
        }
        let (right, upv, t) = frames[r];
        let k = if o.scales.is_empty() { 1.0 } else if o.scales.len() == 1 { o.scales[0] } else { o.scales[i.min(o.scales.len() - 1)] };
        let twist = if rows > 1 { o.twist_deg * r as f32 / (rows - 1) as f32 } else { 0.0 };
        for c in 0..cols {
            let s = c % ns;
            let u = if c == ns { around } else { acc[s] };
            let (rt, ut) = (rotate(right, t, twist), rotate(upv, t, twist));
            let mut off = add(mul(rt, sec[s][0] * k), mul(ut, sec[s][1] * k));
            if let Some((_, n, w)) = if o.miter { bend(i) } else { None } {
                off = madd(off, n, dot(off, n) * (w - 1.0));
            }
            let p = add(path[i], off);
            let n = norm_or(add(mul(rt, side[s][0]), mul(ut, side[s][1])), ut);
            mb.v(p, n, [u, along]);
        }
    }
    mb.grid(0, cols as u32, rows as u32, false);
    if o.caps && o.closed && !o.looped {
        let (pts, tris) = poly::triangulate(&sec, &[]);
        for (r, flip) in [(0usize, true), (rows - 1, false)] {
            let (right, upv, t) = frames[r];
            let i = r % np;
            let k = if o.scales.is_empty() { 1.0 } else if o.scales.len() == 1 { o.scales[0] } else { o.scales[i.min(o.scales.len() - 1)] };
            let twist = if r == 0 { 0.0 } else { o.twist_deg };
            let (rt, ut) = (rotate(right, t, twist), rotate(upv, t, twist));
            let n = if flip { mul(t, -1.0) } else { t };
            let base = mb.m.nv() as u32;
            for q in &pts {
                mb.v(add(path[i], add(mul(rt, q[0] * k), mul(ut, q[1] * k))), n, *q);
            }
            for tri in &tris {
                mb.tri_o(base + tri[0], base + tri[1], base + tri[2], n);
            }
        }
    }
    normals::auto(&mut m, o.crease_deg);
    m
}

pub fn extrude(mat: &str, outline: &[V2], holes: &[Vec<V2>], depth: f32, crease_deg: f32) -> Mesh {
    let mut m = Mesh::new();
    if outline.len() < 3 {
        return m;
    }
    let mut mb = Mb::new(&mut m, mat);
    let (pts, tris) = poly::triangulate(outline, holes);
    let lo = pts.iter().fold([f32::INFINITY; 2], |a, p| [fm::minf(a[0], p[0]), fm::minf(a[1], p[1])]);
    let hi = pts.iter().fold([f32::NEG_INFINITY; 2], |a, p| [fm::maxf(a[0], p[0]), fm::maxf(a[1], p[1])]);
    for (y, n) in [(depth, Y), (0.0, [0.0, -1.0, 0.0])] {
        let base = mb.m.nv() as u32;
        for q in &pts {
            mb.v([q[0], y, q[1]], n, [q[0] - lo[0], hi[1] - q[1]]);
        }
        for t in &tris {
            mb.tri_o(base + t[0], base + t[1], base + t[2], n);
        }
    }
    let mut rings: Vec<(&[V2], bool)> = vec![(outline, false)];
    rings.extend(holes.iter().filter(|h| h.len() >= 3).map(|h| (h.as_slice(), true)));
    for (ring, hole) in rings {
        let n = ring.len();
        let ccw = poly::area2(ring) > 0.0;
        let mut u = 0f32;
        for i in 0..n {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
            let l = fm::sqrtf(dx * dx + dz * dz);
            if l < 1e-12 {
                continue;
            }
            let k = if ccw != hole { 1.0 } else { -1.0 };
            let nrm = [dz / l * k, 0.0, -dx / l * k];
            mb.face4([[a[0], depth, a[1]], [b[0], depth, b[1]], [b[0], 0.0, b[1]], [a[0], 0.0, a[1]]], [[u, 0.0], [u + l, 0.0], [u + l, depth], [u, depth]], nrm);
            u += l;
        }
    }
    normals::auto(&mut m, crease_deg);
    m
}
