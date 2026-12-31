use crate::Mesh;
use crate::v::*;

pub const MAX_VERTS: usize = 1_000_000;

fn sample(rows: &[Vec<V3>], i: usize, j: usize, t: f32) -> V3 {
    let p = rows[i][j];
    if t == 0.0 {
        return p;
    }
    let q = rows[i + 1][j];
    let delta = sub(q, p);
    let h = len(delta);
    if h <= 1e-20 {
        return lerp(p, q, t);
    }
    let tangent = |edge: V3| {
        if len(edge) <= 1e-20 { [0.0; 3] } else { mul(madd(delta, norm(edge), h), 0.5) }
    };
    let left = if i == 0 { delta } else { tangent(sub(p, rows[i - 1][j])) };
    let right = rows.get(i + 2).map_or(delta, |r| tangent(sub(r[j], q)));
    let u = 1.0 - t;
    let bend = sub(mul(sub(left, delta), u), mul(sub(right, delta), t));
    madd(lerp(p, q, t), bend, t * u)
}

fn root(group: &mut [usize], mut i: usize) -> usize {
    while group[i] != i {
        group[i] = group[group[i]];
        i = group[i];
    }
    i
}

fn join(group: &mut [usize], a: usize, b: usize) {
    let a = root(group, a);
    let b = root(group, b);
    group[a.max(b)] = a.min(b);
}

pub fn rails(rows: &[Vec<V3>], steps: usize, closed: bool, flip: bool) -> Result<Mesh, &'static str> {
    if rows.len() < 2 || steps == 0 {
        return Err("rails 至少两排,steps 必须是正整数");
    }
    let n = rows[0].len();
    if n < 2 + closed as usize || rows.iter().any(|r| r.len() != n) {
        return Err("rails 每排点数要相同,开放至少两点,闭合至少三点");
    }
    let width = n + closed as usize;
    let count = (rows.len() - 1).saturating_mul(steps).saturating_add(1);
    if count > MAX_VERTS / width {
        return Err("rails 采样后不能超过一百万顶点");
    }
    for row in rows {
        if row.iter().flatten().any(|x| !x.is_finite() || x.abs() > 1e8) {
            return Err("rails 坐标必须是有限数且绝对值不超过一亿米");
        }
        if closed && row[0] == row[n - 1] && row.iter().any(|p| *p != row[0]) {
            return Err("closed 时不要重复首点");
        }
    }
    let mut mesh = Mesh::new();
    let mat = mesh.mat("default");
    let mut group: Vec<usize> = (0..count * width).collect();
    for k in 0..count {
        let t = (k % steps) as f32 / steps as f32;
        for j in 0..width {
            let p = sample(rows, k / steps, j % n, t);
            let uv = [j as f32 / (width - 1) as f32, k as f32 / (count - 1) as f32];
            let a = mesh.push(p, [0.0; 3], uv, [255; 4]) as usize;
            if j == n {
                join(&mut group, a, a - n);
            }
            if j > 0 && mesh.pos[a - 1] == p {
                join(&mut group, a, a - 1);
            }
            if k > 0 && mesh.pos[a - width] == p {
                join(&mut group, a, a - width);
            }
        }
    }
    for k in 0..count - 1 {
        for j in 0..width - 1 {
            let a = k * width + j;
            let c = a + width;
            for [x, y, z] in [[a, a + 1, c], [a + 1, c + 1, c]] {
                let (y, z) = if flip { (z, y) } else { (y, z) };
                let p = mesh.pos[x];
                let face = cross(sub(mesh.pos[y], p), sub(mesh.pos[z], p));
                if face == [0.0; 3] {
                    continue;
                }
                mesh.push_tri(x as u32, y as u32, z as u32, mat);
                for v in [x, y, z] {
                    let r = root(&mut group, v);
                    mesh.nrm[r] = add(mesh.nrm[r], face);
                }
            }
        }
    }
    if mesh.nt() == 0 {
        return Err("rails 没有形成非退化三角形");
    }
    for i in 0..mesh.nv() {
        let r = root(&mut group, i);
        if r == i {
            let v = mesh.nrm[i];
            let s = v[0].abs().max(v[1].abs()).max(v[2].abs());
            mesh.nrm[i] = if s > 0.0 { norm(v.map(|x| x / s)) } else if flip { mul(Z, -1.0) } else { Z };
        } else {
            mesh.nrm[i] = mesh.nrm[r];
        }
    }
    mesh.compact();
    Ok(mesh)
}
