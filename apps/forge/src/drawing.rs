use crate::args;
use crate::ink::{fill, line, text, wide};
use crate::scene::RScene;
use crate::stage::Tex;
use crate::toon::{Toon, render};
use engine_api::Value;
use engine_core_base::fm;
use engine_core_mesh::v::*;
use engine_core_trace::{Camera, Frame, Setup, Shot};

fn byte(c: V3) -> [u8; 4] {
    [crate::color::to_byte(c[0]), crate::color::to_byte(c[1]), crate::color::to_byte(c[2]), 255]
}

fn luma(c: V3) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

pub fn plain(sc: &mut RScene, n: usize, dye: Option<(V3, f32)>) {
    let mean: Vec<[f32; 4]> = sc.sc.texs.iter().map(|t| {
        let (w, h) = t.size();
        let lut = crate::color::lut();
        let mut s = [0f64; 4];
        for i in 0..4096u32 {
            let c = t.rgba((i % 64) * w / 64, (i / 64) * h / 64);
            for k in 0..3 {
                s[k] += if t.srgb() { lut[c[k] as usize] } else { c[k] as f32 / 255.0 } as f64;
            }
            s[3] += c[3] as f64 / 255.0;
        }
        s.map(|x| (x / 4096.0) as f32)
    }).collect();
    let cut = |m: &engine_core_trace::Mat| m.alpha != engine_core_trace::Alpha::Opaque;
    for m in sc.sc.mats.iter_mut().take(n) {
        if let Some((rgb, rough)) = dye {
            let keep = if cut(m) { m.base_tex } else { None };
            *m = engine_core_trace::Mat { name: m.name.clone(), base: [rgb[0], rgb[1], rgb[2], m.base[3].max(0.999)], base_tex: keep, alpha: if keep.is_some() { m.alpha } else { engine_core_trace::Alpha::Opaque }, two_sided: m.two_sided, normal_tex: m.normal_tex, normal: m.normal * 0.7, rough, spec: 0.35, ..Default::default() };
        } else if let Some(t) = m.base_tex.filter(|_| !cut(m)) {
            let c = mean.get(t as usize).copied().unwrap_or([1.0; 4]);
            (m.base, m.base_tex) = ([m.base[0] * c[0], m.base[1] * c[1], m.base[2] * c[2], m.base[3]], None);
        }
        if dye.is_none() {
            m.normal_tex = None;
        }
    }
}

pub fn cartoon(a: &Value, sc: &RScene, set: &Setup, floor: u32, w: u32, h: u32) -> Tex {
    let t = &a["toon"];
    let o = Toon { bands: args::u(t, "bands", 3).clamp(1, 8), outline: args::f(t, "outline", 2.0) * h as f32 / 720.0, line: args::v3(t, "line", [0.01; 3]).unwrap_or([0.01; 3]), rim: args::f(t, "rim", 0.0), ambient: args::f(t, "ambient", 1.0), aa: 3, crease: 38.0, thin: 0.55, flat: None, ground: floor };
    let mut shot = Shot::new(&sc.sc, set);
    shot.backdrop = false;
    let f = render(&shot, sc, w, h, &o);
    let mut lit: Vec<f32> = f.id.iter().zip(&f.rgb).zip(&f.alpha).filter(|((i, _), a)| **i == floor && **a >= 1.0).map(|((_, c), _)| luma(*c)).collect();
    lit.sort_by(f32::total_cmp);
    let full = lit.get(lit.len() * 19 / 20).copied().unwrap_or(1.0).max(1e-4);
    let (top, rim) = (args::v3(&a["back"], "top", [0.5; 3]).unwrap_or([0.5; 3]), args::v3(&a["back"], "rim", [0.8; 3]).unwrap_or([0.8; 3]));
    let gain = args::f(&a["display"], "exposure", 1.0);
    let env = set.sky.env;
    let dim = (luma(mul(add(add(env[0], env[1]), env[2]), o.ambient / 3.0)) * args::floats(&a["floor"], "rgb").first().copied().unwrap_or(0.8) / full).clamp(0.05, 0.98);
    let mut img = Tex::new(w, h, true);
    for (i, px) in img.px.chunks_exact_mut(4).enumerate() {
        let back = lerp(rim, top, 1.0 - (i as u32 / w) as f32 / h as f32);
        let seam = f.alpha[i] > 0.0 && f.alpha[i] < 1.0 && { let k = luma(f.rgb[i]) / f.alpha[i] / full; k > dim * 0.95 && k < 1.05 };
        let c = if seam {
            back
        } else if f.id[i] == floor && f.alpha[i] >= 1.0 {
            let k = (luma(f.rgb[i]) / full).min(1.0);
            mul(back, if k >= dim { 0.78 + 0.22 * (k - dim) / (1.0 - dim).max(1e-3) } else { 0.78 * k / dim })
        } else {
            let own = f.rgb[i].map(|x| x * gain);
            add(mul(own, 1.0), mul(back, 1.0 - f.alpha[i]))
        };
        px.copy_from_slice(&byte(c.map(|x| x.clamp(0.0, 1.0))));
    }
    img
}

