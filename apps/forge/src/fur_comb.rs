use crate::fur::{Fur, KNOTS, Root};
use crate::grow::rnd;
use crate::ride::Ride;
use engine_core_base::fm;
use engine_core_mesh::v::*;
use engine_core_mesh::{Attr, Mesh};
use engine_core_trace::Coat;

#[derive(Clone, Copy, Debug)]
pub struct Level {
    pub count: usize,
    pub wide: f32,
    pub segs: u32,
}

pub type Curve = [V3; KNOTS];
const RUN: usize = 1024;
const SEEN: f32 = 0.4;

fn blend(segs: u32) -> Vec<([usize; 4], [f32; 4])> {
    (0..=segs).map(|j| {
        let q = j as f32 / segs as f32 * (KNOTS - 1) as f32;
        let i = (q as usize).min(KNOTS - 2);
        let (t, n) = (q - i as f32, KNOTS - 1);
        let (t2, t3) = (t * t, t * t * t);
        ([i.saturating_sub(1), i, i + 1, (i + 2).min(n)], [0.5 * (2.0 * t2 - t3 - t), 0.5 * (2.0 - 5.0 * t2 + 3.0 * t3), 0.5 * (t + 4.0 * t2 - 3.0 * t3), 0.5 * (t3 - t2)])
    }).collect()
}

struct Comb<'a> {
    f: &'a Fur,
    seats: Vec<Xf>,
    reins: Vec<Curve>,
    knots: Vec<([usize; 4], [f32; 4])>,
    wet: Vec<f32>,
}

pub fn many<T: Send>(n: usize, f: &(dyn Fn(usize) -> T + Sync)) -> Vec<T> {
    crate::par::rows_if(n > RUN, n.div_ceil(RUN) as u32, &|k| (k as usize * RUN..((k as usize + 1) * RUN).min(n)).map(f).collect::<Vec<T>>()).into_iter().flatten().collect()
}

impl Comb<'_> {
    fn base(&self, k: usize, out: &mut Vec<V3>) {
        let (f, r, seat) = (self.f, &self.f.roots[k], &self.seats[k]);
        let (w, wet) = (&f.want, self.wet[k]);
        let dry = 1.0 - wet;
        let lock = |i: u32| rnd(w.seed ^ 0xb7, r.clump * 4 + i);
        let short = 1.0 + wet * (1.3 - 1.0 * lock(0));
        let far = w.length * r.long * short;
        let whole = |j: usize| -> V3 {
            let (at, by) = &self.knots[j];
            (0..3).fold([0.0; 3], |s, g| {
                let c = &self.reins[r.guide[g] as usize];
                (0..4).fold(s, |s, i| madd(s, c[at[i]], by[i] * r.pull[g]))
            })
        };
        let n = self.knots.len() - 1;
        let end = mul(whole(n), r.long * short);
        let long = len(end).max(1e-9);
        let t = mul(end, 1.0 / long);
        let a = norm_or(madd(seat.x, t, -dot(seat.x, t)), seat.y);
        let b = cross(t, a);
        let q = |i: u32| rnd(w.seed ^ 0x3d1, k as u32 * 8 + i);
        let stray = if q(0) > 0.96 { 1.9 } else { 1.0 };
        let (turn, off) = (2.0 * fm::PIF * q(1), w.fluff * (1.0 - 0.9 * wet) * 0.75 * fm::sqrtf(q(2)) * stray);
        let (way, astray) = (2.0 * fm::PIF * lock(1), 0.5 * wet * lock(2));
        let to = add(mul(a, off * fm::cosf(turn) + astray * fm::cosf(way)), mul(b, off * fm::sinf(turn) + astray * fm::sinf(way)));
        let (fa, fb) = (2.0 * fm::PIF * q(3), 2.0 * fm::PIF * q(4));
        let fuzz = far * w.frizz * (0.3 + 0.7 * dry) * 0.09;
        let spin = 2.0 * fm::PIF * (rnd(w.seed ^ 0x7c, r.clump) + 0.16 * (q(5) - 0.5));
        let (ring, turns) = (far * w.curl * 0.16, 2.0 * fm::PIF * (0.5 + 2.2 * w.curl) * (0.85 + 0.3 * q(6)));
        let last = madd(end, to, long);
        let fit = long / len(last).max(1e-9);
        for j in 0..=n {
            let s = j as f32 / n as f32;
            let mut p = mul(madd(mul(whole(j), r.long * short), to, long * s * (0.55 + 0.45 * s)), 1.0 + (fit - 1.0) * s);
            if fuzz > 0.0 {
                let k = fuzz * fm::sqrtf(s);
                p = madd(madd(p, a, k * (fm::sinf(7.5 * s + fa) - fm::sinf(fa) * (1.0 - s))), b, k * (fm::sinf(9.1 * s + fb) - fm::sinf(fb) * (1.0 - s)));
            }
            if ring > 0.0 {
                let (k, x) = (ring * (2.5 * s).min(1.0), turns * s + spin);
                p = madd(madd(p, a, k * (fm::cosf(x) - fm::cosf(spin))), b, k * (fm::sinf(x) - fm::sinf(spin)));
            }
            let (high, least) = (dot(p, seat.z), far * (0.07 - 0.045 * wet) * s);
            if high < least {
                p = madd(p, seat.z, least - high);
            }
            out.push(add(seat.t, madd(p, seat.z, -0.015 * far * (1.0 - s))));
        }
    }

    fn gather(&self, p: &mut [V3], k: &Root, to: (&[V3], &Root), dry: (f32, f32), wet: (f32, f32)) {
        let n = p.len() - 1;
        let ratio = (k.long / to.1.long.max(1e-3)).clamp(0.2, 1.6);
        for (j, p) in p.iter_mut().enumerate() {
            let s = j as f32 / n as f32;
            let q = (s * ratio * n as f32).min(n as f32 * 1.4);
            let i = (q as usize).min(n - 1);
            let c = madd(to.0[i], sub(to.0[i + 1], to.0[i]), q - i as f32);
            *p = lerp(*p, c, (dry.0 * fm::powf(s, dry.1)).max(wet.0 * fm::powf(s, wet.1)));
        }
    }
}

