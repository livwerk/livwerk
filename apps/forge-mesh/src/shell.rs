use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, modify, normals, topo};

fn offsets(m: &Mesh, w: &topo::Weld, thickness: f32) -> Vec<V3> {
    let t = thickness as f64;
    let mut a = vec![[0f64; 6]; w.n];
    let mut b = vec![[0f64; 3]; w.n];
    let mut ws = vec![0f64; w.n];
    for tri in 0..m.nt() {
        let c = m.tri(tri);
        let p = c.map(|i| m.pos[i]);
        let f = cross(sub(p[1], p[0]), sub(p[2], p[0]));
        let l = len(f);
        if l == 0.0 {
            continue;
        }
        let n = f.map(|x| (x / l) as f64);
        let ang = normals::corner_angles(p);
        for k in 0..3 {
            let (cls, wt) = (w.class[c[k]] as usize, ang[k] as f64);
            let q = &mut a[cls];
            q[0] += wt * n[0] * n[0];
            q[1] += wt * n[0] * n[1];
            q[2] += wt * n[0] * n[2];
            q[3] += wt * n[1] * n[1];
            q[4] += wt * n[1] * n[2];
            q[5] += wt * n[2] * n[2];
            for j in 0..3 {
                b[cls][j] += wt * t * n[j];
            }
            ws[cls] += wt;
        }
    }
    (0..w.n).map(|i| {
        if ws[i] == 0.0 {
            return [0.0; 3];
        }
        let lam = ws[i] * 1e-6;
        let q = a[i];
        let (m00, m01, m02, m11, m12, m22) = (q[0] + lam, q[1], q[2], q[3] + lam, q[4], q[5] + lam);
        let det = m00 * (m11 * m22 - m12 * m12) - m01 * (m01 * m22 - m12 * m02) + m02 * (m01 * m12 - m11 * m02);
        let r = b[i];
        let mut d = if det.abs() > 1e-300 {
            let dx = r[0] * (m11 * m22 - m12 * m12) - m01 * (r[1] * m22 - m12 * r[2]) + m02 * (r[1] * m12 - m11 * r[2]);
            let dy = m00 * (r[1] * m22 - m12 * r[2]) - r[0] * (m01 * m22 - m12 * m02) + m02 * (m01 * r[2] - r[1] * m02);
            let dz = m00 * (m11 * r[2] - r[1] * m12) - m01 * (m01 * r[2] - r[1] * m02) + r[0] * (m01 * m12 - m11 * m02);
            [dx / det, dy / det, dz / det]
        } else {
            r.map(|x| x / ws[i])
        };
        let dl = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        if dl > 4.0 * t {
            d = d.map(|x| x * 4.0 * t / dl);
        }
        d.map(|x| x as f32)
    }).collect()
}

pub fn solidify(m: &mut Mesh, thickness: f32, crease_deg: f32) {
    let w = topo::weld(&m.pos, 0.0);
    let off = offsets(m, &w, thickness);
    modify::thicken(m, &w, |c| off[c], thickness, crease_deg);
}
