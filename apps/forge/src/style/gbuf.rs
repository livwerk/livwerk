use super::tone::{flat_at, flatten, smooth, unit};
use engine_core_base::fm;
use engine_core_mesh::v::*;
use engine_core_trace::mat::Alpha;
use engine_core_trace::scene::{Kind, Scene, Surf};
use engine_core_trace::reel::{Flat, Look};
use engine_core_trace::{Camera, Lamp, Setup};

pub use engine_core_trace::reel::Dot;

pub struct Want {
    pub look: Look,
    pub floor: u32,
}

pub struct Film {
    pub w: usize,
    pub h: usize,
    pub aa: usize,
    pub dots: Vec<Dot>,
    pub shut: Vec<f32>,
    pub cam: Camera,
    pub key: V3,
    pub floor: u32,
}

pub fn key(set: &Setup) -> V3 {
    let luma = |c: V3| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    set.lamps.iter().filter_map(|l| if let Lamp::Dir { to, rgb, .. } = l { Some((*to, luma(*rgb))) } else { None }).max_by(|a, b| a.1.total_cmp(&b.1)).map_or(norm([0.4, 0.8, 0.5]), |x| norm_or(x.0, Y))
}

struct Eye<'a> {
    sc: &'a Scene,
    flats: &'a [Option<Flat>],
    want: &'a Look,
    key: V3,
    ortho: bool,
    clear: bool,
}

fn basis(n: V3) -> (V3, V3) {
    let t = norm_or(cross(if n[1].abs() > 0.9 { X } else { Y }, n), X);
    (t, cross(n, t))
}

