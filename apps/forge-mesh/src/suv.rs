use engine_core_mesh::collapse::{Quad, plane, qadd};

#[derive(Clone, Copy)]
pub struct WQ {
    pub q: Quad,
    pub g: [[f64; 3]; 2],
    pub d: [f64; 2],
    pub w: f64,
}

pub const WQ0: WQ = WQ { q: [0.0; 10], g: [[0.0; 3]; 2], d: [0.0; 2], w: 0.0 };

pub fn wadd(a: &WQ, b: &WQ) -> WQ {
    WQ { q: qadd(&a.q, &b.q), g: core::array::from_fn(|j| core::array::from_fn(|k| a.g[j][k] + b.g[j][k])), d: [a.d[0] + b.d[0], a.d[1] + b.d[1]], w: a.w + b.w }
}

fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub fn face(p: [[f64; 3]; 3], s: [[f64; 2]; 3]) -> Option<(WQ, f64)> {
    let e1 = [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]];
    let e2 = [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]];
    let nn = cross3(e1, e2);
    let l2 = dot3(nn, nn);
    if l2 <= 0.0 {
        return None;
    }
    let l = l2.sqrt();
    let (n, a) = ([nn[0] / l, nn[1] / l, nn[2] / l], l * 0.5);
    let mut out = WQ { q: plane(n, -dot3(n, p[0]), a), ..WQ0 };
    let (c1, c2) = (cross3(e2, nn), cross3(e1, nn));
    for j in 0..2 {
        let (d1, d2) = (s[1][j] - s[0][j], s[2][j] - s[0][j]);
        let g: [f64; 3] = core::array::from_fn(|k| (d1 * c1[k] - d2 * c2[k]) / l2);
        let d = s[0][j] - dot3(g, p[0]);
        let q = &mut out.q;
        q[0] += a * g[0] * g[0];
        q[1] += a * g[0] * g[1];
        q[2] += a * g[0] * g[2];
        q[3] += a * d * g[0];
        q[4] += a * g[1] * g[1];
        q[5] += a * g[1] * g[2];
        q[6] += a * d * g[1];
        q[7] += a * g[2] * g[2];
        q[8] += a * d * g[2];
        q[9] += a * d * d;
        out.g[j] = [a * g[0], a * g[1], a * g[2]];
        out.d[j] = a * d;
    }
    out.w = a;
    Some((out, a))
}

pub fn best_uv(x: &WQ, p: [f64; 3]) -> Option<[f64; 2]> {
    (x.w > 1e-30).then(|| [(dot3(x.g[0], p) + x.d[0]) / x.w, (dot3(x.g[1], p) + x.d[1]) / x.w])
}

pub fn reduced(x: &WQ) -> Quad {
    let mut q = x.q;
    if x.w > 1e-30 {
        for j in 0..2 {
            let (g, d) = (x.g[j], x.d[j]);
            q[0] -= g[0] * g[0] / x.w;
            q[1] -= g[0] * g[1] / x.w;
            q[2] -= g[0] * g[2] / x.w;
            q[3] -= d * g[0] / x.w;
            q[4] -= g[1] * g[1] / x.w;
            q[5] -= g[1] * g[2] / x.w;
            q[6] -= d * g[1] / x.w;
            q[7] -= g[2] * g[2] / x.w;
            q[8] -= d * g[2] / x.w;
            q[9] -= d * d / x.w;
        }
    }
    q
}
