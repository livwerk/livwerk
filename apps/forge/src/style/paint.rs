use super::brush::{Canvas, Guide, Layer, blur};
use super::cel::color;
use super::edge::{Pen, lines};
use super::gbuf::{Dot, Film};
use super::tone::{cloud, lab, rgb, smooth, unit, wave};
use crate::args;
use engine_api::Value;
use engine_core_base::fm;
use engine_core_mesh::v::*;
use std::collections::BTreeMap;

struct Mix {
    cool: V3,
    warm: V3,
    dark: f32,
    steps: f32,
    chroma: f32,
    unify: f32,
}

impl Mix {
    fn shade(&self, f: &Film, d: &Dot, shut: f32, v: V3) -> V3 {
        let q = lab(d.alb);
        let q = [0.13 + 0.87 * q[0], q[1], q[2]];
        if d.glow > 0.0 {
            return rgb([q[0] + (0.95 - q[0]) * 0.5, q[1], q[2]]);
        }
        let nl = dot(d.n, f.key);
        let sun = smooth(-0.3, 0.9, nl) * d.lit;
        let sky = (1.0 - smooth(0.05, 0.95, shut)) * (0.72 + 0.28 * d.n[1]);
        let raw = (0.64 * sun + 0.36 * sky).clamp(0.0, 1.0);
        let n = self.steps.max(1.0);
        let stair = ((raw * n).floor() + smooth(0.32, 0.68, (raw * n).fract())) / n;
        let mut k = raw + (stair - raw) * 0.8;
        if d.metal > 0.5 {
            let r = sub(mul(d.n, 2.0 * dot(d.n, v)), v);
            let e = r[1] + 0.1 * fm::sinf(r[0] * 4.0);
            k = (0.34 * k + 0.66 * (0.62 + 0.5 * smooth(0.12, 0.6, e) - 0.5 * smooth(-0.4, 0.02, e) * (1.0 - smooth(0.02, 0.2, e)))).clamp(0.0, 1.15);
        }
        let l = q[0] * (self.dark + (1.04 - self.dark) * k) + 0.05 * k * (1.0 - q[0]);
        let c = [q[1] * self.chroma, q[2] * self.chroma];
        let (w, h) = ((1.0 - k).clamp(0.0, 1.0) * 0.42, k * 0.16);
        let mut out = [l, c[0] + (self.cool[1] - c[0]) * w + (self.warm[1] - c[0]) * h * 0.4, c[1] + (self.cool[2] - c[1]) * w + (self.warm[2] - c[1]) * h * 0.4];
        out = [out[0], out[1] + (self.warm[1] - out[1]) * self.unify, out[2] + (self.warm[2] - out[2]) * self.unify];
        let slick = (1.0 - d.rough).max(d.wet * 0.9);
        let half = norm_or(add(f.key, v), d.n);
        out = { let t = lab(rgb(out).map(|x| x).iter().zip(d.stain).map(|(a, b)| a * b).collect::<Vec<f32>>().try_into().unwrap_or([0.5; 3])); if d.veil > 0 { t } else { out } };
        let s = smooth(fm::cosf(0.1 + 0.3 * d.rough), fm::cosf(0.04 + 0.2 * d.rough), dot(d.n, half)) * smooth(0.4, 0.7, slick) * d.lit;
        rgb(lerp(out, [0.97, 0.0, 0.015], (s * 0.9).max(d.shine * 0.95).min(1.0)))
    }
}

fn paper(w: usize, h: usize, size: f32, seed: u32) -> Vec<f32> {
    crate::par::rows(h as u32, &|y| (0..w).map(|x| {
        let (x, y) = (x as f32 / size, y as f32 / size);
        (0.55 * wave(x / 2.6, y / 2.3, seed) + 0.4 * wave(x / 5.3 + 9.0, y / 4.6, seed + 1) + 0.3 * wave(x / 1.25, y / 1.2, seed + 2)).clamp(-1.0, 1.0)
    }).collect::<Vec<f32>>()).concat()
}

pub fn tooth(c: &mut [V3], w: usize, h: usize, amount: f32, size: f32, seed: u32) {
    let t = paper(w, h, size, seed);
    press(c, &t, w, h, amount);
}