impl Eye<'_> {
    fn paint(&self, s: &Surf, z: f32) -> V3 {
        let m = self.sc.mat(s);
        let full = self.sc.base(s);
        let Some(f) = m.base_tex.and_then(|t| self.flats[t as usize].as_ref()) else { return [full[0], full[1], full[2]] };
        let area = len(cross(sub(s.tp[1], s.tp[0]), sub(s.tp[2], s.tp[0])));
        let flat = ((s.tuv[1][0] - s.tuv[0][0]) * (s.tuv[2][1] - s.tuv[0][1]) - (s.tuv[1][1] - s.tuv[0][1]) * (s.tuv[2][0] - s.tuv[0][0])).abs();
        let dense = fm::sqrtf(flat / area.max(1e-16)) * f.full;
        let t = flat_at(f, s.uv, dense * if self.ortho { 1.0 } else { z } * self.want.grain * self.want.wide);
        let mut c = [0, 1, 2].map(|k| t[k] * m.base[k] * s.col[k] * s.tint[k] * m.tint[k]);
        for l in &m.layers {
            c = lerp(c, l.color, l.at_n(s.p, s.n) * l.mix);
        }
        c
    }

    fn shade(&self, mut p: V3, to: V3) -> f32 {
        if !self.sc.blocked(p, to, 1e-4, 1e9) {
            return 0.0;
        }
        let mut dark = 0f32;
        for _ in 0..if self.clear { 10 } else { 0 } {
            let Some(h) = self.sc.cast(p, to, 1e-4, 1e9, Kind::Shadow) else { return dark };
            let s = self.sc.surf(&h);
            if self.sc.mat(&s).transmit < 0.35 {
                return 1.0;
            }
            dark = (dark + 0.1).min(0.34);
            p = madd(s.p, to, 1e-4 * (1.0 + len(s.p)));
        }
        1.0
    }

    fn open(&self, p: V3, n: V3, at: (i32, i32)) -> f32 {
        if dot(n, self.key) <= 0.02 {
            return 0.0;
        }
        let many = if self.want.soft > 0.0 { 6 } else { 1 };
        let (t, b) = basis(self.key);
        let own = unit(at.0, at.1, self.want.seed + 3);
        let hit: f32 = (0..many).map(|k| {
            let (a, r) = ((k as f32 + own) / many as f32 * std::f32::consts::TAU, self.want.soft * fm::sqrtf((k as f32 + 0.5) / many as f32));
            let to = norm(add(self.key, add(mul(t, r * fm::cosf(a)), mul(b, r * fm::sinf(a)))));
            self.shade(p, to)
        }).sum();
        1.0 - hit / many as f32
    }

    fn glint(&self, n: V3, d: V3) -> f32 {
        let half = norm(sub(self.key, d));
        let flat = |v: V3| norm_or([v[0], 0.0, v[2]], Y);
        let side = |turn: f32| { let (s, c) = (fm::sinf(rad(turn)), fm::cosf(rad(turn))); let h = flat(half); dot(flat(n), [h[0] * c + h[2] * s, 0.0, h[2] * c - h[0] * s]) };
        let wall = 1.0 - smooth(0.45, 0.6, n[1].abs());
        let bar = smooth(0.986, 0.989, side(0.0)).max(smooth(0.9975, 0.9982, side(17.0)));
        smooth(0.985, 0.99, dot(n, half)).max(bar * wall * 0.92)
    }

    fn touching(&self, s: &Surf, d: V3, past: f32) -> Option<Surf> {
        let (o, mut from) = (madd(s.p, d, -2.0 * past), 0f32);
        for _ in 0..4 {
            let h = self.sc.cast(o, d, from, 4.0 * past, Kind::Seen)?;
            let q = self.sc.surf(&h);
            if dot(q.ng, d) < 0.0 && self.sc.mat(&q).transmit < 0.35 {
                return Some(q);
            }
            from = h.t + past * 1e-3;
        }
        None
    }

    fn shut(&self, q: &Dot, (x, y): (i32, i32)) -> f32 {
        let (t, b) = basis(q.n);
        let o = madd(q.p, q.n, 2e-4 * (1.0 + len(q.p)));
        let (own, off) = (unit(x, y, self.want.seed + 11), unit(x, y, self.want.seed + 12));
        let hit: f32 = (0..self.want.rays).map(|k| {
            let (a, r2) = ((k as f32 * 0.618_034 + own).fract() * std::f32::consts::TAU, (k as f32 + off) / self.want.rays as f32);
            let r = fm::sqrtf(r2);
            let d = add(add(mul(t, r * fm::cosf(a)), mul(b, r * fm::sinf(a))), mul(q.n, fm::sqrtf(1.0 - r2)));
            self.sc.cast(o, d, 1e-4, self.want.reach, Kind::Shadow).map_or(0.0, |h| if self.sc.mat(&self.sc.surf(&h)).transmit > 0.35 { 0.0 } else { 1.0 })
        }).sum();
        hit / self.want.rays as f32
    }

    fn see(&self, mut o: V3, d: V3, far: f32, at: (i32, i32)) -> Dot {
        let mut out = Dot { z: far, stain: [1.0; 3], ..Default::default() };
        let (mut gone, mut inside) = (0f32, [0f32; 3]);
        let (start, mut next) = (o, None);
        for _ in 0..16 {
            let s = match next.take() {
                Some(s) => s,
                None => {
                    let Some(h) = self.sc.cast(o, d, 1e-4, far, Kind::Seen) else { break };
                    self.sc.surf(&h)
                }
            };
            let m = self.sc.mat(&s);
            let long = dist(s.p, start) - gone;
            gone += long;
            out.stain = [0, 1, 2].map(|k| out.stain[k] * fm::expf(-inside[k] * long).max(0.04));
            let n = if dot(s.n, d) > 0.0 { mul(s.n, -1.0) } else { s.n };
            let base = self.sc.base(&s);
            let sheer = if m.transmit > 0.35 { 1.0 } else if m.alpha == Alpha::Blend { 1.0 - base[3] } else { 0.0 };
            let side = if dot(s.ng, d) > 0.0 { -1.0 } else { 1.0 };
            let past = 1e-4 * (1.0 + len(s.p));
            if sheer > 0.02 && !(m.alpha == Alpha::Blend && base[3] > 0.9) {
                let front = dot(s.ng, d) < 0.0;
                let c = [base[0], base[1], base[2]];
                inside = if front { m.absorb } else { [0.0; 3] };
                if out.veil == 0 {
                    (out.veil, out.z) = (s.obj + 1, gone);
                }
                let edge = 1.0 - dot(n, mul(d, -1.0)).max(0.0);
                let dyed = m.absorb.iter().fold(0f32, |a, b| a.max(*b));
                let body = self.want.glass * if front { 1.0 } else { 0.35 } * (1.0 - 0.85 * smooth(1.0, 12.0, dyed));
                let wall = smooth(0.6, 0.78, edge);
                let hue = lerp([0.8, 0.91, 0.94], [0.42, 0.6, 0.7], wall);
                out.stain = [0, 1, 2].map(|k| out.stain[k] * (1.0 - body * (1.0 - hue[k])) * (1.0 - 0.7 * (1.0 - c[k].min(1.0))));
                if front {
                    out.shine = out.shine.max(self.glint(n, d)).max(smooth(0.86, 0.93, edge) * 0.7);
                }
                o = madd(s.p, d, past);
                next = if front { None } else { self.touching(&s, d, past) };
                continue;
            }
            let p = madd(s.p, s.ng, side * past);
            let (rough, metal, coat) = self.sc.rough_metal_coat(&s);
            let e = self.sc.emit(&s, base);
            let peak = e[0].max(e[1]).max(e[2]);
            let (n, p, strand) = if let Some(f) = &s.fiber {
                (norm_or(add(mul(n, 0.35), f.t), n), madd(p, self.key, 0.02 * len(sub(self.sc.hi, self.sc.lo))), 0.74 + 0.34 * s.uv[1].clamp(0.0, 1.0))
            } else {
                (n, p, 1.0)
            };
            let alb = if peak > 0.02 { mul(e, 1.0 / peak) } else { self.paint(&s, gone) };
            out = Dot { alb: mul(alb, strand), n, p: s.p, z: if out.veil > 0 { out.z } else { gone }, id: s.obj + 1, lit: self.open(p, n, at), glow: peak, rough: if coat > 0.3 { rough.min(0.2 + 0.3 * m.coat_rough) } else { rough }, metal, wet: coat, hair: m.fiber || s.fiber.is_some(), ..out };
            break;
        }
        out
    }
}

