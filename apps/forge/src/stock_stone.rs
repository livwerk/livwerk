use engine_core_base::fm;
use engine_core_mesh::noise::{Rng, hash3, perlin};
use engine_core_mesh::v::*;

pub struct Spec {
    pub seed: u32,
    pub size: V3,
    pub color: V3,
    pub cloud: V3,
    pub dye: V3,
    pub rust: V3,
    pub lie: V3,
    pub fan: f32,
    pub gap: f32,
    pub vein: f32,
    pub thread: f32,
    pub strands: u32,
    pub twigs: f32,
    pub hairs: f32,
    pub murk: f32,
    pub grit: f32,
    pub net: f32,
    pub shard: f32,
    pub mist: V3,
    pub fill: f32,
}

struct Band {
    c: V3,
    u: V3,
    v: V3,
    n: V3,
    half: [f32; 2],
    seed: u32,
    wide: f32,
    slip: V3,
}

struct Leaf {
    c: V3,
    u: V3,
    v: V3,
    n: V3,
    r: f32,
    half: f32,
    seed: u32,
    dim: f32,
    stop: Option<(usize, f32)>,
}

pub struct Stone {
    pub spec: Spec,
    bands: Vec<Band>,
    cells: Vec<Vec<Leaf>>,
    grid: [i32; 3],
    side: f32,
    ridge: [V3; 3],
}

const REACH: f32 = 0.16;

fn frame(n: V3) -> (V3, V3) {
    let u = norm_or(cross(if n[1].abs() > 0.9 { X } else { Y }, n), X);
    (u, cross(n, u))
}

fn lean(r: &mut Rng, n: V3, deg: f32) -> V3 {
    let (u, v) = frame(n);
    let (a, k) = (r.f32() * core::f32::consts::TAU, fm::tanf(rad(deg)) * fm::sqrtf(r.f32()));
    norm(madd(madd(n, u, fm::cosf(a) * k), v, fm::sinf(a) * k))
}

fn octave(a: f32, b: f32, size: f32, seed: u32) -> f32 {
    perlin([a / size, b / size, seed as f32 * 0.137 % 97.0 + 0.5], seed)
}

fn kinked(a: f32, b: f32, size: f32, seed: u32) -> f32 {
    1.0 - 2.4 * octave(a, b, size, seed).abs()
}

pub fn over(d: f32, half: f32, px: f32) -> f32 {
    let (lo, hi) = ((d - px * 0.5).max(-half), (d + px * 0.5).min(half));
    ((hi - lo) / px).clamp(0.0, 1.0)
}

impl Band {
    fn local(&self, q: V3) -> V3 {
        let r = sub(q, self.c);
        [dot(r, self.u), dot(r, self.v), dot(r, self.n)]
    }

    fn sheet(&self, a: f32, b: f32) -> f32 {
        let s = self.seed;
        0.105 * octave(a, b, 0.9, s) + 0.034 * octave(a, b, 0.27, s + 1) + 0.0105 * kinked(a, b, 0.085, s + 2) + 0.0032 * kinked(a, b, 0.024, s + 3) + 0.0009 * octave(a, b, 0.008, s + 4)
    }

    fn zone(&self, a: f32, b: f32) -> f32 {
        self.wide * (0.18 + 1.35 * (0.5 + 0.95 * octave(a, b, 0.33, self.seed + 9)).clamp(0.0, 1.2))
    }

    fn strand(&self, k: u32, a: f32, b: f32, zone: f32) -> f32 {
        let s = self.seed + 40 + k * 17;
        zone * (1.2 * octave(a, b, (self.wide * 3.6).max(0.13), s) + 0.45 * octave(a, b, (self.wide * 1.3).max(0.045), s + 1)) + 0.0021 * kinked(a, b, 0.019, s + 2) + 0.0006 * octave(a, b, 0.005, s + 3)
    }

    fn fade(&self, a: f32, b: f32) -> f32 {
        let e = ((a / self.half[0]).abs()).max((b / self.half[1]).abs());
        crate::tnoise::sm(1.0, 0.72, e + 0.18 * octave(a, b, 0.4, self.seed + 30))
    }
}

