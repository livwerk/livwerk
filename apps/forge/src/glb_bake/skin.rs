use crate::stage::Mat;
use crate::tnoise::sm;
use engine_core_base::fm;
use engine_core_mesh::v::*;

#[inline]
fn ihash(a: i32, b: i32, c: i32) -> f32 {
    let mut h = (a as u32).wrapping_mul(0x8da6_b343).wrapping_add((b as u32).wrapping_mul(0xd816_3841)).wrapping_add((c as u32).wrapping_mul(0xcb1a_b31f));
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    (h >> 8) as f32 / 16_777_216.0
}

fn lattice(p: V3, round: [i32; 3]) -> f32 {
    let c = p.map(fm::floorf);
    let u = [0, 1, 2].map(|k| { let f = p[k] - c[k]; f * f * f * (f * (f * 6.0 - 15.0) + 10.0) });
    let at = |k: usize, d: i32| { let i = c[k] as i32 + d; if round[k] > 0 { i.rem_euclid(round[k]) } else { i } };
    let (x, y, z) = ([at(0, 0), at(0, 1)], [at(1, 0), at(1, 1)], [at(2, 0), at(2, 1)]);
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let row = |j: usize, k: usize| mix(ihash(x[0], y[j], z[k]), ihash(x[1], y[j], z[k]), u[0]);
    mix(mix(row(0, 0), row(1, 0), u[1]), mix(row(0, 1), row(1, 1), u[1]), u[2])
}

