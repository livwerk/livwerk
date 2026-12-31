use crate::img::Rgba;
use glam::Vec3;

struct Frame {
    x0: f32,
    nose_y: f32,
    eye_y: f32,
    eye_dx: f32,
    edge: f32,
}

fn frame(pos: &[Vec3], eyes: Option<[Vec3; 2]>) -> Option<Frame> {
    let (lo, hi) = pos.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
    if !(hi.x > lo.x && hi.y > lo.y) {
        return None;
    }
    let box_half = (hi.x - lo.x) * 0.5;
    let x0 = eyes.map_or((lo.x + hi.x) * 0.5, |e| (e[0].x + e[1].x) * 0.5);
    let nose = pos.iter().filter(|p| (p.x - x0).abs() < 0.15 * box_half).max_by(|a, b| a.z.total_cmp(&b.z))?;
    let (eye_y, eye_dx) = match eyes {
        Some(e) => ((e[0].y + e[1].y) * 0.5, ((e[0].x - e[1].x).abs() * 0.5).max(1e-4)),
        None => (nose.y + 0.4 * (nose.y - lo.y), 0.45 * box_half),
    };
    let h = eye_y - nose.y;
    if !(h > 1e-4) {
        return None;
    }
    let mut wide: Vec<f32> = pos.iter().filter(|p| p.y > nose.y - h && p.y < eye_y + h * 0.5).map(|p| (p.x - x0).abs()).collect();
    wide.sort_by(f32::total_cmp);
    let half = wide.get(wide.len() * 9 / 10).copied().unwrap_or(box_half).max(eye_dx * 1.2);
    Some(Frame { x0, nose_y: nose.y, eye_y, eye_dx, edge: half / eye_dx })
}

const TRI: [[f32; 2]; 3] = [[0.42, 0.6], [1.35, 0.6], [0.6, -0.4]];
const SOFT: f32 = 0.08;

fn tri_dist(p: [f32; 2], t: &[[f32; 2]; 3]) -> f32 {
    let mut out = f32::MIN;
    let mut d_edge = f32::MAX;
    for k in 0..3 {
        let (a, b) = (t[k], t[(k + 1) % 3]);
        let (ex, ey) = (b[0] - a[0], b[1] - a[1]);
        let len = (ex * ex + ey * ey).sqrt().max(1e-6);
        let c = t[(k + 2) % 3];
        let side = |q: [f32; 2]| ((q[0] - a[0]) * ey - (q[1] - a[1]) * ex) / len;
        let s = if side(c) > 0.0 { -side(p) } else { side(p) };
        out = out.max(s);
        let u = (((p[0] - a[0]) * ex + (p[1] - a[1]) * ey) / (len * len)).clamp(0.0, 1.0);
        let (dx, dy) = (p[0] - a[0] - ex * u, p[1] - a[1] - ey * u);
        d_edge = d_edge.min((dx * dx + dy * dy).sqrt());
    }
    if out <= 0.0 { out } else { d_edge }
}

fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn template(s: f32, v: f32, edge: f32) -> f32 {
    let base = 0.5 - 0.42 * (s / edge).clamp(-1.0, 1.0);
    if s <= 0.0 {
        return base;
    }
    let sn = if v >= -0.3 { 0.45 + 0.17 * ((0.55 - v) / 0.85).clamp(0.0, 1.0) } else { 0.62 + 1.3 * (-0.3 - v) };
    let d_nose = (s - sn).max(v - 1.05).max(-1.3 - v);
    let t_nose = (0.22 + 0.16 * (s / sn).clamp(0.0, 1.0)).min(base);
    let mut t = base + (t_nose - base) * (1.0 - smooth(-SOFT, SOFT, d_nose));
    let w = 1.0 - smooth(-SOFT, SOFT, tri_dist([s, v], &TRI));
    t += (t.max(0.49) - t) * w;
    t.clamp(0.02, 0.98)
}

fn threshold_at(f: &Frame, p: Vec3) -> [f32; 2] {
    let (u, v) = ((p.x - f.x0) / f.eye_dx, (p.y - f.nose_y) / (f.eye_y - f.nose_y));
    [template(-u, v, f.edge), template(u, v, f.edge)]
}

fn raster(p: [[f32; 2]; 3], size: usize, mut put: impl FnMut(usize, usize, [f32; 3])) {
    let area = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1]);
    if area.abs() < 1e-9 {
        return;
    }
    let lo = |k: usize| p.iter().map(|q| q[k]).fold(f32::MAX, f32::min).floor().clamp(0.0, size as f32 - 1.0) as usize;
    let hi = |k: usize| p.iter().map(|q| q[k]).fold(f32::MIN, f32::max).ceil().clamp(0.0, size as f32 - 1.0) as usize;
    for y in lo(1)..=hi(1) {
        for x in lo(0)..=hi(0) {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let w0 = ((p[1][0] - fx) * (p[2][1] - fy) - (p[2][0] - fx) * (p[1][1] - fy)) / area;
            let w1 = ((p[2][0] - fx) * (p[0][1] - fy) - (p[0][0] - fx) * (p[2][1] - fy)) / area;
            let w2 = 1.0 - w0 - w1;
            if w0 >= -0.02 && w1 >= -0.02 && w2 >= -0.02 {
                put(x, y, [w0, w1, w2]);
            }
        }
    }
}

pub fn bake(positions: &[[f32; 3]], uvs: &[[f32; 2]], indices: &[u32], size: usize, eyes: Option<[Vec3; 2]>) -> Option<Rgba> {
    let pos: Vec<Vec3> = positions.iter().map(|p| Vec3::from_array(*p)).collect();
    let f = frame(&pos, eyes)?;
    let mut data = vec![0u8; size * size * 4];
    for tri in indices.chunks_exact(3) {
        let c = [tri[0] as usize, tri[1] as usize, tri[2] as usize];
        let px = |i: usize| [(uvs[i][0] - uvs[i][0].floor()) * size as f32, (uvs[i][1] - uvs[i][1].floor()) * size as f32];
        raster([px(c[0]), px(c[1]), px(c[2])], size, |x, y, w| {
            let t = threshold_at(&f, pos[c[0]] * w[0] + pos[c[1]] * w[1] + pos[c[2]] * w[2]);
            let v = |s: usize| (t[s].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            data[(y * size + x) * 4..][..4].copy_from_slice(&[v(0), v(1), 255, 255]);
        });
    }
    for _ in 0..6 {
        let prev = data.clone();
        for y in 0..size {
            for x in 0..size {
                if prev[(y * size + x) * 4 + 2] != 0 {
                    continue;
                }
                let near = [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)];
                if let Some(&(nx, ny)) = near.iter().find(|(nx, ny)| *nx < size && *ny < size && prev[(ny * size + nx) * 4 + 2] != 0) {
                    let src = (ny * size + nx) * 4;
                    data[(y * size + x) * 4..][..4].copy_from_slice(&[prev[src], prev[src + 1], 128, 255]);
                }
            }
        }
    }
    for p in data.chunks_exact_mut(4).filter(|p| p[2] == 0) {
        p.copy_from_slice(&[255, 255, 0, 255]);
    }
    Some(Rgba { width: size as u32, height: size as u32, data })
}
