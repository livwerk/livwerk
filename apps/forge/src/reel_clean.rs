use crate::gpu::{Filter, Near, Whole};
use crate::photo::View;
use crate::reel_trail::{Aim, Trail, aim};
use engine_core_mesh::v::*;
use engine_core_trace::{Camera, Frame, Setup};

pub struct Held {
    pub fr: Frame,
    pub cam: Camera,
    pub at: Vec<Xf>,
    pub irr: Vec<V3>,
    pub behind: Vec<V3>,
    pub slot: usize,
    pub air: Vec<crate::plume::Now>,
    pub fixed: Option<std::sync::Arc<Vec<bool>>>,
    pub trail: Trail,
    pub torn: Vec<bool>,
}

impl Held {
    pub fn new(mut fr: Frame, cam: Camera, at: Vec<Xf>, set: &Setup, view: Option<&View>, slot: usize, air: Vec<crate::plume::Now>, fixed: &std::sync::Arc<Vec<bool>>) -> Held {
        set.veil(&cam, &mut fr);
        let aspect = fr.w as f32 / fr.h as f32;
        let both = engine_core_trace::par::rows(fr.h, 0, &|row| (row as usize * fr.w as usize..(row as usize + 1) * fr.w as usize).map(|i| {
            let a = fr.alpha[i];
            let own = |b: V3| [0, 1, 2].map(|k| (fr.rgb[i][k] - b[k]).max(0.0) / fr.albedo[i][k].max(0.02));
            if a >= 1.0 || a <= 0.0 && view.is_none() {
                return ([0.0; 3], own([0.0; 3]));
            }
            let (x, y) = ((i as u32 % fr.w) as f32 + 0.5, (i as u32 / fr.w) as f32 + 0.5);
            let sy = 1.0 - y / fr.h as f32 * 2.0;
            let d = cam.ray(x / fr.w as f32 * 2.0 - 1.0, sy, aspect).1;
            match view {
                Some(v) => (mul(v.through(&cam, d, i as u32 % fr.w, row), 1.0 - a), own([0.0; 3])),
                None => {
                    let b = mul(set.backdrop.at(&set.sky, d, (1.0 - sy) * 0.5), 1.0 - a);
                    (b, own(b))
                }
            }
        }).collect::<Vec<(V3, V3)>>());
        let (behind, irr): (Vec<V3>, Vec<V3>) = both.into_iter().flatten().unzip();
        if view.is_some() {
            fr.rgb.iter_mut().zip(&behind).for_each(|(c, b)| *c = add(*c, *b));
        }
        Held { fr, cam, at, irr, behind, slot, air, fixed: (set.fog.on() && view.is_none()).then(|| fixed.clone()), trail: Trail::default(), torn: Vec::new() }
    }

    fn tone(&self, k: usize) -> f32 {
        dot(self.fr.albedo[k], [0.2126, 0.7152, 0.0722]).clamp(0.0, 1.0).sqrt() * 0.9
    }

    pub fn follow(&mut self, trail: Trail) {
        let (w, h) = (self.fr.w as usize, self.fr.h as usize);
        if trail.hairy() {
            let f = &self.fr;
            self.torn = engine_core_trace::par::rows(f.h, 0, &|y| (0..w).map(|x| {
                let (y, i) = (y as usize, y as usize * w + x);
                f.pure[i] < 0.8 && (y.saturating_sub(1)..(y + 2).min(h)).any(|b| (x.saturating_sub(1)..(x + 2).min(w)).any(|a| trail.furry(f.id[b * w + a])))
            }).collect::<Vec<bool>>()).into_iter().flatten().collect();
        }
        self.trail = trail;
    }

    pub fn whole(&self, i: usize) -> bool {
        self.torn.get(i) != Some(&true)
    }

    pub fn spot(&self, i: usize, aspect: f32) -> V3 {
        let (w, h) = (self.fr.w, self.fr.h);
        let (o, d) = self.cam.ray(((i as u32 % w) as f32 + 0.5) / w as f32 * 2.0 - 1.0, 1.0 - ((i as u32 / w) as f32 + 0.5) / h as f32 * 2.0, aspect);
        madd(o, d, self.fr.depth[i])
    }

