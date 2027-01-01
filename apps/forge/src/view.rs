use crate::cam::{self, Cam};
use crate::color;
use crate::scene::RScene;
use crate::stage::Tex;
use engine_api::ApiError;
use engine_core_mesh::noise::hash3;
use engine_core_mesh::v::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Shaded,
    Normal,
    Uv,
    Wire,
    Id,
    Zebra,
    Lit,
}

impl Mode {
    pub const NAMES: &'static str = "shaded, normal, uv (checkerboard for stretch and seams), wire, id (one color per object), zebra (stripes show surface continuity)";
    pub fn parse(s: &str) -> Result<Mode, ApiError> {
        Ok(match s {
            "shaded" => Mode::Lit,
            "normal" => Mode::Normal,
            "uv" => Mode::Uv,
            "wire" => Mode::Wire,
            "id" => Mode::Id,
            "zebra" => Mode::Zebra,
            _ => return Err(ApiError::bad_args(format!("Unknown view mode {s}")).hint(format!("Available: {}", Mode::NAMES))),
        })
    }
}

const BACK: V3 = [0.9, 0.0, 0.7];

fn grain(sc: &RScene, s: &engine_core_trace::scene::Surf, step: f32) -> f32 {
    let m = sc.mat_of(s);
    let Some(t) = m.base_tex.or(m.normal_tex).and_then(|t| sc.sc.texs.get(t as usize)) else { return 0.0 };
    let (a, b) = (sub(s.tp[1], s.tp[0]), sub(s.tp[2], s.tp[0]));
    let (u, v) = ([s.tuv[1][0] - s.tuv[0][0], s.tuv[1][1] - s.tuv[0][1]], [s.tuv[2][0] - s.tuv[0][0], s.tuv[2][1] - s.tuv[0][1]]);
    let world = len(cross(a, b));
    if world <= 0.0 { 0.0 } else { engine_core_base::fm::sqrtf((u[0] * v[1] - u[1] * v[0]).abs() / world) * step * t.size().0 as f32 }
}

fn soft_base(sc: &RScene, s: &engine_core_trace::scene::Surf, texels: f32) -> [f32; 4] {
    if texels < 1.5 {
        return sc.base(s);
    }
    let m = sc.mat_of(s);
    let size = m.base_tex.and_then(|t| sc.sc.texs.get(t as usize)).map_or(1024.0, |t| t.size().0 as f32);
    let n = (texels.ceil() as i32).clamp(2, if crate::live::on() { 3 } else { 6 });
    let w = texels / size;
    let mut sum = [0f32; 4];
    for j in 0..n {
        for i in 0..n {
            let mut q = s.clone();
            q.uv = [s.uv[0] + ((i as f32 + 0.5) / n as f32 - 0.5) * w, s.uv[1] + ((j as f32 + 0.5) / n as f32 - 0.5) * w];
            let c = sc.base(&q);
            (0..4).for_each(|k| sum[k] += c[k]);
        }
    }
    sum.map(|x| x / (n * n) as f32)
}

fn pixel(sc: &RScene, cam: &Cam, (sx, sy): (f32, f32), aspect: f32, rows: f32, mode: Mode, near: f32) -> V3 {
    let (o, d) = cam.ray(sx, sy, aspect);
    let far = len(sub(sc.hi, sc.lo)) * 20.0 + 1000.0;
    let k = 0.5 + 0.5 * sy;
    let sky = [0.16 + 0.10 * k, 0.17 + 0.10 * k, 0.19 + 0.11 * k];
    let (mut at, mut left, mut sum) = (near, 1.0f32, [0f32; 3]);
    let mut past: Vec<u32> = Vec::new();
    for _ in 0..12 {
        let Some(h) = (if past.is_empty() { sc.bvh.first(o, d, at, far, &mut |t, u, v, _| sc.solid_at(t, u, v)) } else { sc.bvh.closest(o, d, at, far, &mut |t, u, v, _| !past.contains(&t) && sc.solid_at(t, u, v)) }) else { break };
        let (c, a) = shade(sc, cam, o, d, far, h, rows, mode, near > 0.01);
        sum = madd(sum, c, left * a);
        left *= 1.0 - a;
        past.push(h.tri);
        at = h.t * (1.0 - 1e-6);
        if left < 0.02 {
            return sum;
        }
    }
    let sky = if mode == Mode::Lit { crate::lit::back(sc, cam, o, d, sy, far) } else { sky };
    madd(sum, sky, left)
}

