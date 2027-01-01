use super::back::Back;
use super::edge::{Pen, lines};
use super::gbuf::{Dot, Film};
use super::tone::{lab, rgb, smooth};
use crate::args;
use engine_api::Value;
use engine_core_base::fm;
use engine_core_mesh::v::*;

pub struct Cel {
    edge: f32,
    soft: f32,
    dark: f32,
    deep: f32,
    chroma: f32,
    tint: V3,
    cool: f32,
    light: f32,
    gloss: f32,
    metal: f32,
    rim: f32,
    rim_wide: f32,
    rim_color: V3,
    contact: f32,
    blush: f32,
    trace: f32,
    ink: V3,
}

pub fn color(v: &Value, k: &str, d: V3) -> V3 {
    args::color(v, k, [d[0], d[1], d[2], 1.0]).map_or(d, |c| [c[0], c[1], c[2]])
}

impl Cel {
    pub fn of(s: &Value, shadow: &Value, line: &Value) -> Cel {
        let f = |k: &str, d: f32| args::f(s, k, d);
        let g = |k: &str, d: f32| args::f(shadow, k, d);
        Cel {
            edge: g("edge", 0.1), soft: g("soft", 0.02), dark: g("dark", 0.72), deep: g("deep", 0.84), chroma: f("chroma", 1.12), tint: lab(color(shadow, "color", [0.16, 0.1, 0.5])), cool: g("tint", 0.28),
            light: f("light", 0.035), gloss: f("gloss", 1.0), metal: f("metal", 1.0), rim: f("rim", 0.5), rim_wide: f("rim_width", 3.0), rim_color: color(s, "rim_color", [1.0, 0.98, 0.94]), contact: g("contact", 0.46), blush: f("edge_warmth", 0.5),
            trace: args::f(line, "trace", 0.75), ink: color(line, "color", [0.012, 0.009, 0.02]),
        }
    }

    pub fn base(&self, alb: V3) -> V3 {
        let q = lab(alb);
        let c = fm::sqrtf(q[1] * q[1] + q[2] * q[2]);
        let k = self.chroma * (1.0 - 0.5 * smooth(0.13, 0.28, c));
        [q[0] + 0.05 * (1.0 - q[0]) + 0.02, q[1] * k, q[2] * k]
    }

    pub fn tone(&self, q: V3, level: f32, deep: f32) -> V3 {
        let c = fm::sqrtf(q[1] * q[1] + q[2] * q[2]);
        let w = self.cool * (1.0 - 0.45 * smooth(0.04, 0.18, c)) * (1.0 - level);
        let l = q[0] * (self.dark + (1.0 - self.dark) * level) * (1.0 - (1.0 - self.deep) * deep) + self.light * level * (1.0 - q[0]);
        let more = 1.0 + 0.16 * (1.0 - level);
        [l, q[1] * more + (self.tint[1] - q[1] * more) * w, q[2] * more + (self.tint[2] - q[2] * more) * w]
    }

    fn metallic(&self, d: &Dot, q: V3, v: V3, lit: f32) -> V3 {
        let r = sub(mul(d.n, 2.0 * dot(d.n, v)), v);
        let e = r[1] + 0.07 * fm::sinf(r[0] * 5.0 + r[2] * 3.0);
        let s = 0.012 + d.rough * 0.16;
        let step = |at: f32| smooth(at - s, at + s, e);
        let mut l = 0.96 + (0.46 - 0.96) * step(-0.52);
        l += (0.36 - 0.46) * step(-0.2);
        l += (0.92 - 0.36) * step(0.06);
        l += (1.2 - 0.92) * step(0.34);
        l += (0.98 - 1.2) * step(0.72);
        let l = 1.0 + (l - 1.0) * self.metal;
        let own = self.tone(q, 0.35 + 0.65 * lit, 0.0);
        let pale = ((l - 1.0) * 1.7).clamp(0.0, 0.5);
        [(own[0] * l).min(0.985), own[1] * (1.0 - pale) * (0.92 + 0.3 * (1.0 - l).max(0.0)), own[2] * (1.0 - pale) * (0.92 + 0.3 * (1.0 - l).max(0.0))]
    }