pub fn flats(sc: &Scene, tones: usize) -> Vec<Option<Flat>> {
    let used = |t: usize| sc.mats.iter().any(|m| m.base_tex == Some(t as u32) && matches!(m.alpha, Alpha::Opaque));
    sc.texs.iter().enumerate().map(|(i, t)| used(i).then(|| flatten(t.as_ref(), tones))).collect()
}

pub fn shoot(v: &super::View, want: &Want, flats: &[Option<Flat>], mut dots: Vec<Dot>) -> Film {
    let ((w, h), look, cam) = (v.size, &want.look, v.set.cam);
    dots.resize((w * h * look.aa * look.aa) as usize, Dot::default());
    if v.card.is_none_or(|l| l.sight(look, &v.set.cam, flats, &mut dots).is_err()) {
        trace(v, look, flats, &mut dots);
    }
    let (w, h, aa) = (w as usize, h as usize, look.aa as usize);
    let mut film = Film { w, h, aa, dots, shut: Vec::new(), cam, key: look.key, floor: want.floor };
    film.shut = soften(&film);
    film
}

fn trace(v: &super::View, look: &Look, flats: &[Option<Flat>], dots: &mut [Dot]) {
    let (sc, cam, (w, h), aa) = (v.sc, v.set.cam, v.size, look.aa);
    let eye = Eye { sc, flats, want: look, key: look.key, ortho: cam.ortho.is_some(), clear: sc.mats.iter().any(|m| m.transmit >= 0.35) };
    let (bw, bh) = (w * aa, h * aa);
    let far = len(sub(sc.hi, sc.lo)) * 50.0 + 1e4;
    engine_core_trace::par::fill(dots, bw as usize, &|y, line| for (x, to) in (0..bw).zip(line) {
        let (o, d) = cam.ray((x as f32 + 0.5) / bw as f32 * 2.0 - 1.0, 1.0 - (y as f32 + 0.5) / bh as f32 * 2.0, w as f32 / h as f32);
        let mut dot = eye.see(o, d, far, (x as i32, y as i32));
        if x % aa == aa / 2 && y % aa == aa / 2 && dot.id != 0 && !dot.hair && look.rays > 0 {
            dot.shut = eye.shut(&dot, ((x / aa) as i32, (y / aa) as i32));
        }
        *to = dot;
    });
}

fn soften(f: &Film) -> Vec<f32> {
    let (w, h, aa) = (f.w, f.h, f.aa);
    let at = |x: usize, y: usize| &f.dots[(y * aa + aa / 2) * w * aa + x * aa + aa / 2];
    let raw: Vec<f32> = (0..w * h).map(|i| at(i % w, i / w).shut).collect();
    let pass = |src: &[f32], dx: usize, dy: usize| crate::par::rows(h as u32, &|y| (0..w).map(|x| {
        let (q, mut s, mut n) = (at(x, y as usize), 0f32, 0f32);
        for k in -5i64..=5 {
            let (i, j) = (x as i64 + k * dx as i64, y as i64 + k * dy as i64);
            if i < 0 || j < 0 || i >= w as i64 || j >= h as i64 {
                continue;
            }
            let o = at(i as usize, j as usize);
            let g = if o.id == q.id { smooth(0.75, 0.98, dot(o.n, q.n)) } else { 0.0 } * (1.0 - (k.abs() as f32) / 6.0);
            s += src[j as usize * w + i as usize] * g;
            n += g;
        }
        if n > 0.0 { s / n } else { src[y as usize * w + x] }
    }).collect::<Vec<f32>>()).concat();
    pass(&pass(&raw, 1, 0), 0, 1)
}

impl Film {
    pub fn shut_at(&self, i: usize) -> f32 {
        let bw = self.w * self.aa;
        let (x, y) = ((i % bw) as f32 / self.aa as f32 - 0.5 + 0.5 / self.aa as f32, (i / bw) as f32 / self.aa as f32 - 0.5 + 0.5 / self.aa as f32);
        let id = self.dots[i].id;
        let (fx, fy) = (x.floor(), y.floor());
        let (mut s, mut n) = (0f32, 1e-5f32);
        for (a, b) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let (px, py) = ((fx as i64 + a).clamp(0, self.w as i64 - 1) as usize, (fy as i64 + b).clamp(0, self.h as i64 - 1) as usize);
            let same = self.dots[(py * self.aa + self.aa / 2) * bw + px * self.aa + self.aa / 2].id == id;
            let k = (1.0 - (x - px as f32).abs()).max(0.0) * (1.0 - (y - py as f32).abs()).max(0.0) * if same { 1.0 } else { 0.002 };
            s += self.shut[py * self.w + px] * k;
            n += k;
        }
        s / n
    }

    pub fn ray(&self, x: f32, y: f32) -> V3 {
        self.cam.ray(x / self.w as f32 * 2.0 - 1.0, 1.0 - y / self.h as f32 * 2.0, self.w as f32 / self.h as f32).1
    }

    pub fn px(&self, z: f32) -> f32 {
        2.0 * self.cam.ortho.unwrap_or(self.cam.tan_half * z) / self.h as f32
    }
}