impl Fur {
    pub fn level(&self, px: f32) -> Level {
        let w = &self.want;
        let wide = (SEEN * px / w.width).clamp(1.0, 40.0);
        let reach = w.length / px.max(1e-9);
        let bend = 1.0 + 1.2 * w.curl + 0.4 * w.frizz;
        Level { count: ((self.roots.len() as f32 / wide) as usize).max(64).min(self.roots.len()), wide, segs: ((reach / 14.0 * bend) as u32).clamp(4, 12) }
    }

    pub fn drift(&self, seat: &Xf, i: usize, wet: f32) -> Curve {
        let (w, g) = (&self.want, &self.guides[i]);
        let much = fm::sqrtf(g.comb[0] * g.comb[0] + g.comb[1] * g.comb[1]).min(1.0);
        let side = if much > 1e-4 { add(mul(seat.x, g.comb[0] / much), mul(seat.y, g.comb[1] / much)) } else { seat.x };
        let (step, droop) = (w.length / (KNOTS - 1) as f32, w.droop + 0.8 * wet);
        let chance = |j: u32| rnd(w.seed ^ 0xc5, i as u32 * 2 + j);
        let fall = madd([0.0, -1.0, 0.0], seat.z, seat.z[1]);
        let flow = norm_or(madd(madd(fall, side, 0.45 * much), cross(seat.z, side), 0.7 * (chance(0) - 0.5)), side);
        let flat = if chance(1) > 0.9 { 0.8 } else { 1.32 };
        let mut out = [[0f32; 3]; KNOTS];
        for k in 1..KNOTS {
            let s = (k as f32 - 0.5) / (KNOTS - 1) as f32;
            let a = w.lean * much * (0.45 + 0.75 * s) * 1.45;
            let dry = add(mul(seat.z, fm::cosf(a)), mul(side, fm::sinf(a)));
            let a = flat * (0.72 + 0.4 * s);
            let d = lerp(dry, add(mul(seat.z, fm::cosf(a)), mul(flow, fm::sinf(a))), wet);
            out[k] = madd(out[k - 1], norm_or(madd(d, [0.0, -1.0, 0.0], droop * s), seat.z), step);
        }
        out
    }

    pub fn damp(&self, r: &Ride, i: usize, base: f32, soak: &[f32]) -> f32 {
        if soak.is_empty() {
            return base;
        }
        let a = &r.list[i];
        let own: f32 = self.rest.tri(a.tri as usize).into_iter().zip(a.w).map(|(v, k)| soak.get(v).copied().unwrap_or(0.0) * k).sum();
        base.max(own.clamp(0.0, 1.0))
    }

