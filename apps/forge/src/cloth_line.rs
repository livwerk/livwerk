use crate::cloth_net::{Net, Sheet};
use engine_core_mesh::v::*;

const L: usize = 16;
const EPS: f32 = 1e-6;
type Lane = [f32; L];

fn take(l: &[f32], at: usize, n: usize) -> Lane {
    let mut out = [0f32; L];
    out[..n].copy_from_slice(&l[at..at + n]);
    out
}

struct Buf {
    c: Vec<Lane>,
    g: Vec<Lane>,
    d: [Vec<Lane>; 3],
}

pub fn columns(net: &mut Net, k: usize, dt: f32) {
    let s = &net.sheets[k];
    let soft = 1.0 / (s.pull[1] * s.du / s.dv * dt * dt);
    let mut b = Buf { c: vec![[0.0; L]; s.h], g: vec![[0.0; L]; s.h], d: [vec![[0.0; L]; s.h], vec![[0.0; L]; s.h], vec![[0.0; L]; s.h]] };
    for from in (0..s.w).step_by(L) {
        let n = L.min(s.w - from);
        down(net, s.at(0, from), n, s, soft, &mut b);
        for j in 0..s.h - 1 {
            let (a, z) = (s.at(j, from), s.at(j + 1, from));
            let g = &b.g[j];
            for e in 0..3 {
                let d = &b.d[e][j];
                let (up, low) = net.p[e].split_at_mut(z);
                let (up, low, wa, wz) = (&mut up[a..a + n], &mut low[..n], &net.w[a..a + n], &net.w[z..z + n]);
                for i in 0..n {
                    up[i] += wa[i] * g[i] * d[i];
                    low[i] -= wz[i] * g[i] * d[i];
                }
            }
        }
    }
}

fn down(net: &Net, from: usize, n: usize, s: &Sheet, soft: f32, b: &mut Buf) {
    let row = |j: usize| [0, 1, 2].map(|e| take(&net.p[e], from + j * s.w, n));
    let (mut pa, mut wa) = (row(0), take(&net.w, from, n));
    let (mut pc, mut pg, mut pd) = ([0f32; L], [0f32; L], [[0f32; L]; 3]);
    let mut heavy = Vec::with_capacity(s.h);
    heavy.push(wa);
    for j in 0..s.h - 1 {
        let (pb, wb, rest) = (row(j + 1), take(&net.w, from + (j + 1) * s.w, n), take(&net.slack[1], from + j * s.w, n));
        let (mut c, mut g, mut d) = ([0f32; L], [0f32; L], [[0f32; L]; 3]);
        for i in 0..L {
            let (x, y, z) = (pb[0][i] - pa[0][i], pb[1][i] - pa[1][i], pb[2][i] - pa[2][i]);
            let l = (x * x + y * y + z * z).sqrt() + 1e-9;
            let k = 1.0 / l;
            (d[0][i], d[1][i], d[2][i]) = (x * k, y * k, z * k);
            let up = -wa[i] * (d[0][i] * pd[0][i] + d[1][i] * pd[1][i] + d[2][i] * pd[2][i]);
            c[i] = 1.0 / (wa[i] + wb[i] + soft + EPS - up * up * pc[i]);
            g[i] = l - s.dv * rest[i] - up * pc[i] * pg[i];
        }
        (b.c[j], b.g[j]) = (c, g);
        (0..3).for_each(|e| b.d[e][j] = d[e]);
        (pc, pg, pd, pa, wa) = (c, g, d, pb, wb);
        heavy.push(wb);
    }
    let (mut next, mut nd) = ([0f32; L], [[0f32; L]; 3]);
    for j in (0..s.h - 1).rev() {
        let (d, wz) = ([b.d[0][j], b.d[1][j], b.d[2][j]], &heavy[j + 1]);
        let (g, c) = (&mut b.g[j], &b.c[j]);
        for i in 0..L {
            g[i] = (g[i] + wz[i] * (d[0][i] * nd[0][i] + d[1][i] * nd[1][i] + d[2][i] * nd[2][i]) * next[i]) * c[i];
        }
        (next, nd) = (*g, d);
    }
}

struct Row<'a> {
    p: [&'a mut [f32]; 3],
    w: &'a [f32],
    slack: &'a [f32],
    stiff: &'a [f32],
    curl: Option<(&'a [f32], [&'a [f32]; 3])>,
}