struct Pen {
    ink: [u8; 4],
    faint: [u8; 4],
    u: f32,
}

fn arrow(img: &mut Tex, at: [f32; 2], d: [f32; 2], p: &Pen) {
    let (l, k) = (9.0 * p.u, 2.6 * p.u);
    fill(img, &[vec![at, [at[0] - d[0] * l - d[1] * k, at[1] - d[1] * l + d[0] * k], [at[0] - d[0] * l + d[1] * k, at[1] - d[1] * l - d[0] * k]]], p.ink);
}

fn size(img: &mut Tex, a: [f32; 2], b: [f32; 2], from: [f32; 2], s: &str, p: &Pen) {
    let d = [b[0] - a[0], b[1] - a[1]];
    let l = fm::sqrtf(d[0] * d[0] + d[1] * d[1]).max(1e-3);
    let d = [d[0] / l, d[1] / l];
    for q in [a, b] {
        let to = [q[0] + (q[0] - from[0] - (q[0] - from[0]) * d[0].abs()) * 0.12, q[1] + (q[1] - from[1] - (q[1] - from[1]) * d[1].abs()) * 0.12];
        let start = if d[0].abs() > 0.5 { [q[0], from[1]] } else { [from[0], q[1]] };
        line(img, start, to, p.u, p.faint);
    }
    line(img, a, b, 1.1 * p.u, p.ink);
    arrow(img, b, d, p);
    arrow(img, a, [-d[0], -d[1]], p);
    let (f, w) = (15.0 * p.u, wide(s, 15.0 * p.u));
    let at = if d[0].abs() > 0.5 { [(a[0] + b[0] - w) * 0.5, a[1] - 5.0 * p.u] } else { [a[0] - w - 6.0 * p.u, (a[1] + b[1] + f * 0.7) * 0.5] };
    text(img, at[0], at[1], f, p.ink, s);
}

fn stamp(img: &mut Tex, f: &Frame, x: i32, y: i32, ink: V3) {
    for j in 0..f.h as i32 {
        for i in 0..f.w as i32 {
            let (px, py) = (x + i, y + j);
            let q = (j as u32 * f.w + i as u32) as usize;
            let a = f.rgb[q][0].clamp(0.0, 1.0);
            if a > 0.0 && px >= 0 && py >= 0 && (px as u32) < img.w && (py as u32) < img.h {
                let o = img.at(px as u32, py as u32);
                img.put(px as u32, py as u32, std::array::from_fn(|k| if k == 3 { 255 } else { (o[k] as f32 * (1.0 - a) + ink[k] * 255.0 * a + 0.5) as u8 }));
            }
        }
    }
}