fn shade(sc: &RScene, cam: &Cam, _: V3, d: V3, far: f32, h: crate::ray::Hit, rows: f32, mode: Mode, cut: bool) -> (V3, f32) {
    let s = sc.surf(&h);
    let m = sc.mat_of(&s);
    let facing = dot(s.ng, d) < 0.0;
    if !facing && !m.two_sided && !matches!(mode, Mode::Id | Mode::Zebra) {
        let k = 0.35 + 0.65 * (-dot(s.ng, d)).abs();
        if m.alpha == crate::stage::Alpha::Blend || m.transmit > 0.3 {
            return ([0.0; 3], 0.0);
        }
        return (if cut { mul([0.42, 0.43, 0.46], k) } else { mul(BACK, k) }, 1.0);
    }
    let texels = if matches!(mode, Mode::Shaded | Mode::Wire | Mode::Lit) { grain(sc, &s, cam.ortho.unwrap_or(h.t * cam.tan_half) * 2.0 / rows) } else { 0.0 };
    let mut n = if matches!(mode, Mode::Shaded | Mode::Lit) && texels < 4.0 { sc.shading_normal(&s) } else { s.n };
    if dot(n, d) > 0.0 {
        n = mul(n, -1.0);
    }
    if mode == Mode::Zebra {
        let r = madd(d, n, -2.0 * dot(d, n));
        let q = engine_core_base::fm::atan2f(r[1], engine_core_base::fm::sqrtf(r[0] * r[0] + r[2] * r[2])) * 7.0;
        return ([0.06 + 0.84 * (engine_core_base::fm::sinf(q * core::f32::consts::PI) * 6.0 + 0.5).clamp(0.0, 1.0); 3], 1.0);
    }
    let base = soft_base(sc, &s, texels);
    let albedo: V3 = match mode {
        Mode::Shaded | Mode::Wire | Mode::Lit => [base[0], base[1], base[2]],
        Mode::Normal => return ([0.5 + 0.5 * s.n[0], 0.5 + 0.5 * s.n[1], 0.5 + 0.5 * s.n[2]].map(|x| x * x), 1.0),
        Mode::Uv => {
            let c = ((s.uv[0] * 8.0).floor() as i64 + (s.uv[1] * 8.0).floor() as i64).rem_euclid(2) as f32;
            let fine = ((s.uv[0] * 64.0).floor() as i64 + (s.uv[1] * 64.0).floor() as i64).rem_euclid(2) as f32;
            let k = 0.25 + 0.5 * c + 0.12 * fine;
            [k * (0.4 + 0.6 * s.uv[0].rem_euclid(1.0)), k * 0.8, k * (0.4 + 0.6 * s.uv[1].rem_euclid(1.0))]
        }
        Mode::Zebra => [0.0; 3],
        Mode::Id => {
            let hsh = hash3(s.obj as i32, s.mat as i32, 7, 1);
            [0.25 + 0.7 * (hsh & 255) as f32 / 255.0, 0.25 + 0.7 * ((hsh >> 8) & 255) as f32 / 255.0, 0.25 + 0.7 * ((hsh >> 16) & 255) as f32 / 255.0]
        }
    };
    let clear = if !matches!(mode, Mode::Shaded | Mode::Lit) { 1.0 } else if m.alpha == crate::stage::Alpha::Blend { base[3].clamp(0.05, 1.0) } else if m.transmit > 0.3 { 0.3 } else { 1.0 };
    if mode == Mode::Lit {
        let e = sc.emit(&s);
        let peak = e[0].max(e[1]).max(e[2]).max(1.0);
        return (add(crate::lit::shade(sc, cam, d, far, &s, n, albedo), mul(e, 0.8 / peak)), clear);
    }
    let l = norm(add(add(mul(cam.right, 0.45), mul(cam.up, 0.75)), mul(cam.fwd, -0.9)));
    let lit = dot(n, l).max(0.0);
    let lift = (if facing { 1e-4 } else { -1e-4 }) * (1.0 + len(s.p));
    let shadow = if lit > 0.0 && sc.bvh.dark(madd(s.p, s.ng, lift), l, 1e-4, far, &mut |t, u, v, _| { let k = &sc.sc.mats[sc.mat_at(t) as usize]; k.alpha != crate::stage::Alpha::Blend && k.transmit <= 0.3 && sc.solid_at(t, u, v) }) { 0.25 } else { 1.0 };
    let sky = 0.28 + 0.22 * n[1];
    let graze = (1.0 + dot(n, d)).clamp(0.0, 1.0);
    let rim = graze * graze * graze * 0.15;
    let e = sc.emit(&s);
    let peak = e[0].max(e[1]).max(e[2]).max(1.0);
    let mut c = add(mul(albedo, sky + 0.85 * lit * shadow + rim), mul(e, 0.8 / peak));
    if mode == Mode::Wire {
        let (eu, ev) = match sc.quad_at(h.tri) { 1 => (1.0, h.v), 2 => (h.u, 1.0), _ => (h.u, h.v) };
        let e = eu.min(ev).min(1.0 - h.u - h.v);
        if e < 0.025 {
            c = mul(c, 0.25);
        }
    }
    (c, clear)
}

