use engine_core_mesh::v::*;

pub fn relax(pos: &[V3], tris: &[[u32; 3]], uv: &[[f32; 2]], iters: u32) -> Option<Vec<[f32; 2]>> {
    let n = uv.len();
    if n < 4 || tris.len() < 2 {
        return None;
    }
    let xs: Vec<[[f64; 2]; 3]> = tris.iter().map(|t| crate::lscm::local(t.map(|v| pos[v as usize]))).collect();
    let cot: Vec<[f64; 3]> = xs.iter().map(|x| {
        [0, 1, 2].map(|k| {
            let (a, b, c) = (x[k], x[(k + 1) % 3], x[(k + 2) % 3]);
            let (e1, e2) = ([b[0] - a[0], b[1] - a[1]], [c[0] - a[0], c[1] - a[1]]);
            let cr = (e1[0] * e2[1] - e1[1] * e2[0]).abs();
            if cr < 1e-30 { 1e-3 } else { ((e1[0] * e2[0] + e1[1] * e2[1]) / cr).clamp(1e-3, 1e3) }
        })
    }).collect();
    let mut diag = vec![0f64; n];
    let mut edges: Vec<(usize, usize, f64)> = Vec::with_capacity(tris.len() * 3);
    for (t, tri) in tris.iter().enumerate() {
        for k in 0..3 {
            let (i, j, w) = (tri[(k + 1) % 3] as usize, tri[(k + 2) % 3] as usize, cot[t][k] * 0.5);
            diag[i] += w;
            diag[j] += w;
            edges.push((i, j, w));
        }
    }
    let pin = 0usize;
    let mut u: Vec<[f64; 2]> = uv.iter().map(|p| [p[0] as f64, p[1] as f64]).collect();
    let apply = |x: &[f64], out: &mut [f64]| {
        for i in 0..n {
            out[i] = diag[i] * x[i];
        }
        for &(i, j, w) in &edges {
            out[i] -= w * x[j];
            out[j] -= w * x[i];
        }
        out[pin] = x[pin];
    };
    let (mut b, mut r, mut z, mut p, mut ap, mut x) = (vec![0f64; n], vec![0f64; n], vec![0f64; n], vec![0f64; n], vec![0f64; n], vec![0f64; n]);
    for _ in 0..iters {
        let rot: Vec<[f64; 2]> = tris.iter().enumerate().map(|(t, tri)| {
            let (mut a, mut bb, mut c, mut d) = (0f64, 0f64, 0f64, 0f64);
            for k in 0..3 {
                let (i, j) = ((k + 1) % 3, (k + 2) % 3);
                let w = cot[t][k];
                let du = [u[tri[i] as usize][0] - u[tri[j] as usize][0], u[tri[i] as usize][1] - u[tri[j] as usize][1]];
                let dx = [xs[t][i][0] - xs[t][j][0], xs[t][i][1] - xs[t][j][1]];
                (a, bb, c, d) = (a + w * du[0] * dx[0], bb + w * du[0] * dx[1], c + w * du[1] * dx[0], d + w * du[1] * dx[1]);
            }
            let (cs, sn) = (a + d, c - bb);
            let l = (cs * cs + sn * sn).sqrt();
            if l < 1e-30 { [1.0, 0.0] } else { [cs / l, sn / l] }
        }).collect();
        for axis in 0..2 {
            b.fill(0.0);
            for (t, tri) in tris.iter().enumerate() {
                let [cs, sn] = rot[t];
                for k in 0..3 {
                    let (i, j) = ((k + 1) % 3, (k + 2) % 3);
                    let w = cot[t][k] * 0.5;
                    let dx = [xs[t][i][0] - xs[t][j][0], xs[t][i][1] - xs[t][j][1]];
                    let rd = if axis == 0 { cs * dx[0] - sn * dx[1] } else { sn * dx[0] + cs * dx[1] };
                    b[tri[i] as usize] += w * rd;
                    b[tri[j] as usize] -= w * rd;
                }
            }
            b[pin] = u[pin][axis];
            for i in 0..n {
                x[i] = u[i][axis];
            }
            apply(&x, &mut ap);
            for i in 0..n {
                r[i] = b[i] - ap[i];
                z[i] = if diag[i] > 0.0 && i != pin { r[i] / diag[i] } else { r[i] };
            }
            p.copy_from_slice(&z);
            let mut rz: f64 = r.iter().zip(&z).map(|(a, b)| a * b).sum();
            let rz0 = b.iter().map(|v| v * v).sum::<f64>().max(1e-300);
            for _ in 0..(4 * n).clamp(50, 2000) {
                if rz <= rz0 * 1e-20 {
                    break;
                }
                apply(&p, &mut ap);
                let pap: f64 = p.iter().zip(&ap).map(|(a, b)| a * b).sum();
                if pap <= 0.0 {
                    break;
                }
                let alpha = rz / pap;
                for i in 0..n {
                    x[i] += alpha * p[i];
                    r[i] -= alpha * ap[i];
                    z[i] = if diag[i] > 0.0 && i != pin { r[i] / diag[i] } else { r[i] };
                }
                let next: f64 = r.iter().zip(&z).map(|(a, b)| a * b).sum();
                let beta = next / rz;
                rz = next;
                for i in 0..n {
                    p[i] = z[i] + beta * p[i];
                }
            }
            for i in 0..n {
                u[i][axis] = x[i];
            }
        }
    }
    let out: Vec<[f32; 2]> = u.iter().map(|p| [p[0] as f32, p[1] as f32]).collect();
    let flipped = tris.iter().any(|t| {
        let (a, b, c) = (out[t[0] as usize], out[t[1] as usize], out[t[2] as usize]);
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]) <= 0.0
    });
    (!flipped && out.iter().flatten().all(|c| c.is_finite())).then_some(out)
}
