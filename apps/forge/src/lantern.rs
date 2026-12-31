use crate::scene::RScene;
use engine_core_base::fm;
use engine_core_mesh::v::*;
use engine_core_trace::scene::Kind;
use engine_core_trace::{Frame, Lamp, Mat, Setup};
use std::collections::HashMap;

const CELL: f32 = 0.06;
const DIM: f32 = 0.0008;

pub struct Lantern {
    pub at: V3,
    pub rgb: V3,
    pub face: Option<V3>,
    pub size: f32,
    pub seen: f32,
}

#[derive(Clone, Default)]
struct Pot {
    sum: V3,
    light: V3,
    area: f32,
    lean: V3,
    top: V3,
    big: f32,
    mix: [f32; 6],
    lo: V3,
    hi: V3,
}

impl Pot {
    fn add(&mut self, p: &[V3; 3], e: V3) {
        let c = cross(sub(p[1], p[0]), sub(p[2], p[0]));
        let two = len(c);
        if two <= 1e-12 {
            return;
        }
        let (n, a) = (mul(c, 1.0 / two), two * 0.5);
        let mid = mul(add(add(p[0], p[1]), p[2]), 1.0 / 3.0);
        if self.area == 0.0 {
            (self.lo, self.hi) = (mid, mid);
        }
        for q in p {
            (self.lo, self.hi) = (vmin(self.lo, *q), vmax(self.hi, *q));
        }
        if a > self.big {
            (self.big, self.top) = (a, n);
        }
        self.sum = madd(self.sum, mid, a);
        self.light = madd(self.light, e, a);
        self.lean = madd(self.lean, n, a);
        self.area += a;
        for (k, (i, j)) in [(0, 0), (1, 1), (2, 2), (0, 1), (0, 2), (1, 2)].into_iter().enumerate() {
            self.mix[k] += n[i] * n[j] * a;
        }
    }

    fn join(&mut self, o: &Pot) {
        if o.big > self.big {
            (self.big, self.top) = (o.big, o.top);
        }
        self.sum = add(self.sum, o.sum);
        self.light = add(self.light, o.light);
        self.lean = add(self.lean, o.lean);
        self.area += o.area;
        (self.lo, self.hi) = (vmin(self.lo, o.lo), vmax(self.hi, o.hi));
        self.mix.iter_mut().zip(o.mix).for_each(|(a, b)| *a += b);
    }

    fn mid(&self) -> V3 {
        mul(self.sum, 1.0 / self.area.max(1e-12))
    }

    fn flat(&self) -> bool {
        let (m, u) = (self.mix, self.top);
        let along = m[0] * u[0] * u[0] + m[1] * u[1] * u[1] + m[2] * u[2] * u[2] + 2.0 * (m[3] * u[0] * u[1] + m[4] * u[0] * u[2] + m[5] * u[1] * u[2]);
        along > 0.75 * self.area
    }

    fn power(&self) -> f32 {
        self.light[0] + self.light[1] + self.light[2]
    }
}

fn glow_of(m: &Mat, sc: &RScene, uv: V2) -> V3 {
    let tex = |t: Option<u32>| t.map_or([1.0; 3], |t| { let c = engine_core_trace::tex::sample(&*sc.sc.texs[t as usize], uv); [c[0], c[1], c[2]] });
    if m.emit_rgb.iter().any(|x| *x > 0.0) {
        let c = tex(m.emit_tex);
        [0, 1, 2].map(|k| m.emit_rgb[k] * c[k])
    } else if m.emit > 0.0 {
        let c = tex(m.base_tex);
        [0, 1, 2].map(|k| m.base[k] * c[k] * m.emit)
    } else {
        [0.0; 3]
    }
}