    pub fn shade(&self, f: &Film, i: usize, shut: f32, rim: f32) -> V3 {
        let d = &f.dots[i];
        let v = mul(f.ray((i % (f.w * f.aa)) as f32 / f.aa as f32, (i / (f.w * f.aa)) as f32 / f.aa as f32), -1.0);
        let q = self.base(d.alb);
        if d.glow > 0.0 {
            let k = smooth(0.0, 1.5, d.glow);
            return rgb([(q[0] + (0.97 - q[0]) * 0.55 * k).min(0.99), q[1], q[2]]);
        }
        let nl = dot(d.n, f.key);
        let lit = smooth(self.edge - self.soft, self.edge + self.soft, nl) * smooth(0.45, 0.55, d.lit) * (1.0 - smooth(self.contact + 0.2, self.contact + 0.24, shut));
        let deep = smooth(self.contact, self.contact + 0.04, shut) * (1.0 - lit);
        let mut c = if d.metal > 0.5 { self.metallic(d, q, v, lit) } else { self.tone(q, lit, deep) };
        if self.blush > 0.0 && lit > 0.5 && d.metal <= 0.5 {
            let k = self.blush * (1.0 - smooth(self.edge, self.edge + 0.1, nl));
            c = [c[0] * (1.0 - 0.06 * k), c[1] + 0.02 * k, c[2] + 0.012 * k];
        }
        let half = norm_or(add(f.key, v), d.n);
        let slick = (1.0 - d.rough).max(d.wet * 0.9);
        if self.gloss > 0.0 && slick > 0.42 && lit > 0.5 {
            let wide = 0.055 + 0.22 * d.rough;
            let s = smooth(fm::cosf(wide * 1.08), fm::cosf(wide * 0.94), dot(d.n, half)) * self.gloss * smooth(0.42, 0.6, slick);
            c = lerp(c, [0.985, c[1] * 0.12, c[2] * 0.12], s.min(1.0));
        }
        let mut out = rgb(c);
        if rim > 0.0 {
            out = lerp(out, lerp(self.rim_color, out, 0.25), (rim * self.rim * (0.45 + 0.55 * lit)).min(1.0));
        }
        lerp(out, [1.0; 3], d.shine.min(1.0))
    }
}

fn rims(f: &Film, wide: f32, floor: u32) -> Vec<f32> {
    let (w, h) = (f.w * f.aa, f.h * f.aa);
    let reach = wide * f.aa as f32 * f.h as f32 / 720.0;
    let back = [dot(f.key, f.cam.right), dot(f.key, f.cam.up)];
    crate::par::rows(h as u32, &|y| (0..w).map(|x| {
        let d = &f.dots[y as usize * w + x];
        if d.id == 0 || d.id == floor || reach <= 0.0 {
            return 0.0;
        }
        let n = [dot(d.n, f.cam.right), dot(d.n, f.cam.up)];
        let l = fm::sqrtf(n[0] * n[0] + n[1] * n[1]);
        if l < 0.35 {
            return 0.0;
        }
        let side = (n[0] * back[0] + n[1] * back[1]) / l;
        let r = reach * smooth(-0.15, 0.5, side);
        if r < 0.6 {
            return 0.0;
        }
        let (i, j) = (x as f32 + n[0] / l * r, y as f32 - n[1] / l * r);
        if i < 0.0 || j < 0.0 || i >= w as f32 || j >= h as f32 {
            return 0.0;
        }
        let o = &f.dots[j as usize * w + i as usize];
        let gap = f.px(d.z) * f.h as f32 * 0.035;
        if o.id == 0 || o.z - d.z > gap && (o.id != d.id || dot(sub(d.p, o.p), o.n).abs() > gap) { 1.0 } else { 0.0 }
    }).collect::<Vec<f32>>()).concat()
}

pub fn draw(f: &Film, a: &Value, back: &Back, floor: u32, seed: u32) -> Vec<V3> {
    let (s, line) = (&a["shade"], &a["line"]);
    let cel = Cel::of(s, &a["shadow"], line);
    let rim = rims(f, if cel.rim > 0.0 { cel.rim_wide } else { 0.0 }, floor);
    let ink = lines(f, &Pen::of(line, f.h, f.aa, seed), floor);
    let w = f.w * f.aa;
    crate::par::rows((f.h * f.aa) as u32, &|y| (0..w).map(|x| {
        let i = y as usize * w + x;
        let d = &f.dots[i];
        let shut = f.shut_at(i);
        let (px, py) = ((x as f32 + 0.5) / f.aa as f32, (y as f32 + 0.5) / f.aa as f32);
        let mut c = if d.id == 0 {
            back.sky(f, px, py)
        } else if d.id == floor {
            let ground = back.ground(f, d);
            let lit = smooth(0.45, 0.55, d.lit) * back.beam(d) * (1.0 - smooth(cel.contact, cel.contact + 0.03, shut));
            let q = lab(ground);
            let low = cel.tone(q, 0.0, smooth(cel.contact, cel.contact + 0.03, shut));
            rgb(lerp([low[0] + (q[0] - low[0]) * 0.3, low[1], low[2]], q, lit))
        } else {
            cel.shade(f, i, shut, rim[i])
        };
        if d.id == 0 || d.id == floor {
            c = lerp(c, [1.0; 3], d.shine.min(1.0));
        }
        if ink.a[i] > 0.0 {
            let o = lab(f.dots[ink.of[i] as usize].alb);
            let own = rgb([o[0] * 0.3, o[1] * 0.75, o[2] * 0.75]);
            c = lerp(c, lerp(cel.ink, own, cel.trace), ink.a[i]);
        }
        c
    }).collect::<Vec<V3>>()).concat()
}