pub fn sheet(a: &Value, sc: &RScene, set: &Setup, w: u32, h: u32) -> Tex {
    let b = &a["sheet"];
    let (paper, ink) = (args::v3(b, "paper", [0.02, 0.1, 0.3]).unwrap_or([0.02, 0.1, 0.3]), args::v3(b, "ink", [0.9, 0.95, 1.0]).unwrap_or([1.0; 3]));
    let tone = |k: f32| -> [u8; 4] { let c = byte(paper); std::array::from_fn(|i| if i == 3 { 255 } else { (c[i] as f32 * (1.0 - k) + ink[i] * 255.0 * k) as u8 }) };
    let u = h as f32 / 720.0;
    let p = Pen { ink: tone(1.0), faint: tone(0.42), u };
    let mut img = Tex::new(w, h, true);
    let (fw, fh) = (w as f32, h as f32);
    for y in 0..h {
        for x in 0..w {
            let (dx, dy) = (x as f32 / fw - 0.5, y as f32 / fh - 0.5);
            img.put(x, y, byte(mul(paper, 1.12 - 0.55 * (dx * dx + dy * dy))));
        }
    }
    let m = 26.0 * u;
    let cell = 24.0 * u;
    let (mut x, mut k) = (m, 0);
    while x < fw - m + 1.0 {
        line(&mut img, [x, m], [x, fh - m], u, tone(if k % 5 == 0 { 0.13 } else { 0.06 }));
        (x, k) = (x + cell, k + 1);
    }
    (x, k) = (m, 0);
    while x < fh - m + 1.0 {
        line(&mut img, [m, x], [fw - m, x], u, tone(if k % 5 == 0 { 0.13 } else { 0.06 }));
        (x, k) = (x + cell, k + 1);
    }
    let frame = |img: &mut Tex, x0: f32, y0: f32, x1: f32, y1: f32, t: f32| [([x0, y0], [x1, y0]), ([x1, y0], [x1, y1]), ([x1, y1], [x0, y1]), ([x0, y1], [x0, y0])].iter().for_each(|(a, b)| line(img, *a, *b, t, p.ink));
    frame(&mut img, m, m, fw - m, fh - m, 2.2 * u);
    frame(&mut img, m * 0.55, m * 0.55, fw - m * 0.55, fh - m * 0.55, 0.9 * u);
    let e = sub(sc.hi, sc.lo);
    let mid = mul(add(sc.lo, sc.hi), 0.5);
    let (gap, left, top, cap) = (46.0 * u, 92.0 * u, 58.0 * u, 26.0 * u);
    let room = [fw * 0.63 - m - left - gap, fh - 2.0 * m - top - gap - cap * 2.0];
    let s = (room[0] / (e[0] + e[2]).max(1e-4)).min(room[1] / (e[1] + e[2]).max(1e-4));
    let (x0, y0) = (m + left + (room[0] - s * (e[0] + e[2])) * 0.4, m + top + (room[1] - s * (e[1] + e[2])) * 0.12);
    let take = |img: &mut Tex, fwd: V3, up: V3, half: [f32; 2], x: f32, y: f32, scale: f32| {
        let pad = 6.0 * u;
        let (vw, vh) = ((half[0] * 2.0 * scale + pad * 2.0).ceil().max(8.0) as u32, (half[1] * 2.0 * scale + pad * 2.0).ceil().max(8.0) as u32);
        let far = len(e) + 1.0;
        let cam = Camera { pos: madd(mid, fwd, -far), fwd, right: cross(up, fwd), up, tan_half: 0.3, ortho: Some(vh as f32 * 0.5 / scale), shift: [0.0; 2], aperture: 0.0, focus: far };
        let own = Setup { cam, ..set.clone() };
        let mut shot = Shot::new(&sc.sc, &own);
        shot.backdrop = false;
        let f = render(&shot, sc, vw, vh, &Toon { bands: 1, outline: 1.9 * u, line: [1.0; 3], rim: 0.0, ambient: 0.0, aa: 3, crease: 24.0, thin: 0.45, flat: Some([0.0; 3]), ground: 0 });
        stamp(img, &f, (x - pad).round() as i32, (y - pad).round() as i32, ink);
    };
    let (wide_, tall, deep) = (e[0] * s, e[1] * s, e[2] * s);
    let (x1, y1) = (x0 + wide_ + gap, y0 + tall + gap + cap);
    take(&mut img, [0.0, 0.0, -1.0], Y, [e[0] * 0.5, e[1] * 0.5], x0, y0, s);
    take(&mut img, [-1.0, 0.0, 0.0], Y, [e[2] * 0.5, e[1] * 0.5], x1, y0, s);
    take(&mut img, [0.0, -1.0, 0.0], [0.0, 0.0, -1.0], [e[0] * 0.5, e[2] * 0.5], x0, y1, s);
    let say = |v: f32| { let q = (v * 1000.0).round() as i64; if q >= 1000 { format!("{},{:03}", q / 1000, q % 1000) } else { q.to_string() } };
    size(&mut img, [x0, y0 - 24.0 * u], [x0 + wide_, y0 - 24.0 * u], [x0, y0 - 3.0 * u], &say(e[0]), &p);
    size(&mut img, [x1, y0 - 24.0 * u], [x1 + deep, y0 - 24.0 * u], [x1, y0 - 3.0 * u], &say(e[2]), &p);
    size(&mut img, [x0 - 24.0 * u, y0 + tall], [x0 - 24.0 * u, y0], [x0 - 3.0 * u, y0], &say(e[1]), &p);
    size(&mut img, [x0 - 24.0 * u, y1 + deep], [x0 - 24.0 * u, y1], [x0 - 3.0 * u, y1], &say(e[2]), &p);
    let name = |img: &mut Tex, x: f32, y: f32, t: &str| { let f = 14.0 * u; text(img, x - wide(t, f) * 0.5, y, f, p.ink, t); };
    name(&mut img, x0 + wide_ * 0.5, y0 + tall + 20.0 * u, "Front view");
    name(&mut img, x1 + deep * 0.5, y0 + tall + 20.0 * u, "Left view");
    name(&mut img, x0 + wide_ * 0.5, y1 + deep + 20.0 * u, "Top view");
    let (bx, by) = (fw - m - 470.0 * u, fh - m - 66.0 * u);
    let area = [(x1 + deep + gap).max(fw * 0.62), m + 30.0 * u, fw - m - 24.0 * u, by - 34.0 * u];
    let d = norm_or([fm::sinf(rad(45.0)) * fm::cosf(rad(35.264)), fm::sinf(rad(35.264)), fm::cosf(rad(45.0)) * fm::cosf(rad(35.264))], Y);
    let fwd = mul(d, -1.0);
    let right = norm_or(cross(Y, fwd), X);
    let up = cross(fwd, right);
    let reach = |q: V3| (0..3).map(|k| (q[k] * e[k]).abs()).sum::<f32>() * 0.5;
    let half = [reach(right), reach(up)];
    let low = [x0 + wide_ + gap, y1, area[2], if x0 + wide_ + gap > bx - 40.0 * u { by - 34.0 * u } else { fh - m - 40.0 * u }];
    let low = if low[2] - low[0] > bx - low[0] && low[3] > by { [low[0], low[1], bx - 20.0 * u, low[3]] } else { low };
    let under = [x0 + wide_ + gap, y1, area[2], by - 34.0 * u];
    let grow = |a: &[f32; 4]| ((a[2] - a[0]) / (half[0] * 2.0)).min((a[3] - a[1]) / (half[1] * 2.0)) * 0.94;
    let area = [area, low, under].into_iter().max_by(|a, b| grow(a).total_cmp(&grow(b))).unwrap_or(area);
    let k = grow(&area);
    let c = [(area[0] + area[2]) * 0.5, (area[1] + area[3]) * 0.5];
    take(&mut img, fwd, up, half, c[0] - half[0] * k, c[1] - half[1] * k, k);
    name(&mut img, c[0], c[1] + half[1] * k + 24.0 * u, "Isometric view");
    frame(&mut img, bx, by, fw - m, fh - m, 1.6 * u);
    let rows = [("Name", b["title"].as_str().unwrap_or("Untitled").to_string()), ("Size", format!("{} × {} × {}", say(e[0]), say(e[2]), say(e[1]))), ("Units", "mm".to_string()), ("Count", args::u(b, "parts", 1).to_string())];
    line(&mut img, [bx, by + 33.0 * u], [fw - m, by + 33.0 * u], u, p.faint);
    [58.0, 290.0, 348.0].iter().for_each(|x| line(&mut img, [bx + x * u, by], [bx + x * u, fh - m], u, p.faint));
    for (i, (n, v)) in rows.iter().enumerate() {
        let (x, y) = (bx + if i > 1 { 290.0 * u } else { 0.0 }, by + 33.0 * u * (i % 2) as f32 + 22.0 * u);
        text(&mut img, x + 13.0 * u, y, 15.0 * u, p.ink, n);
        text(&mut img, x + 70.0 * u, y, 15.0 * u, p.ink, v);
    }
    let bar = [1.0f32, 0.5, 0.2, 0.1, 0.05, 0.02, 0.01, 0.005].into_iter().chain([2.0, 5.0, 10.0, 20.0, 50.0]).min_by(|a, b| (a * s - 90.0 * u).abs().total_cmp(&(b * s - 90.0 * u).abs())).unwrap_or(1.0);
    let (sx, sy) = (m + 20.0 * u, fh - m - 14.0 * u);
    for i in 0..4 {
        let q = bar * s / 4.0;
        let (a, z) = (sx + q * i as f32, sx + q * (i + 1) as f32);
        line(&mut img, [a, sy], [z, sy], if i % 2 == 0 { 4.0 } else { 1.5 } * u, p.ink);
    }
    text(&mut img, sx + bar * s + 8.0 * u, sy + 4.0 * u, 13.0 * u, p.ink, &say(bar));
    img
}