fn bend_row(r: &mut Row, du: f32, inv: f32) {
    let n = r.w.len();
    for c in 0..3 {
        for i in (1 + c..n.saturating_sub(1)).step_by(3) {
            let (wa, wb, wc) = (r.w[i - 1], r.w[i], r.w[i + 1]);
            let s = 1.0 / (wa + 4.0 * wb + wc + inv / r.stiff[i]);
            let most = r.curl.as_ref().map_or(0.0, |x| x.0[i] * du * du);
            for e in 0..3 {
                let aim = r.curl.as_ref().map_or(0.0, |x| x.1[e][i] * most);
                let p = &mut r.p[e];
                let d = (p[i - 1] - 2.0 * p[i] + p[i + 1] - aim) * s;
                p[i - 1] -= wa * d;
                p[i] += 2.0 * wb * d;
                p[i + 1] -= wc * d;
            }
        }
    }
}

fn pull_row(r: &mut Row, du: f32, soft: f32, c: &mut [f32], g: &mut [f32], d: &mut [V3]) {
    let n = r.w.len();
    for i in 0..n - 1 {
        let e = [0, 1, 2].map(|a| r.p[a][i + 1] - r.p[a][i]);
        let l = (e[0] * e[0] + e[1] * e[1] + e[2] * e[2]).sqrt() + 1e-9;
        d[i] = mul(e, 1.0 / l);
        let (mut dia, mut far) = (r.w[i] + r.w[i + 1] + soft + EPS, l - du * r.slack[i]);
        if i > 0 {
            let up = -r.w[i] * dot(d[i], d[i - 1]);
            dia -= up * up * c[i - 1];
            far -= up * c[i - 1] * g[i - 1];
        }
        (c[i], g[i]) = (1.0 / dia, far);
    }
    for i in (0..n - 1).rev() {
        let more = if i + 2 < n { r.w[i + 1] * dot(d[i], d[i + 1]) * g[i + 1] } else { 0.0 };
        g[i] = (g[i] + more) * c[i];
    }
    for i in 0..n - 1 {
        for e in 0..3 {
            r.p[e][i] += r.w[i] * g[i] * d[i][e];
            r.p[e][i + 1] -= r.w[i + 1] * g[i] * d[i][e];
        }
    }
}

pub fn rows(net: &mut Net, k: usize, dt: f32, face: &[Vec<f32>; 3], team: usize) {
    let s = &net.sheets[k];
    let (n, w, du, from) = (s.n(), s.w, s.du, s.from);
    let (soft, inv) = (1.0 / (s.pull[0] * s.dv / du * dt * dt), du * du * du / (s.bend[0] * s.dv * dt * dt));
    let part = s.h.div_ceil(team.max(1)) * w;
    let (heavy, slack, stiff, curl, curled) = (&net.w[from..from + n], &net.slack[0][from..from + n], &net.stiff[from..from + n], &net.curl[0][from..from + n], net.curled);
    let [x, y, z] = &mut net.p;
    let bands = x[from..from + n].chunks_mut(part).zip(y[from..from + n].chunks_mut(part)).zip(z[from..from + n].chunks_mut(part)).enumerate();
    crate::team::scope(|t| {
        for (b, ((x, y), z)) in bands {
            t.spawn(move || {
                let (mut c, mut g, mut d) = (vec![0f32; w], vec![0f32; w], vec![[0f32; 3]; w]);
                for (j, ((x, y), z)) in x.chunks_mut(w).zip(y.chunks_mut(w)).zip(z.chunks_mut(w)).enumerate() {
                    let o = b * part + j * w;
                    let see = o..o + w;
                    let mut r = Row { p: [x, y, z], w: &heavy[see.clone()], slack: &slack[see.clone()], stiff: &stiff[see.clone()], curl: curled.then(|| (&curl[see.clone()], [0, 1, 2].map(|e| &face[e][from + o..from + o + w]))) };
                    bend_row(&mut r, du, inv);
                    pull_row(&mut r, du, soft, &mut c, &mut g, &mut d);
                }
            });
        }
    });
}