    pub fn coat(&self, pos: &[V3], t: f32, lv: &Level, (mat, obj): (u32, u32), soak: &[f32]) -> Coat {
        let (n, base) = (lv.segs as usize + 1, self.want.wet_at(t).clamp(0.0, 1.0));
        let nrm = self.ride.normals(pos);
        let holds = self.reins.at(pos, &nrm);
        let reins = match &self.sway {
            Some(s) => s.at(t, &holds),
            None => many(holds.len(), &|i| self.drift(&holds[i], i, self.damp(&self.reins, i, base, soak))),
        };
        let need = lv.count.max(self.clumps);
        let c = Comb { f: self, seats: many(need, &|i| self.ride.seat(&self.ride.list[i], pos, &nrm)), reins, knots: blend(lv.segs), wet: many(need, &|i| self.damp(&self.ride, i, base, soak)) };
        let w = &self.want;
        let heads: Vec<V3> = many(self.herds, &|k| { let mut l = Vec::with_capacity(n); c.base(k, &mut l); l }).concat();
        let lead: Vec<V3> = many(self.clumps, &|k| {
            let mut l = Vec::with_capacity(n);
            c.base(k, &mut l);
            let (h, wet) = (self.roots[k].herd as usize, c.wet[k]);
            c.gather(&mut l, &self.roots[k], (&heads[h * n..(h + 1) * n], &self.roots[h]), (0.25 * w.clump * (1.0 - wet), 1.3), (if rnd(w.seed ^ 0xd1, k as u32) > 0.3 { 0.95 } else { 0.6 } * wet, 2.0 - 1.5 * wet));
            l
        }).concat();
        let half = 0.5 * w.width * lv.wide;
        let thin: Vec<f32> = (0..n).map(|j| w.taper * fm::powf(j as f32 / (n - 1) as f32, 1.6)).collect();
        let pts = crate::par::rows_if(lv.count > RUN, lv.count.div_ceil(RUN) as u32, &|q| {
            let (mut l, mut out) = (Vec::with_capacity(n), Vec::with_capacity(RUN * n));
            for k in q as usize * RUN..((q as usize + 1) * RUN).min(lv.count) {
                l.clear();
                c.base(k, &mut l);
                let r = &self.roots[k];
                let (h, wet) = (r.clump as usize, c.wet[k]);
                let own = (w.clump * (0.45 + 1.1 * rnd(w.seed ^ 0xa3, r.clump))).min(0.97);
                let free = if rnd(w.seed ^ 0xa4, k as u32) > 0.95 { 0.15 } else { 1.0 };
                c.gather(&mut l, r, (&lead[h * n..(h + 1) * n], &self.roots[h]), (own * free, 1.15), (0.88 * (wet * 2.2).min(1.0) * (free + (1.0 - free) * wet), 2.6 - 2.25 * wet));
                out.extend(l.iter().zip(&thin).map(|(p, s)| [p[0], p[1], p[2], half * (1.4 / (r.long * r.long)).min(1.0) * (1.0 - s * (1.0 - 0.7 * wet))]));
            }
            out
        }).concat();
        let tint = self.roots[..lv.count].iter().zip(&c.wet).map(|(r, w)| { let [a, b] = r.tint; [[a[0], a[1], a[2], 0], [b[0], b[1], b[2], (w * 255.0) as u8]] }).collect();
        Coat { segs: lv.segs, pts, tint, mat, obj, feel: w.feel }
    }
}

pub fn ribbons(c: &Coat, mat: &str) -> Mesh {
    let mut m = Mesh::new();
    let (mi, n) = (m.mat(mat), c.segs as usize + 1);
    let mut dirs: Vec<[f32; 4]> = Vec::with_capacity(c.pts.len() * 2);
    for s in 0..c.strands() {
        let base = m.nv() as u32;
        for i in 0..n {
            let q = c.corners(s, i);
            let (t, side) = (c.along(s, i), norm_or(sub(q[1], q[0]), X));
            let up = i as f32 / c.segs as f32;
            let col = c.tone(s, up).map(|x| (x.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
            for (k, u) in [0.0, 1.0].into_iter().enumerate() {
                m.push(q[k], cross(side, t), [u, up], [col[0], col[1], col[2], 255]);
                dirs.push([t[0], t[1], t[2], 0.0]);
            }
        }
        for i in 0..c.segs {
            let a = base + i * 2;
            m.push_tri(a, a + 1, a + 3, mi);
            m.push_tri(a, a + 3, a + 2, mi);
        }
    }
    m.attrs.push(Attr { name: "_DIR".into(), dim: 3, dir: true, vals: dirs });
    m
}