fn near(px: f32, freq: f32) -> f32 {
    (1.5 - px * freq).clamp(0.0, 1.0)
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[derive(Clone, Copy)]
pub struct Field(pub f32);

impl Field {
    fn stretched(self, p: V3, f: V3, o: V3) -> f32 {
        let (mut q, mut round) = ([p[0] * f[0] + o[0], p[1] * f[1] + o[1], p[2] * f[2] + o[2]], [0; 3]);
        if self.0 > 0.0 {
            for k in 0..2 {
                let n = fm::roundf(f[k] * self.0).max(1.0);
                (q[k], round[k]) = (p[k] * n / self.0 + o[k], n as i32);
            }
        }
        lattice(q, round)
    }

    fn at(self, p: V3, f: f32, o: f32) -> f32 {
        self.stretched(p, [f; 3], [o; 3])
    }

    fn grain(self, p: V3, f: f32, px: f32) -> f32 {
        mix(0.5, self.at(p, f, 0.0), near(px, f))
    }

    fn lines(self, q: f32, l: f32, px: f32, fine: f32, run: f32) -> f32 {
        let lod = fm::logf((px * fine * 1.6).max(1.0)) * 1.442_695;
        let k = fm::floorf(lod);
        let f = fine / (1u32 << (k as u32).min(30)) as f32;
        let a = self.stretched([q, l, 0.0], [f, run, 0.0], [0.0, 0.0, 1.0 + k * 7.0]);
        let b = self.stretched([q, l, 0.0], [f * 0.5, run, 0.0], [0.0, 0.0, 8.0 + k * 7.0]);
        mix(a, b, lod - k) - 0.5
    }

    fn scratch(self, p: V3, px: f32) -> f32 {
        let bend = [0.0, 5.0, 9.0].map(|o| self.at(p, 23.0, o) * 8.8);
        let line = 1.0 - sm(0.0, 0.035, (self.stretched(p, [260.0, 95.0, 210.0], bend) - 0.5).abs());
        0.45 * line * sm(0.6, 0.78, self.at(p, 61.0, 3.0)) * near(px, 700.0)
    }
}

pub struct Spot {
    pub p: V3,
    pub n: V3,
    pub uv: V2,
    pub px: f32,
}

pub struct Skin {
    pub base: V3,
    pub rough: f32,
    pub metal: f32,
    pub high: f32,
    pub lean: f32,
}

fn cells(p: V3, share: f32) -> [f32; 2] {
    let c = p.map(|x| fm::floorf(x) as i32);
    let mut best = [9.0, 0.5];
    for i in 0..27 {
        let q = [c[0] + i % 3 - 1, c[1] + i / 3 % 3 - 1, c[2] + i / 9 - 1];
        if ihash(q[0], q[1].wrapping_mul(5) + 3, q[2]) > share {
            continue;
        }
        let b = ihash(q[1], q[2].wrapping_mul(7) + 1, q[0]);
        let at = [b, ihash(q[2], q[0], q[1].wrapping_mul(3) + 4), ihash(q[0].wrapping_mul(9) + 2, q[2], q[1])];
        let d = len([0, 1, 2].map(|k| p[k] - q[k] as f32 - 0.2 - 0.6 * at[k]));
        if d < best[0] {
            best = [d, b];
        }
    }
    best
}

pub struct Ware {
    pub kind: u8,
    tint: V3,
    rough: f32,
    tool: V3,
    line: f32,
    other: V3,
    old: f32,
    pore: V3,
    fibre: f32,
}

impl Ware {
    pub fn of(m: &Mat) -> Ware {
        let three = |k: &str| { let v = m.params.get(k); [0, 1, 2].map(|i| v.and_then(|v| v.get(i)).copied().unwrap_or(0.0)) };
        Ware { kind: three("stock.on")[0] as u8, tint: [m.base[0], m.base[1], m.base[2]], rough: m.num("surf.rough"), tool: three("stock.tool"), line: three("stock.line")[0], other: three("stock.oxide"), old: three("stock.tarnish")[0], pore: three("stock.pore"), fibre: three("stock.fibre")[0] }
    }

    pub fn tiles(&self) -> bool {
        self.kind == 3 && self.old <= 0.0
    }

    pub fn finest(&self) -> f32 {
        match self.kind {
            4 => (self.pore[1] * 0.35).clamp(0.00025, 0.001),
            5 => (self.line * 0.08).clamp(0.00025, 0.001),
            _ => 0.0005,
        }
    }

    pub fn at(&self, f: Field, s: &Spot) -> Skin {
        match self.kind {
            4 => self.rind(s),
            5 => self.crumb(s),
            _ => self.metal(f, s),
        }
    }

    fn metal(&self, f: Field, s: &Spot) -> Skin {
        let (p, px, [turned, feed, brush], fine) = (s.p, s.px, self.tool, 1.0 / self.line.max(1e-5));
        let (q, l) = (s.uv[0], s.uv[1] + 0.004 * f.at(p, 60.0, 0.0));
        let (hair, deep) = (f.lines(q, l, px, fine, 26.0), f.lines(q + 0.7, l, px, 0.22 * fine, 9.0));
        let turn = 1.0 / feed.max(1e-5);
        let ring = f.lines(q, 0.0, px, turn, 0.0) * 0.6 + f.lines(q + 0.3, 0.0, px, 0.14 * turn, 0.0) * 0.7;
        let haze = f.at(p, 27.0, 0.0) * 0.55 + f.at(p, 71.0, 2.0) * 0.3 + f.grain(p, 190.0, px) * 0.15;
        let mark = f.scratch(p, px);
        let mut out = Skin {
            base: mul(self.tint, (0.97 + 0.06 * haze) * (1.0 + 0.1 * brush * (hair + deep) + 0.05 * turned * ring)),
            rough: (self.rough * (0.9 + 0.22 * haze) + 0.03 * mark + 0.03 * brush * deep).clamp(0.035, 1.0),
            metal: 1.0,
            high: f.at(p, 38.0, 0.0) * 0.000_03,
            lean: brush * (hair * 0.085 + deep * 0.035) + turned * ring * 0.035,
        };
        if self.old > 0.0 {
            let old = self.old;
            let stain = f.at(p, 11.0, 2.0) * 0.5 + f.at(p, 29.0, 0.0) * 0.28 + f.at(p, 83.0, 5.0) * 0.15 + f.grain(p, 260.0, px) * 0.07;
            let film = (old * (0.25 + 0.75 * sm(0.36, 0.62, stain))).clamp(0.0, 1.0);
            let spot = old * sm(0.66, 0.74, f.at(p, 210.0, 0.0) * 0.6 + f.at(p, 57.0, 9.0) * 0.4) * near(px, 210.0);
            let crust = sm(0.62, 1.0, film + spot * 0.6);
            out.base = [0.86, 0.66, 0.5].iter().enumerate().fold([0.0; 3], |mut c, (k, w)| { c[k] = out.base[k] * mix(1.0, *w, film); c });
            out.base = lerp(out.base, self.other, crust * 0.85);
            out.metal = 1.0 - 0.7 * crust;
            out.rough = (out.rough + 0.1 * film * old + 0.32 * crust).clamp(0.035, 1.0);
        }
        out
    }

    fn rind(&self, s: &Spot) -> Skin {
        let ([ripe, streak, frost], [tone, size, pit], px) = (self.tool, self.pore, s.px);
        let n = |p: V3, f: f32, o: f32| Field(0.0).at(p, f, o);
        let nth = fm::floorf(s.uv[0]);
        let v = ((s.uv[0] - nth - 0.01) / 0.98).clamp(0.0, 1.0);
        let sun = (s.uv[1] * 2.0 - 1.0).clamp(-1.0, 1.0);
        let side = fm::sqrtf((1.0 - sun * sun).max(0.0));
        let (own, many) = (ihash(nth as i32, 7, 3) - 0.5, (nth >= 0.5) as u8 as f32);
        let q = madd(s.p, [0.37, 0.11, 0.23], nth);
        let broad = n(q, 38.0, 0.0) * 0.62 + n(q, 96.0, 4.0) * 0.38;
        let round = |f: f32, o: V3| lattice([sun * f + o[0], side * f + o[1], o[2]], [0; 3]);
        let run = round(5.5, [nth, 0.0, v * 1.5]) * 0.5 + round(17.0, [4.0, nth, v * 2.4]) * 0.3 + round(44.0, [9.0, nth, v * 4.0]) * 0.2;
        let t = ripe + 0.26 * sun * fm::sinf(3.1416 * v) + 0.6 * (broad - 0.5) + 1.7 * streak * (run - 0.5) + 0.5 * own * many - 0.24 * sm(0.87, 1.0, v);
        let warm = lerp([1.0; 3], [0.94, 0.76, 0.66], sm(0.85, 1.4, t));
        let light = (0.93 + 0.14 * n(q, 61.0, 8.0)) * (1.0 + 0.5 * many * (ihash(nth as i32, 13, 9) - 0.5));
        let mut base = lerp(self.other, self.tint, sm(0.1, 0.8, t));
        base = [0, 1, 2].map(|k| base[k] * warm[k] * light);
        let freq = 0.8 / size.max(1e-5);
        let shown = (1.7 - px * freq * 1.4).clamp(0.0, 1.0);
        let [d, who] = if shown > 0.0 && self.fibre > 0.0 { cells(mul(q, freq), self.fibre) } else { [9.0, 0.5] };
        let spot = sm(0.62, 0.06, d) * (0.6 + 0.8 * who);
        let dots = mix(0.22 * self.fibre, spot, shown);
        base = if tone > 0.0 { lerp(base, [0.62, 0.55, 0.32], tone * dots) } else { [0, 1, 2].map(|k| base[k] * (1.0 + tone * dots * [0.45, 0.8, 1.0][k])) };
        let fibre = mix(0.5, round(95.0, [2.0, nth, v * 5.0]), (1.6 - px * 2600.0).clamp(0.0, 1.0));
        let high = pit * shown * (1.3 * n(q, freq * 0.36, 0.0) - spot) + 0.000_14 * streak * (fibre + 1.4 * run) + 0.000_22 * n(q, 52.0, 0.0);
        let worn = self.old;
        let warp = add(q, [0.0, 5.0, 9.0].map(|o| 0.006 * n(q, 90.0, o)));
        let tatter = n(warp, 62.0, 9.0) * 0.46 + n(warp, 190.0, 0.0) * 0.3 + n(warp, 560.0, 0.0) * 0.24;
        let bar = mix(0.78, 0.5, worn) - 0.12 * worn * sm(0.3, 0.0, v.min(1.0 - v));
        let scuff = sm(bar, bar + 0.07, tatter);
        base = lerp(base, [0.27, 0.15, 0.045], scuff * (0.4 + 0.4 * worn));
        let mut rough = (self.rough * (0.84 + 0.32 * broad) + 0.25 * scuff).clamp(0.05, 1.0);
        if frost > 0.0 {
            let rub = sm(0.52, 0.66, n(q, 74.0, 5.0) * 0.65 + n(q, 210.0, 0.0) * 0.35);
            let dust = frost * (0.35 + 0.65 * sm(0.25, 0.7, n(q, 130.0, 3.0) * 0.6 + n(q, 420.0, 0.0) * 0.4)) * (1.0 - 0.85 * rub) * (0.75 + 0.5 * own);
            base = lerp(base, [0.42, 0.44, 0.56], 0.42 * dust);
            rough = (rough + 0.42 * dust).clamp(0.05, 1.0);
        }
        Skin { base, rough, metal: 0.0, high, lean: 0.0 }
    }

    fn crumb(&self, s: &Spot) -> Skin {
        let ([bake, flour, holes], p, size) = (self.tool, s.p, self.line.max(5e-4));
        let n = |f: f32, o: f32| Field(0.0).at(p, f, o);
        let broad = n(45.0, 0.0) * 0.6 + n(120.0, 4.0) * 0.4;
        if s.uv[0] < -0.001 {
            let t = bake + 1.3 * (s.uv[1] - 0.5) + 0.35 * (broad - 0.5);
            let blister = sm(0.52, 0.78, n(260.0, 2.0) * 0.6 + n(610.0, 7.0) * 0.4);
            let mut base = lerp(lerp(self.tint, self.other, 0.35), self.other, sm(0.0, 0.55, t));
            base = mul(lerp(base, mul(self.other, 0.38), sm(0.6, 1.25, t)), 0.9 + 0.2 * n(330.0, 1.0));
            let soft = add(p, [0.0, 5.0, 9.0].map(|o| 0.005 * (n(190.0, o) + 0.4 * n(700.0, o))));
            let f = |w: f32, o: f32| Field(0.0).at(soft, w, o);
            let cloud = sm(0.38, 0.72, f(60.0, 9.0) * 0.55 + f(190.0, 3.0) * 0.45 + 0.14 * s.n[1]);
            let speck = sm(0.42, 0.68, f(950.0, 6.0) * 0.55 + n(2100.0, 3.0) * 0.45);
            let dust = (flour * cloud * (0.3 + 0.7 * speck)).clamp(0.0, 1.0);
            let soft_mix = |a: f32, b: f32| { let m = mix(fm::sqrtf(a.max(0.0)), fm::sqrtf(b), 0.8 * dust); m * m };
            base = [soft_mix(base[0], 0.78), soft_mix(base[1], 0.66), soft_mix(base[2], 0.45)];
            let rough = (self.rough - 0.12 * sm(0.5, 1.1, t) + 0.2 * dust).clamp(0.2, 1.0);
            return Skin { base, rough, metal: 0.0, high: 0.000_35 * blister + 0.0006 * n(140.0, 5.0), lean: 0.0 };
        }
        let warp = add(p, [0.0, 5.0, 9.0].map(|o| size * 0.5 * n(0.45 / size, o)));
        let hole = |wide: f32, share: f32| {
            if share <= 0.0 || s.px > wide * 0.6 {
                return 0.0;
            }
            let [d, who] = cells(mul(warp, 1.0 / wide), share);
            let r = 0.2 + 0.28 * who;
            sm(r, r * 0.55, d)
        };
        let big = hole(size * 1.5, holes);
        let small = hole(size * 0.5, 0.25 + 0.5 * self.fibre) * 0.7;
        let tiny = hole(size * 0.2, 0.6 * self.fibre) * 0.45;
        let open = big.max(small).max(tiny);
        let mut base = mul(self.tint, 0.93 + 0.14 * broad);
        base = [0, 1, 2].map(|k| base[k] * (1.0 - open * [0.42, 0.5, 0.58][k]));
        base = lerp(base, self.other, 0.75 * fm::expf(-s.uv[0].max(0.0) / 0.0016));
        if self.old > 0.0 {
            let way = (n(38.0, 3.0) * 0.6 + n(95.0, 6.0) * 0.4 - 0.5).abs();
            base = lerp(base, self.pore, self.old * sm(0.045, 0.008, way) * sm(0.3, 0.6, n(21.0, 8.0)));
        }
        let high = -size * (0.3 * big + 0.12 * small + 0.04 * tiny) + 0.000_12 * n(900.0, 0.0) * near(s.px, 900.0);
        Skin { base, rough: (self.rough + 0.06 * open).clamp(0.1, 1.0), metal: 0.0, high, lean: 0.0 }
    }
}