pub fn render(sc: &RScene, cam: &Cam, w: u32, h: u32, aa: u32, mode: Mode) -> Vec<V3> {
    render_from(sc, cam, w, h, aa, mode, 1e-4)
}

pub fn render_from(sc: &RScene, cam: &Cam, w: u32, h: u32, aa: u32, mode: Mode, near: f32) -> Vec<V3> {
    let aspect = w as f32 / h as f32;
    let one = |x: f32, y: f32| pixel(sc, cam, (x / w as f32 * 2.0 - 1.0, 1.0 - y / h as f32 * 2.0), aspect, h as f32, mode, near);
    if aa < 2 {
        return crate::par::rows(h, &|y| (0..w).map(|x| one(x as f32 + 0.5, y as f32 + 0.5)).collect::<Vec<_>>()).into_iter().flatten().collect();
    }
    crate::panel::soft(w, h, &one)
}

pub fn sheet(sc: &RScene, views: &[String], cell: u32, aa: u32, mode: Mode) -> Result<(Tex, Vec<[u32; 4]>), ApiError> {
    let n = views.len().max(1) as u32;
    let cols = (1..=n).find(|c| c * c >= n).unwrap_or(1);
    let rows = n.div_ceil(cols);
    let gap = 2;
    let mut img = Tex::new(cols * cell + (cols - 1) * gap, rows * cell + (rows - 1) * gap, true);
    img.px.fill(255);
    let mut cells = Vec::new();
    for (k, v) in views.iter().enumerate() {
        let cam = cam::named(v, sc.lo, sc.hi, 1.0)?;
        let px = render(sc, &cam, cell, cell, aa, mode);
        let (ox, oy) = ((k as u32 % cols) * (cell + gap), (k as u32 / cols) * (cell + gap));
        for y in 0..cell {
            for x in 0..cell {
                let c = px[(y * cell + x) as usize];
                img.put(ox + x, oy + y, [color::to_byte(c[0]), color::to_byte(c[1]), color::to_byte(c[2]), 255]);
            }
        }
        cells.push([ox, oy, cell, cell]);
    }
    Ok((img, cells))
}