fn press(c: &mut [V3], t: &[f32], w: usize, h: usize, amount: f32) {
    let at = |x: usize, y: usize| t[y.min(h - 1) * w + x.min(w - 1)];
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let slope = at(x + 1, y + 1) - at(x.saturating_sub(1), y.saturating_sub(1));
            let ink = 1.0 - (0.3 * c[i][0] + 0.6 * c[i][1] + 0.1 * c[i][2]).clamp(0.0, 1.0);
            let k = 1.0 + amount * (0.055 * slope + 0.16 * ink * t[i]);
            c[i] = c[i].map(|v| (v * k).clamp(0.0, 1.0));
        }
    }
}

fn frame(f: &Film, floor: u32) -> ([f32; 2], [f32; 2]) {
    let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
    let bw = f.w * f.aa;
    for (i, d) in f.dots.iter().enumerate().step_by(3) {
        if d.id != 0 && d.id != floor || d.veil != 0 {
            let p = [(i % bw) as f32 / f.aa as f32, (i / bw) as f32 / f.aa as f32];
            (lo, hi) = ([lo[0].min(p[0]), lo[1].min(p[1])], [hi[0].max(p[0]), hi[1].max(p[1])]);
        }
    }
    if lo[0] > hi[0] { ([0.0; 2], [f.w as f32, f.h as f32]) } else { (lo, hi) }
}

fn ways(f: &Film, w: usize, h: usize) -> Vec<[f32; 2]> {
    let at = |x: usize, y: usize| &f.dots[(y.min(h - 1) * f.aa) * w * f.aa + x.min(w - 1) * f.aa];
    let gap = (h / 90).max(2);
    crate::par::rows(h as u32, &|y| (0..w).map(|x| {
        let y = y as usize;
        let d = at(x, y);
        if d.id == 0 {
            return [1.0, 0.0];
        }
        let v = mul(f.ray(x as f32, y as f32), -1.0);
        let flat = |t: V3| [dot(t, f.cam.right), -dot(t, f.cam.up)];
        let bend: f32 = [(x + gap, y), (x.saturating_sub(gap), y), (x, y + gap), (x, y.saturating_sub(gap))].iter().map(|(i, j)| { let o = at(*i, *j); if o.id == d.id { (1.0 - dot(o.n, d.n)).clamp(0.0, 0.1) } else { 0.0 } }).sum();
        let round = smooth(0.0006, 0.006, bend);
        let key = [(d.n[0] * 4.0).round() as i32, (d.n[1] * 4.0).round() as i32];
        let pick = unit(d.id as i32 * 7 + key[0], key[1], 91);
        let axis = if d.n[1].abs() > 0.75 { if pick < 0.5 { X } else { norm([0.6, 0.0, 0.8]) } } else if pick < 0.6 { Y } else { norm(add(mul(Y, 0.7), mul(cross(Y, d.n), 0.7))) };
        let (a, b) = (flat(norm_or(cross(d.n, v), axis)), flat(axis));
        let s = if a[0] * b[0] + a[1] * b[1] < 0.0 { -1.0 } else { 1.0 };
        let o = [b[0] + (a[0] * s - b[0]) * round, b[1] + (a[1] * s - b[1]) * round];
        if o[0] * o[0] + o[1] * o[1] < 1e-6 { [0.7, -0.7] } else { o }
    }).collect::<Vec<_>>()).concat()
}

#[derive(Default)]
pub struct Grip {
    mid: Option<([f32; 2], [f32; 2])>,
    size: Option<f32>,
    grain: BTreeMap<u32, f32>,
}