pub fn find(sc: &RScene, gain: f32, most: usize) -> Vec<Lantern> {
    let lit: Vec<bool> = sc.sc.mats.iter().map(|m| !m.hidden && (m.emit > 0.0 || m.emit_rgb.iter().any(|x| *x > 0.0))).collect();
    if gain <= 0.0 || !lit.iter().any(|x| *x) {
        return Vec::new();
    }
    let mut cells: HashMap<([i32; 3], u8), Pot> = HashMap::new();
    let mut take = |p: [V3; 3], uv: [V2; 3], mat: usize| {
        let mid = mul(add(add(p[0], p[1]), p[2]), 1.0 / 3.0);
        let e = glow_of(&sc.sc.mats[mat], sc, [(uv[0][0] + uv[1][0] + uv[2][0]) / 3.0, (uv[0][1] + uv[1][1] + uv[2][1]) / 3.0]);
        if e.iter().any(|x| *x > 0.0) {
            let n = cross(sub(p[1], p[0]), sub(p[2], p[0])).map(f32::abs);
            let way = if n[0] >= n[1] && n[0] >= n[2] { 0 } else if n[1] >= n[2] { 1 } else { 2 };
            cells.entry((mid.map(|x| fm::floorf(x / CELL) as i32), way)).or_default().add(&p, e);
        }
    };
    let s = &sc.soup;
    for k in (0..s.pos.len()).filter(|k| lit[s.mat[*k] as usize]) {
        take(s.pos[k], s.uv[k], s.mat[k] as usize);
    }
    for x in &sc.bvh.list {
        let p = &sc.bvh.protos[x.proto as usize].soup;
        for k in (0..p.pos.len()).filter(|k| lit[(x.mat + p.mat[*k]) as usize]) {
            take(p.pos[k].map(|q| x.xf.point(q)), p.uv[k], (x.mat + p.mat[k]) as usize);
        }
    }
    let mut pots: Vec<(([i32; 3], u8), Pot)> = cells.into_iter().collect();
    pots.sort_by(|a, b| b.1.power().total_cmp(&a.1.power()).then(a.0.cmp(&b.0)));
    let mut l: Vec<Pot> = pots.into_iter().map(|p| p.1).collect();
    let mut near = 0.05f32;
    loop {
        l = merge(l, near);
        if l.len() <= most {
            break;
        }
        near *= 1.35;
    }
    l.iter().map(|p| settle(p, sc, gain)).collect()
}

fn merge(l: Vec<Pot>, near: f32) -> Vec<Pot> {
    let key = |p: V3| p.map(|x| fm::floorf(x / near) as i32);
    let mut grid: HashMap<[i32; 3], Vec<usize>> = HashMap::new();
    let mut out: Vec<Pot> = Vec::new();
    let mut seat: Vec<V3> = Vec::new();
    for p in l {
        let (m, k) = (p.mid(), key(p.mid()));
        let mut best: Option<(f32, usize)> = None;
        for d in 0..27 {
            let q = [k[0] + d % 3 - 1, k[1] + d / 3 % 3 - 1, k[2] + d / 9 - 1];
            for &i in grid.get(&q).into_iter().flatten() {
                let far = dist(seat[i], m);
                if far < near && best.is_none_or(|b| far < b.0) {
                    best = Some((far, i));
                }
            }
        }
        match best {
            Some((_, i)) => out[i].join(&p),
            None => {
                grid.entry(k).or_default().push(out.len());
                seat.push(m);
                out.push(p);
            }
        }
    }
    out.sort_by(|a, b| b.power().total_cmp(&a.power()));
    out
}

fn settle(p: &Pot, sc: &RScene, gain: f32) -> Lantern {
    let (at, k) = (p.mid(), gain / fm::PIF);
    let open = |d: V3| sc.sc.cast(madd(at, d, 0.06), d, 0.0, 1.2, Kind::Solid).is_none();
    if p.flat() {
        let one = len(p.lean) > 0.6 * p.area;
        let (n, face) = (if one { norm(p.lean) } else { p.top }, if one { p.area } else { p.area * 0.5 });
        let size = fm::sqrtf(face / fm::PIF) * 0.7;
        let (a, b) = (open(n), open(mul(n, -1.0)));
        let to = if one || a || !b { n } else { mul(n, -1.0) };
        if one || a != b {
            return Lantern { at: madd(at, to, size + 0.03), rgb: mul(p.light, k * face / p.area), face: Some(to), size, seen: 1.0 };
        }
        return Lantern { at, rgb: mul(p.light, k * 0.25), face: None, size: size.min(0.3), seen: 1.0 };
    }
    let wide = len(sub(p.hi, p.lo)) * 0.5;
    if let Some(off) = strip(p, wide, &open) {
        return Lantern { at: madd(at, off, wide), rgb: mul(p.light, k * 0.25), face: None, size: wide * 0.9, seen: 1.0 };
    }
    let solid = fm::sqrtf((p.area / (4.19 * wide * wide).max(1e-9)).min(1.0));
    Lantern { at, rgb: mul(p.light, k * 0.25), face: None, size: (wide * 0.55 * solid).clamp(0.006, 0.6), seen: 1.0 }
}