    fn aims(&self, q: &Held) -> Option<Vec<[f32; 4]>> {
        if self.trail.idle() {
            return None;
        }
        let (w, aspect) = (self.fr.w as usize, self.fr.w as f32 / self.fr.h as f32);
        Some(engine_core_trace::par::rows(self.fr.h, 0, &|y| (y as usize * w..(y as usize + 1) * w).map(|i| {
            if self.fr.id[i] == 0 {
                return [0.0; 4];
            }
            let p = self.spot(i, aspect);
            match aim(self, q, i, p, self.fr.normal[i]) {
                Aim::Rigid => [0.0; 4],
                Aim::Lost => [0.0, 0.0, 0.0, -1.0],
                Aim::Near(p, _) => [p[0], p[1], p[2], 1.0],
                Aim::Loose(p) => [p[0], p[1], p[2], 2.0],
            }
        }).collect::<Vec<[f32; 4]>>()).into_iter().flatten().collect())
    }

    fn fetch(&self, id: u32, p: V3, n: V3, tone: f32, aspect: f32, (turn, loose): (f32, bool)) -> Option<V3> {
        let f = &self.fr;
        let (sx, sy, _) = self.cam.project(p, aspect)?;
        let far = dist(p, self.cam.pos);
        let (x, y) = ((sx + 1.0) * 0.5 * f.w as f32 - 0.5, (1.0 - sy) * 0.5 * f.h as f32 - 0.5);
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let (mut sum, mut all) = ([0f32; 3], 0f32);
        for (i, j, w) in [(0, 0, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)), (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)] {
            let (xx, yy) = (x0 as i64 + i, y0 as i64 + j);
            if w < 1e-3 || xx < 0 || yy < 0 || xx >= f.w as i64 || yy >= f.h as i64 {
                continue;
            }
            let k = yy as usize * f.w as usize + xx as usize;
            let near = (f.depth[k] - far).abs();
            if f.id[k] == id && self.whole(k) && if loose { near < 0.05 * far + 1e-3 } else { near < 0.02 * far + 1e-3 && dot(f.normal[k], n) > turn && (self.tone(k) - tone).abs() < 0.13 } {
                sum = madd(sum, self.irr[k], w);
                all += w;
            }
        }
        (all > 0.3).then(|| mul(sum, 1.0 / all))
    }
}

pub fn clean(l: &[&Held], mid: usize, strength: f32, filter: Option<&Filter>, scale: f32) -> Result<Frame, String> {
    let me = l[mid];
    let f = &me.fr;
    let irr = match filter {
        Some(g) if strength > 0.0 => {
            let back: Vec<Option<Xf>> = me.at.iter().map(|x| x.inverse()).collect();
            let near: Vec<Near> = l.iter().enumerate().filter(|(j, _)| *j != mid).map(|(j, q)| Near { slot: q.slot, cam: &q.cam, weight: if j.abs_diff(mid) == 1 { 0.95 } else { 0.75 }, rel: back.iter().zip(&q.at).map(|(b, x)| b.map(|b| x.mul(b))).collect(), aim: me.aims(q) }).collect();
            let even = if g.smart() { crate::reel_calm::calm(l, mid) } else { None };
            let whole = match &even {
                Some(c) => Whole { albedo: &c.albedo, behind: &c.behind, cover: &c.cover, whole: &c.whole, scale },
                None => Whole { albedo: &f.albedo, behind: &me.behind, cover: if me.fixed.is_some() { &f.alpha } else { &[] }, whole: &[], scale },
            };
            let done = g.run(me.slot, &me.cam, &near, strength, g.smart().then_some(whole))?;
            if g.smart() {
                return Ok(Frame { w: f.w, h: f.h, rgb: done, alpha: f.alpha.clone(), albedo: Vec::new(), normal: Vec::new(), depth: f.depth.clone(), id: f.id.clone(), spot: Vec::new(), pure: Vec::new() });
            }
            done
        }
        _ => slow(l, mid, strength),
    };
    let rgb = engine_core_trace::par::rows(f.h, 0, &|y| (y as usize * f.w as usize..(y as usize + 1) * f.w as usize).map(|i| if f.id[i] == 0 { f.rgb[i] } else { add([0, 1, 2].map(|k| irr[i][k] * f.albedo[i][k].max(0.02)), me.behind[i]) }).collect::<Vec<V3>>()).into_iter().flatten().collect();
    Ok(Frame { w: f.w, h: f.h, rgb, alpha: f.alpha.clone(), albedo: Vec::new(), normal: Vec::new(), depth: f.depth.clone(), id: f.id.clone(), spot: Vec::new(), pure: Vec::new() })
}

