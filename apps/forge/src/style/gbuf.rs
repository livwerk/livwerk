use super::tone::{Flat, smooth, unit};
use engine_core_base::fm;
use engine_core_mesh::v::*;
use engine_core_trace::mat::Alpha;
use engine_core_trace::scene::{Kind, Scene, Surf};
use engine_core_trace::{Camera, Lamp, Setup};

#[derive(Clone, Copy, Default)]
pub struct Dot {
    pub alb: V3,
    pub n: V3,
    pub p: V3,
    pub z: f32,
    pub id: u32,
    pub veil: u32,
    pub lit: f32,
    pub glow: f32,
    pub shine: f32,
    pub stain: V3,
    pub rough: f32,
    pub metal: f32,
    pub wet: f32,
    pub hair: bool,
}

pub struct Want {
    pub aa: u32,
    pub tones: usize,
    pub wide: f32,
    pub soft: f32,
    pub rays: u32,
    pub reach: f32,
    pub glass: f32,
    pub floor: u32,
    pub seed: u32,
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
    want: &'a Want,
    key: V3,
    grain: f32,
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
        let dense = fm::sqrtf(flat / area.max(1e-16)) * f.size();
        let t = f.at(s.uv, dense * if self.ortho { 1.0 } else { z } * self.grain * self.want.wide);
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
            let (n, p, strand) = if m.fiber {
                let along = engine_core_trace::surf::frame(&s.tp, &s.tuv, s.n).map_or(n, |f| f.1);
                (norm_or(add(mul(n, 0.35), along), n), madd(p, self.key, 0.02 * len(sub(self.sc.hi, self.sc.lo))), 0.74 + 0.34 * s.uv[1].clamp(0.0, 1.0))
            } else {
                (n, p, 1.0)
            };
            let alb = if peak > 0.02 { mul(e, 1.0 / peak) } else { self.paint(&s, gone) };
            out = Dot { alb: mul(alb, strand), n, p: s.p, z: if out.veil > 0 { out.z } else { gone }, id: s.obj + 1, lit: self.open(p, n, at), glow: peak, rough: if coat > 0.3 { rough.min(0.2 + 0.3 * m.coat_rough) } else { rough }, metal, wet: coat, hair: m.fiber, ..out };
            break;
        }
        out
    }
}

pub fn shoot(sc: &Scene, set: &Setup, w: u32, h: u32, want: &Want) -> Film {
    let key = key(set);
    let used: Vec<bool> = (0..sc.texs.len()).map(|t| sc.mats.iter().any(|m| m.base_tex == Some(t as u32) && matches!(m.alpha, Alpha::Opaque))).collect();
    let flats: Vec<Option<Flat>> = sc.texs.iter().zip(used).map(|(t, on)| on.then(|| Flat::of(t.as_ref(), want.tones))).collect();
    let cam = set.cam;
    let grain = 2.0 * cam.ortho.unwrap_or(cam.tan_half) / h as f32;
    let eye = Eye { sc, flats: &flats, want, key, grain, ortho: cam.ortho.is_some(), clear: sc.mats.iter().any(|m| m.transmit >= 0.35) };
    let (bw, bh) = (w * want.aa, h * want.aa);
    let aspect = w as f32 / h as f32;
    let far = len(sub(sc.hi, sc.lo)) * 50.0 + 1e4;
    let ray = |x: f32, y: f32, tw: u32, th: u32| cam.ray((x + 0.5) / tw as f32 * 2.0 - 1.0, 1.0 - (y + 0.5) / th as f32 * 2.0, aspect);
    let dots = crate::par::rows(bh, &|y| (0..bw).map(|x| {
        let (o, d) = ray(x as f32, y as f32, bw, bh);
        eye.see(o, d, far, (x as i32, y as i32))
    }).collect::<Vec<Dot>>()).concat();
    let mut film = Film { w: w as usize, h: h as usize, aa: want.aa as usize, dots, shut: Vec::new(), cam, key, floor: want.floor };
    film.shut = if want.rays > 0 { occlude(sc, &film, want) } else { vec![0.0; (w * h) as usize] };
    film
}

fn occlude(sc: &Scene, f: &Film, want: &Want) -> Vec<f32> {
    let (w, h, aa) = (f.w, f.h, f.aa);
    let at = |x: usize, y: usize| &f.dots[(y * aa + aa / 2) * w * aa + x * aa + aa / 2];
    let raw = crate::par::rows(h as u32, &|y| (0..w).map(|x| {
        let q = at(x, y as usize);
        if q.id == 0 || q.hair {
            return 0.0;
        }
        let (t, b) = basis(q.n);
        let o = madd(q.p, q.n, 2e-4 * (1.0 + len(q.p)));
        let (own, off) = (unit(x as i32, y as i32, want.seed + 11), unit(x as i32, y as i32, want.seed + 12));
        let hit: f32 = (0..want.rays).map(|k| {
            let (a, r2) = ((k as f32 * 0.618_034 + own).fract() * std::f32::consts::TAU, (k as f32 + off) / want.rays as f32);
            let r = fm::sqrtf(r2);
            let d = add(add(mul(t, r * fm::cosf(a)), mul(b, r * fm::sinf(a))), mul(q.n, fm::sqrtf(1.0 - r2)));
            sc.cast(o, d, 1e-4, want.reach, Kind::Shadow).map_or(0.0, |h| if sc.mat(&sc.surf(&h)).transmit > 0.35 { 0.0 } else { 1.0 })
        }).sum();
        hit / want.rays as f32
    }).collect::<Vec<f32>>()).concat();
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