pub fn draw(f: &Film, a: &Value, floor: u32, seed: u32, at: Option<&[Xf]>, hand: &mut Grip) -> Vec<V3> {
    let (w, h, aa) = (f.w, f.h, f.aa);
    let (s, sh, b, line) = (&a["shade"], &a["shadow"], &a["back"], &a["line"]);
    let u = h as f32 / 720.0;
    let sheet = color(b, "paper", [0.9, 0.85, 0.755]);
    let wash = color(b, "wash", [0.5, 0.64, 0.62]);
    let second = color(b, "wash2", [0.86, 0.62, 0.4]);
    let (cast, much) = (color(sh, "color", [0.25, 0.24, 0.42]), args::f(sh, "strength", 0.75));
    let mix = Mix { cool: lab(cast), warm: lab(color(s, "warm", [0.95, 0.72, 0.42])), dark: args::f(sh, "dark", 0.46), steps: args::f(s, "steps", 3.0), chroma: args::f(s, "chroma", 1.06), unify: args::f(s, "unify", 0.07) };
    let (lo, hi) = frame(f, floor);
    let mid = [(lo[0] + hi[0]) * 0.5, lo[1] * 0.45 + hi[1] * 0.55];
    let room = args::f(b, "room", 1.35);
    let half = [((hi[0] - lo[0]) * 0.5 * room).max(h as f32 * 0.3), ((hi[1] - lo[1]) * 0.5 * room).max(h as f32 * 0.26)];
    let (mid, half) = match hand.mid {
        Some((m, r)) => ([0, 1].map(|k| m[k] + (mid[k] - m[k]) * 0.08), [0, 1].map(|k| r[k] + (half[k] - r[k]) * 0.08)),
        None => (mid, half),
    };
    hand.mid = Some((mid, half));
    let depth = args::f(b, "strength", 0.62);
    let grain = paper(w, h, args::f(b, "grain", 1.0).max(0.2) * u, seed + 1);
    let under = crate::par::rows(h as u32, &|y| (0..w).map(|x| {
        let (px, py) = ((x as f32 - mid[0]) / half[0], (y as f32 - mid[1]) / half[1]);
        let (qx, qy) = (x as f32 / (150.0 * u), y as f32 / (150.0 * u));
        let r = fm::powf(fm::powf(px.abs(), 2.6) + fm::powf(py.abs(), 2.6), 1.0 / 2.6) + 0.26 * cloud(qx, qy, seed + 2) + 0.05 * cloud(qx * 6.0, qy * 6.0, seed + 3);
        let t = grain[y as usize * w + x];
        let cover = 1.0 - smooth(0.96 + 0.04 * t, 1.0 + 0.05 * t, r);
        let rim = smooth(0.84, 0.985, r) * cover;
        let bloom = 0.5 + 0.5 * cloud(qx * 0.9 + 7.0, qy * 0.9, seed + 4);
        let streak = 0.5 + 0.5 * cloud(qx * 0.7, qy * 4.5, seed + 5);
        let much = (cover * (0.34 + 0.4 * bloom + 0.22 * streak + 0.3 * rim) * depth * (1.0 - 0.1 * t)).clamp(0.0, 1.0);
        let hue = lerp(wash, second, smooth(0.35, 0.8, 0.5 + 0.5 * cloud(qx * 0.5 + 3.0, qy * 0.5, seed + 6) + 0.25 * py));
        ([0, 1, 2].map(|k| sheet[k] * (1.0 - much * (1.0 - hue[k]))), cover)
    }).collect::<Vec<_>>()).concat();
    let goal = crate::par::rows(h as u32, &|y| (0..w).map(|x| {
        let i = y as usize * w + x;
        let (mut sum, mut ids) = ([0f32; 3], [0u32; 9]);
        for k in 0..aa * aa {
            let j = (y as usize * aa + k / aa) * w * aa + x * aa + k % aa;
            let d = &f.dots[j];
            let shut = f.shut_at(j);
            let mut own = if d.id == 0 || d.id == floor {
                let dark = if d.id == floor { ((1.0 - d.lit) * 0.9).max(smooth(0.12, 0.7, shut)) * much } else { 0.0 };
                let c = under[i].0;
                [0, 1, 2].map(|k| c[k] * (1.0 - dark * (1.0 - cast[k])) * d.stain[k])
            } else {
                mix.shade(f, d, shut, mul(f.ray(x as f32, y as f32), -1.0))
            };
            if d.veil > 0 && (d.id == 0 || d.id == floor) {
                own = lerp(own, sheet.map(|x| (x * 1.1).min(0.97)), (d.shine * 0.95).min(1.0));
            }
            sum = add(sum, own);
            ids[k.min(8)] = if d.veil > 0 && (d.id == floor || d.id == 0) { d.veil | 1 << 24 } else if d.id == floor { 0 } else { d.id };
        }
        let n = aa * aa;
        ids[..n.min(9)].sort_unstable();
        (mul(sum, 1.0 / n as f32), ids[n.min(9) / 2])
    }).collect::<Vec<_>>()).concat();
    let (goal, id): (Vec<V3>, Vec<u32>) = goal.into_iter().unzip();
    let bare: Vec<u32> = id.iter().map(|i| (*i == 0) as u32).collect();
    let wide = blur(&goal, &bare, w, h, (5.0 * u).max(1.0) as usize);
    let goal = blur(&goal, &id, w, h, (1.6 * u).max(1.0) as usize);
    let way = ways(f, w, h);
    let mut c = Canvas { w, h, rgb: (0..w * h).map(|i| if id[i] == 0 { let t = 0.5 + 0.5 * grain[i]; lerp(wide[i], goal[i], t) } else { under[i].0 }).collect() };
    let back: Vec<Xf> = at.into_iter().flatten().map(|x| x.inverse().unwrap_or(Xf::ID)).collect();
    let (place, owner): (Vec<V3>, Vec<(u32, f32)>) = (0..w * h).map(|i| {
        let d = &f.dots[(i / w * aa) * w * aa + i % w * aa];
        let own = id[i] & 0xff_ffff;
        let p = if d.id == 0 { madd(f.cam.pos, f.ray((i % w) as f32, (i / w) as f32), d.z) } else { d.p };
        (back.get((own as usize).wrapping_sub(1)).map_or(p, |x| x.point(p)), (own, f.px(d.z)))
    }).unzip();
    let mut near: BTreeMap<u32, f32> = BTreeMap::new();
    owner.iter().filter(|x| x.0 > 0).for_each(|(o, px)| { near.entry(*o).and_modify(|v| *v = v.min(*px)).or_insert(*px); });
    near.into_iter().for_each(|(o, px)| { hand.grain.entry(o).or_insert(px); });
    let guide = Guide { color: &goal, id: &id, way: &way, tooth: &grain, place: &place, grain: &hand.grain };
    let size = *hand.size.get_or_insert((hi[1] - lo[1]).max(hi[0] - lo[0]).clamp(h as f32 * 0.2, h as f32) / 620.0) * args::f(s, "brush", 1.0).max(0.1);
    let fine = args::f(s, "detail", 1.0).clamp(0.0, 2.0);
    for (k, (r, long, least, body)) in [(21.0, 8.0, 0.0, 0.9), (11.0, 8.0, 0.02, 0.86), (5.5, 8.0, 0.032 / fine.max(0.2), 0.88), (2.6, 9.0, 0.045 / fine.max(0.2), 0.9)].into_iter().enumerate() {
        if k > 2 && fine < 0.3 {
            continue;
        }
        c.paint(&guide, &Layer { r: (r * size).max(1.3), long, least, body, jitter: args::f(s, "jitter", 1.0) * [0.05, 0.045, 0.035, 0.02][k], seed: seed + 100 * (k as u32 + 1) });
    }
    let ink = lines(f, &Pen::of(line, h, aa, seed + 9), floor);
    let pencil = color(line, "color", [0.11, 0.075, 0.07]);
    let (press_, loose) = (args::f(line, "strength", 0.85), args::f(line, "loose", 1.0));
    let tap = |x: f32, y: f32| {
        let (i, j) = ((x * aa as f32).clamp(0.0, (w * aa - 1) as f32) as usize, (y * aa as f32).clamp(0.0, (h * aa - 1) as f32) as usize);
        ink.a[j * w * aa + i]
    };
    let mut out = crate::par::rows(h as u32, &|y| (0..w).map(|x| {
        let i = y as usize * w + x;
        let (fx, fy) = (x as f32, y as f32);
        let q = |k: f32, o: u32| loose * u * 1.5 * cloud(fx / (k * u), fy / (k * u), seed + o);
        let (ax, ay, bx, by) = (q(46.0, 31), q(46.0, 32), q(70.0, 33), q(70.0, 34));
        let (mut one, mut two) = (0f32, 0f32);
        for k in 0..aa * aa {
            let (sx, sy) = (fx + (k % aa) as f32 / aa as f32, fy + (k / aa) as f32 / aa as f32);
            one += tap(sx + ax, sy + ay);
            two += tap(sx + bx * 1.8 + 1.1 * u, sy + by * 1.8 - 0.8 * u);
        }
        let n = (aa * aa) as f32;
        let (one, two) = (one / n, two / n);
        let t = grain[i];
        let run = smooth(-0.55, 0.1, cloud(fx / (60.0 * u), fy / (60.0 * u), seed + 35));
        let again = smooth(0.0, 0.5, cloud(fx / (90.0 * u), fy / (90.0 * u), seed + 36));
        let k = (one * (0.55 + 0.45 * run) + two * 0.4 * again).min(1.0) * smooth(-0.95, 0.1, t + 0.55 * one) * press_;
        lerp(c.rgb[i], pencil, k.clamp(0.0, 1.0))
    }).collect::<Vec<V3>>()).concat();
    press(&mut out, &grain, w, h, args::f(b, "tooth", 1.0));
    out
}