fn slow(l: &[&Held], mid: usize, strength: f32) -> Vec<V3> {
    let me = l[mid];
    let f = &me.fr;
    let (w, h) = (f.w as usize, f.h as usize);
    let aspect = w as f32 / h as f32;
    let back: Vec<Option<Xf>> = me.at.iter().map(|x| x.inverse()).collect();
    let rows = engine_core_trace::par::rows(f.h, 0, &|y| {
        let y = y as usize;
        (0..w).map(|x| {
            let i = y * w + x;
            let id = f.id[i];
            let own = me.irr[i];
            if id == 0 || l.len() < 2 || !me.whole(i) {
                return own;
            }
            let tone = me.tone(i);
            let p = me.spot(i, aspect);
            let loose = matches!(aim(me, me, i, p, f.normal[i]), Aim::Loose(_));
            let (mut m1, mut m2, mut n) = ([0f32; 3], [0f32; 3], 0f32);
            for yy in y.saturating_sub(2)..(y + 3).min(h) {
                for xx in x.saturating_sub(2)..(x + 3).min(w) {
                    let k = yy * w + xx;
                    if f.id[k] == id && (loose || (me.tone(k) - tone).abs() < 0.13) {
                        let c = me.irr[k];
                        (m1, m2, n) = (add(m1, c), add(m2, [c[0] * c[0], c[1] * c[1], c[2] * c[2]]), n + 1.0);
                    }
                }
            }
            let mean = mul(m1, 1.0 / n);
            let dev = [0, 1, 2].map(|k| (m2[k] / n - mean[k] * mean[k]).max(0.0).sqrt() * 1.6 + 0.02 * mean[k]);
            let nw = f.normal[i];
            let home = back.get(id as usize - 1).copied().flatten();
            let (mut sum, mut all) = (own, 1f32);
            for (j, q) in l.iter().enumerate().filter(|(j, _)| *j != mid) {
                let (to, turn, n) = match (aim(me, q, i, p, nw), home) {
                    (Aim::Near(p, n), _) => (p, 0.6, n),
                    (Aim::Loose(p), _) => (p, 0.0, nw),
                    (Aim::Rigid, Some(b)) => { let x = q.at[id as usize - 1].mul(b); (x.point(p), 0.85, x.normal(nw)) }
                    _ => continue,
                };
                if let Some(c) = q.fetch(id, to, n, tone, aspect, (turn, loose)) {
                    let c = [0, 1, 2].map(|k| c[k].clamp(mean[k] - dev[k], mean[k] + dev[k]));
                    let k = if j.abs_diff(mid) == 1 { 0.95 } else { 0.75 };
                    (sum, all) = (madd(sum, c, k), all + k);
                }
            }
            mul(sum, 1.0 / all)
        }).collect::<Vec<V3>>()
    });
    let irr: Vec<V3> = rows.into_iter().flatten().collect();
    if strength <= 0.0 {
        return irr;
    }
    let rgb = irr.iter().zip(&f.albedo).map(|(c, a)| [0, 1, 2].map(|k| c[k] * a[k].max(0.02))).collect();
    let mut out = Frame { w: f.w, h: f.h, rgb, alpha: vec![1.0; irr.len()], albedo: f.albedo.clone(), normal: f.normal.clone(), depth: f.depth.clone(), id: f.id.clone(), spot: Vec::new(), pure: Vec::new() };
    engine_core_trace::post::denoise(&mut out, strength, 0);
    out.rgb.iter().zip(&f.albedo).map(|(c, a)| [0, 1, 2].map(|k| c[k] / a[k].max(0.02))).collect()
}

pub fn exposure(f: &Frame) -> f32 {
    let l = |c: &V3| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let (sum, n) = f.rgb.iter().step_by(7).map(l).filter(|x| *x > 1e-6).fold((0f32, 0f32), |(s, n), x| (s + x.ln(), n + 1.0));
    if n == 0.0 { 1.0 } else { (0.18 / (sum / n).exp()).clamp(1e-3, 1e4) }
}