impl Stone {
    fn web(&self, q: V3, px: f32) -> (f32, f32) {
        let (s, big) = (self.spec.seed + 300, self.spec.shard * 0.001);
        let bend = |p: V3, size: f32, k: u32| [0, 1, 2].map(|i| p[i] + size * (0.26 * perlin(mul(p, 1.0 / size), k + i as u32) + 0.17 * perlin(mul(p, 3.1 / size), k + 7 + i as u32) + 0.09 * perlin(mul(p, 8.0 / size), k + 14 + i as u32)));
        let (mut ink, mut tone) = (0f32, 0f32);
        for (j, (size, deep, wide)) in [(big, 1.0, 0.010), (big * 0.36, 0.72, 0.016), (big * 0.13, 0.42, 0.03)].into_iter().enumerate() {
            let k = s + j as u32 * 50;
            let p = bend(q, size * 1.3, k);
            let c = engine_core_mesh::noise::cells(mul(p, 1.0 / size), k + 30);
            let live = crate::tnoise::sm(-0.12, 0.42, perlin(mul(q, 0.55 / size), k + 31) + 0.35 * perlin(mul(q, 1.9 / size), k + 32));
            let edge = (c.1 - c.0) * size * 0.5;
            let half = size * wide * (0.2 + 1.25 * live) * (0.35 + 1.1 * (0.5 + perlin(mul(q, 5.0 / size), k + 33)).clamp(0.0, 1.0));
            let line = (0.8 * over(edge, half, px.max(half * 1.8))).max(0.5 * fm::expf(-edge / (half * 3.4)));
            ink = ink.max(line * live * deep);
            tone += (c.2 - 0.5) * [0.8, 0.5, 0.25][j];
        }
        (ink, tone)
    }

    pub fn new(spec: Spec) -> Stone {
        let mut r = Rng::new(spec.seed as u64 ^ 0x5701);
        let lie = norm_or(spec.lie, Y);
        let far = len(spec.size) * 0.5;
        let mut bands = Vec::new();
        let mut at = -far - spec.gap * r.f32();
        while at < far {
            let n = lean(&mut r, lie, spec.fan);
            let (u0, v0) = frame(n);
            let t = r.f32() * core::f32::consts::TAU;
            let (u, v) = (add(mul(u0, fm::cosf(t)), mul(v0, fm::sinf(t))), sub(mul(v0, fm::cosf(t)), mul(u0, fm::sinf(t))));
            let along = [0, 1].map(|_| r.range(-0.35, 0.35) * far);
            let c = madd(madd(mul(lie, at), u, along[0]), v, along[1]);
            let main = r.f32();
            bands.push(Band { c, u, v, n, half: [far * r.range(0.45, 1.1), far * r.range(0.45, 1.1)], seed: r.u32() >> 8, wide: spec.vein * 0.001 * if main < 0.3 { r.range(1.0, 1.7) } else { r.range(0.12, 0.7) }, slip: mul(u, 0.02 * (r.f32() - 0.5)) });
            at += spec.gap * 0.001 * fm::expf(0.45 * (r.f32() + r.f32() - 1.0) * 2.0);
        }
        let side = 0.5;
        let grid = spec.size.map(|x| ((x / side).ceil() as i32 + 2).max(3));
        let mut cells: Vec<Vec<Leaf>> = (0..grid[0] * grid[1] * grid[2]).map(|_| Vec::new()).collect();
        let mut s = Stone { spec, bands, cells: Vec::new(), grid, side, ridge: { let (u, v) = frame(lie); [u, v, lie] } };
        let room = s.spec.size[0] * s.spec.size[1] * s.spec.size[2];
        for (many, r0, r1, half, wide, dim, tied) in [(s.spec.twigs, 0.1, 0.42, 0.5, 38.0, 1.0, 0.65), (s.spec.hairs, 0.14, 0.48, 0.16, 13.0, 0.42, 0.0)] {
            for _ in 0..(many * room) as usize {
                let rad = r.range(r0, r1) * r.range(0.6, 1.0);
                let half = half * 0.001 * s.spec.thread * fm::expf(1.1 * (r.f32() - 0.5) * 2.0);
                let (c, n, stop) = if r.f32() < tied && !s.bands.is_empty() {
                    let k = (r.u32() as usize) % s.bands.len();
                    let b = &s.bands[k];
                    let (x, y) = (r.range(-0.7, 0.7) * b.half[0], r.range(-0.7, 0.7) * b.half[1]);
                    let on = madd(madd(madd(b.c, b.u, x), b.v, y), b.n, b.sheet(x, y));
                    let (way, a) = (if r.f32() < 0.5 { 1.0 } else { -1.0 }, r.f32() * core::f32::consts::TAU);
                    let run = add(mul(b.u, fm::cosf(a)), mul(b.v, fm::sinf(a)));
                    let turn = rad_of(r.range(22.0, 62.0));
                    let go = norm(add(mul(run, fm::cosf(turn)), mul(b.n, way * fm::sinf(turn))));
                    let n = norm(sub(mul(b.n, fm::cosf(turn)), mul(run, way * fm::sinf(turn))));
                    (madd(on, go, rad * 0.7), n, Some((k, way)))
                } else {
                    let c = [0, 1, 2].map(|k| (r.f32() - 0.5) * s.spec.size[k]);
                    (c, lean(&mut r, lie, wide), None)
                };
                let (u, v) = frame(n);
                let i = [0, 1, 2].map(|k| (((c[k] + s.spec.size[k] * 0.5) / side).floor() as i32 + 1).clamp(0, grid[k] - 1));
                cells[(i[0] + grid[0] * (i[1] + grid[1] * i[2])) as usize].push(Leaf { c, u, v, n, r: rad, half, seed: r.u32() >> 8, dim: dim * r.range(0.45, 1.0), stop });
            }
        }
        s.cells = cells;
        s
    }