fn strip(p: &Pot, wide: f32, open: &dyn Fn(V3) -> bool) -> Option<V3> {
    if p.area > 1.6 * wide * wide {
        return None;
    }
    let way = norm(sub(p.hi, p.lo));
    let u = norm(cross(way, if way[1].abs() < 0.7 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] }));
    let w = cross(way, u);
    let sum = (0..12).map(|i| i as f32 * fm::PIF / 6.0).map(|a| add(mul(u, fm::cosf(a)), mul(w, fm::sinf(a)))).filter(|d| open(*d)).fold([0.0; 3], add);
    (len(sum) > 0.5).then(|| norm(sum))
}

impl Lantern {
    pub fn lamp(&self) -> Lamp {
        let top = self.rgb[0].max(self.rgb[1]).max(self.rgb[2]);
        Lamp::Local { pos: self.at, rgb: self.rgb, range: fm::sqrtf(top / DIM).clamp(0.5, 80.0), radius: self.size, cone: if self.face.is_some() { -1.0 } else { 0.0 }, axis: self.face.unwrap_or([0.0, -1.0, 0.0]), shadow: true }
    }

    pub fn reach(&self, p: V3) -> V3 {
        let v = sub(p, self.at);
        let d2 = dot(v, v).max(self.size * self.size).max(0.01);
        let side = self.face.map_or(1.0, |n| (0.25 + 0.75 * dot(v, n) / fm::sqrtf(d2)).max(0.0));
        mul(self.rgb, side / d2)
    }
}

pub fn look_from(l: &mut [Lantern], sc: &RScene, eye: V3) {
    for (k, q) in l.iter_mut().enumerate() {
        let clear = (0..12).filter(|i| {
            let r = |n: i32| engine_core_trace::wnoise::ihash(k as i32, *i, n) * 2.0 - 1.0;
            let p = madd(q.at, [r(1), r(2), r(3)], q.size.max(0.12) * 1.6);
            let v = sub(p, eye);
            let far = len(v);
            sc.sc.cast(eye, mul(v, 1.0 / far.max(1e-6)), 0.01, far - q.size - 0.05, Kind::Shadow).is_none()
        }).count();
        q.seen = clear as f32 / 12.0;
    }
}

pub fn haze(f: &mut Frame, set: &Setup, l: &[Lantern], air: f32) {
    if air <= 0.0 || l.is_empty() {
        return;
    }
    let (w, h, cam) = (f.w, f.h, &set.cam);
    let aspect = w as f32 / h as f32;
    let add_on = engine_core_trace::par::rows(h, 0, &|y| (0..w).map(|x| {
        let i = (y * w + x) as usize;
        let (o, d) = cam.ray((x as f32 + 0.5) / w as f32 * 2.0 - 1.0, 1.0 - (y as f32 + 0.5) / h as f32 * 2.0, aspect);
        let far = if f.alpha[i] > 0.5 { f.depth[i] } else { 400.0 };
        let mut sum = [0f32; 3];
        for q in l.iter().filter(|q| q.seen > 0.0) {
            let v = sub(q.at, o);
            let t0 = dot(v, d);
            let away = (dot(v, v) - t0 * t0).max(0.0);
            let hh = fm::sqrtf(away + q.size * q.size * 0.3 + 0.002);
            let bulk = (q.rgb[0] + q.rgb[1] + q.rgb[2]) / hh;
            if bulk < 0.004 {
                continue;
            }
            let arc = fm::atanf((far - t0) / hh) + fm::atanf(t0 / hh);
            if arc <= 0.0 {
                continue;
            }
            let side = q.face.map_or(1.0, |n| { let p = madd(o, d, t0.clamp(0.0, far)); (0.35 + 0.65 * dot(norm_or(sub(p, q.at), n), n)).max(0.0) });
            sum = madd(sum, q.rgb, q.seen * arc / hh * side * fm::expf(-air * 0.6 * t0.max(0.0)));
        }
        mul(sum, air * 0.25)
    }).collect::<Vec<V3>>());
    f.rgb.iter_mut().zip(add_on.into_iter().flatten()).for_each(|(c, a)| *c = add(*c, a));
}