pub fn bend_down(net: &mut Net, k: usize, dt: f32, face: &[Vec<f32>; 3]) {
    let s = &net.sheets[k];
    let (w, inv, hh) = (s.w, s.dv * s.dv * s.dv / (s.bend[1] * s.du * dt * dt), s.dv * s.dv);
    for c in 0..3 {
        for j in (1 + c..s.h.saturating_sub(1)).step_by(3) {
            let o = s.at(j - 1, 0);
            let (wa, wb, wc) = (&net.w[o..o + w], &net.w[o + w..o + 2 * w], &net.w[o + 2 * w..o + 3 * w]);
            let (stiff, curl) = (&net.stiff[o + w..o + 2 * w], &net.curl[1][o + w..o + 2 * w]);
            for e in 0..3 {
                let aim = &face[e][o + w..o + 2 * w];
                let (a, rest) = net.p[e][o..o + 3 * w].split_at_mut(w);
                let (b, z) = rest.split_at_mut(w);
                for i in 0..w {
                    let d = (a[i] - 2.0 * b[i] + z[i] - aim[i] * curl[i] * hh) / (wa[i] + 4.0 * wb[i] + wc[i] + inv / stiff[i]);
                    a[i] -= wa[i] * d;
                    b[i] += 2.0 * wb[i] * d;
                    z[i] -= wc[i] * d;
                }
            }
        }
    }
}

pub fn shear(net: &mut Net, k: usize, dt: f32) {
    let s = &net.sheets[k];
    let (w, soft, n) = (s.w, 1.0 / (s.shear * dt * dt), s.w - 1);
    for lean in 0..2 {
        for c in 0..2 {
            for j in (c..s.h - 1).step_by(2) {
                let o = s.at(j, 0);
                let (ia, ib) = (o + lean, o + w + 1 - lean);
                let (wa, wb, ru, rv) = (&net.w[ia..ia + n], &net.w[ib..ib + n], &net.slack[0][o..o + n], &net.slack[1][o..o + n]);
                let [x, y, z] = &mut net.p;
                let ((xa, xb), (ya, yb), (za, zb)) = (x.split_at_mut(o + w), y.split_at_mut(o + w), z.split_at_mut(o + w));
                let (xa, ya, za) = (&mut xa[ia..ia + n], &mut ya[ia..ia + n], &mut za[ia..ia + n]);
                let q = 1 - lean;
                let (xb, yb, zb) = (&mut xb[q..q + n], &mut yb[q..q + n], &mut zb[q..q + n]);
                for i in 0..n {
                    let (dx, dy, dz) = (xb[i] - xa[i], yb[i] - ya[i], zb[i] - za[i]);
                    let (u, v) = (s.du * ru[i], s.dv * rv[i]);
                    let l = (dx * dx + dy * dy + dz * dz).sqrt() + 1e-9;
                    let k = (l - (u * u + v * v).sqrt()) / l / (wa[i] + wb[i] + soft + EPS);
                    xa[i] += wa[i] * k * dx;
                    ya[i] += wa[i] * k * dy;
                    za[i] += wa[i] * k * dz;
                    xb[i] -= wb[i] * k * dx;
                    yb[i] -= wb[i] * k * dy;
                    zb[i] -= wb[i] * k * dz;
                }
            }
        }
    }
}

pub fn faces(net: &Net, out: &mut [Vec<f32>; 3]) {
    for s in &net.sheets {
        let Some(patch) = s.patch.and_then(|p| net.patches.get(p)) else { continue };
        let mut sum = vec![[0f32; 3]; s.n()];
        for t in &patch.tris {
            let p = t.map(|i| net.point(i as usize + s.from));
            let n = cross(sub(p[1], p[0]), sub(p[2], p[0]));
            t.iter().for_each(|i| sum[*i as usize] = add(sum[*i as usize], n));
        }
        for (i, n) in sum.iter().enumerate() {
            let n = norm_or(*n, Y);
            (0..3).for_each(|e| out[e][s.from + i] = n[e]);
        }
    }
    for s in net.sheets.iter().filter(|s| s.patch.is_none()) {
        for j in 0..s.h {
            for i in 0..s.w {
                let (a, b) = (net.point(s.at(j, i.saturating_sub(1))), net.point(s.at(j, (i + 1).min(s.w - 1))));
                let (c, d) = (net.point(s.at(j.saturating_sub(1), i)), net.point(s.at((j + 1).min(s.h - 1), i)));
                let n = norm_or(cross(sub(b, a), sub(d, c)), Z);
                (0..3).for_each(|e| out[e][s.at(j, i)] = n[e]);
            }
        }
    }
}