    pub fn at(&self, q: V3, face: V3, px: f32) -> (V3, f32) {
        let sp = &self.spec;
        let f = [dot(q, self.ridge[0]), dot(q, self.ridge[1]), dot(q, self.ridge[2])];
        let s = sp.seed;
        let slow = 0.6 * perlin([f[0] * 1.1, f[1] * 1.1, f[2] * 3.4], s) + 0.4 * perlin([f[0] * 3.1, f[1] * 3.1, f[2] * 10.0], s + 1);
        let wisp = perlin([f[0] * 7.0 + slow * 2.0, f[1] * 7.0, f[2] * 46.0 + slow * 5.0], s + 2) + 0.6 * perlin([f[0] * 17.0, f[1] * 17.0, f[2] * 120.0 + slow * 9.0], s + 3);
        let mut murk = (0.32 + 1.1 * slow + 0.3 * wisp).clamp(0.0, 1.0) * sp.murk;
        let (mut ink, mut hue, mut moved, mut soak, mut flood) = (0f32, 0f32, q, 0f32, 0f32);
        let mut gaps: [(usize, f32); 4] = [(usize::MAX, 0.0); 4];
        let mut found = 0;
        for (k, b) in self.bands.iter().enumerate() {
            let l = b.local(q);
            if l[2].abs() > REACH + b.wide * 2.0 || l[0].abs() > b.half[0] || l[1].abs() > b.half[1] {
                continue;
            }
            let (h, live) = (b.sheet(l[0], l[1]), b.fade(l[0], l[1]));
            let d = l[2] - h;
            if found < 4 {
                gaps[found] = (k, d);
                found += 1;
            }
            moved = madd(moved, b.slip, if d > 0.0 { live * 0.5 } else { -live * 0.5 });
            let zone = b.zone(l[0], l[1]) * live;
            soak = soak.max(live * fm::expf(-d.abs() / (0.012 + 1.6 * b.wide)) * (0.55 + 0.9 * octave(l[0], l[1], 0.11, b.seed + 60)).clamp(0.0, 1.0) * (b.wide / 0.012).min(1.0));
            if live < 0.01 || d.abs() > zone * 2.2 + 0.012 {
                continue;
            }
            let tilt = dot(face, b.n);
            let foot = (px * fm::sqrtf((1.0 - tilt * tilt).max(0.0))).max(px * 0.12);
            let e = 0.0012;
            let inside = crate::tnoise::sm(zone * 1.1, zone * 0.2, d.abs());
            murk = murk.max(inside * 0.5 * sp.murk.max(0.5));
            if sp.fill > 0.0 {
                let patch = 0.5 + 0.9 * perlin(mul(q, 15.0), b.seed + 71) + 0.8 * perlin(mul(q, 44.0), b.seed + 72) + 0.7 * perlin(mul(q, 120.0), b.seed + 73) + 0.5 * perlin(mul(q, 330.0), b.seed + 74);
                flood = flood.max(crate::tnoise::sm(zone * 0.8, zone * 0.1, d.abs()) * crate::tnoise::sm(0.35, 0.95, patch) * live);
            }
            for j in 0..sp.strands {
                let s = b.seed + 200 + j * 31;
                let swell = 0.4 + 1.75 * octave(l[0], l[1], 0.24, s) + 0.5 * octave(l[0], l[1], 0.055, s + 1);
                if swell <= 0.0 {
                    continue;
                }
                let line = |a: f32, c: f32| b.sheet(a, c) + b.strand(j, a, c, zone);
                let g = line(l[0], l[1]);
                if (l[2] - g).abs() > 0.02 {
                    continue;
                }
                let (ga, gb) = ((line(l[0] + e, l[1]) - g) / e, (line(l[0], l[1] + e) - g) / e);
                let gap = (l[2] - g) / fm::sqrtf(1.0 + ga * ga + gb * gb);
                let half = sp.thread * 0.001 * swell.powi(2) * live * if j == 0 { 1.25 } else { 0.8 } * (b.wide / 0.012).clamp(0.35, 1.3);
                let core = over(gap, half, foot);
                let halo = fm::expf(-(gap.abs() - half).max(0.0) / (0.0010 + half.min(0.0014) * 0.9)) * (0.12 + 0.5 * octave(l[0], l[1], 0.03, s + 3)).clamp(0.0, 0.3) * swell.min(1.0);
                let k = (core * (0.62 + 0.38 * swell.min(1.0))).max(halo * live);
                if k > ink {
                    (ink, hue) = (k, (0.5 + 0.9 * octave(l[0], l[1], 0.07, s + 2)).clamp(0.0, 1.0));
                }
            }
        }
        let i = [0, 1, 2].map(|k| ((moved[k] + sp.size[k] * 0.5) / self.side).floor() as i32 + 1);
        for z in (i[2] - 1).max(0)..=(i[2] + 1).min(self.grid[2] - 1) {
            for y in (i[1] - 1).max(0)..=(i[1] + 1).min(self.grid[1] - 1) {
                for x in (i[0] - 1).max(0)..=(i[0] + 1).min(self.grid[0] - 1) {
                    for l in &self.cells[(x + self.grid[0] * (y + self.grid[1] * z)) as usize] {
                        let r = sub(moved, l.c);
                        let d = dot(r, l.n);
                        if d.abs() > 0.05 * l.r + 0.02 {
                            continue;
                        }
                        let (a, b) = (dot(r, l.u), dot(r, l.v));
                        let out = fm::sqrtf(a * a + b * b) / l.r;
                        if out > 1.0 {
                            continue;
                        }
                        if let Some((k, way)) = l.stop && gaps[..found].iter().any(|g| g.0 == k && g.1 * way < 0.0) {
                            continue;
                        }
                        let sheet = |a: f32, b: f32| 0.055 * l.r * octave(a, b, l.r * 0.55, l.seed) + 0.009 * octave(a, b, 0.11, l.seed + 6) + 0.0035 * kinked(a, b, 0.05, l.seed + 1) + 0.0011 * kinked(a, b, 0.013, l.seed + 2);
                        let h = sheet(a, b);
                        if (d - h).abs() > 0.006 {
                            continue;
                        }
                        let e = 0.001;
                        let (ga, gb) = ((sheet(a + e, b) - h) / e, (sheet(a, b + e) - h) / e);
                        let gap = (d - h) / fm::sqrtf(1.0 + ga * ga + gb * gb);
                        let thin = (1.0 - out * out) * (0.45 + 1.2 * octave(a, b, 0.06, l.seed + 3)).clamp(0.0, 1.3);
                        let tilt = dot(face, l.n);
                        let foot = (px * fm::sqrtf((1.0 - tilt * tilt).max(0.0))).max(px * 0.12);
                        let half = l.half * thin;
                        let k = l.dim * (over(gap, half, foot) * 0.9).max(0.3 * thin * fm::expf(-gap.abs() / 0.0011));
                        if k > ink {
                            (ink, hue) = (k, (0.45 + octave(a, b, 0.09, l.seed + 4)).clamp(0.0, 1.0));
                        }
                    }
                }
            }
        }
        murk = (murk + 0.55 * soak * sp.murk.max(0.35)).min(1.0);
        let grit = 1.0 + sp.grit * (0.6 * perlin(mul(q, 260.0), s + 7) * (0.004 / px.max(0.004)) + 0.9 * perlin(mul(q, 75.0), s + 8) + 0.7 * perlin(mul(q, 21.0), s + 9));
        let mut c = mul(lerp(sp.color, sp.cloud, murk), grit);
        if sp.net > 0.0 {
            let (web, tone) = self.web(moved, px);
            c = mul(c, fm::expf(tone * 0.62 * sp.net));
            c = lerp(c, sp.mist, (web * sp.net * (1.0 - 0.5 * ink)).clamp(0.0, 0.92));
        }
        c = lerp(c, lerp(sp.dye, sp.mist, 0.75), (flood * sp.fill).clamp(0.0, 0.9));
        let fleck = (hash3((q[0] * 700.0) as i32, (q[1] * 700.0) as i32, (q[2] * 700.0) as i32, s) >> 24) as f32 / 255.0;
        c = lerp(c, mul(lerp(sp.dye, sp.rust, hue), 0.9 + 0.2 * fleck), (ink * 0.94).clamp(0.0, 1.0));
        (c.map(|x| x.clamp(0.0, 1.0)), ink)
    }
}

fn rad_of(d: f32) -> f32 {
    rad(d)
}
