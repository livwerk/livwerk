use engine_core_base::fm;
use engine_core_mesh::noise::{Rng, hash3, perlin};
use engine_core_mesh::v::*;

pub struct Spec {
    pub seed: u32,
    pub size: V3,
    pub color: V3,
    pub mud: V3,
    pub pale: V3,
    pub lie: V3,
    pub band: f32,
    pub contrast: f32,
    pub wave: f32,
    pub pore: f32,
    pub holes: f32,
    pub fill: f32,
    pub grit: f32,
}

pub struct Bed {
    pub spec: Spec,
    axes: [V3; 3],
    sums: [Vec<f32>; 3],
    open: Vec<f32>,
    low: f32,
}

const FINE: f32 = 0.0005;

fn strata(r: &mut Rng, n: usize, band: f32) -> (Vec<f32>, Vec<f32>) {
    let normal = |r: &mut Rng| (0..6).map(|_| r.f32()).sum::<f32>() - 3.0;
    let (mut tone, mut open) = (vec![0f32; n], vec![0f32; n]);
    let (mut slow, mut was, mut i) = (0f32, 0f32, 0usize);
    while i < n {
        let thick = band * 0.001 * fm::expf(0.95 * normal(r));
        let many = ((thick / FINE) as usize).clamp(1, n - i);
        slow = slow * 0.86 + 0.5 * normal(r);
        let now = 0.55 * slow + 0.62 * normal(r) + if r.f32() < 0.07 { 1.5 } else { 0.0 };
        let holes = if r.f32() < 0.3 { r.range(1.2, 3.2) } else { 0.1 * r.f32() };
        let ease = (r.range(0.7, 1.0) * many as f32).max(1.0);
        for k in 0..many {
            let t = crate::tnoise::sm(0.0, 1.0, (k as f32 + 0.5) / ease);
            tone[i + k] = was + (now - was) * t;
            open[i + k] = holes;
        }
        was = now;
        i += many;
    }
    (tone, open)
}

impl Bed {
    pub fn new(spec: Spec) -> Bed {
        let mut r = Rng::new(spec.seed as u64 ^ 0xbed);
        let n = norm_or(spec.lie, Y);
        let u = norm_or(sub(X, mul(n, dot(X, n))), Z);
        let far = len(spec.size) * 0.5 + 0.2;
        let many = (2.0 * far / FINE) as usize;
        let (a, open) = strata(&mut r, many, spec.band);
        let (b, _) = strata(&mut r, many, spec.band * 0.62);
        let (thin, _) = strata(&mut r, many, spec.band * 0.16);
        let total = |v: Vec<f32>| { let mut s = 0f32; let mut out = Vec::with_capacity(v.len() + 1); out.push(0.0); v.chunks(1).for_each(|x| { s += x[0] * FINE; out.push(s) }); out };
        Bed { axes: [u, cross(n, u), n], sums: [total(a), total(b), total(thin)], open, low: -far, spec }
    }

    fn tone(&self, k: usize, s: f32, px: f32) -> f32 {
        let (l, half) = (&self.sums[k], px.max(FINE) * 0.5);
        let read = |x: f32| { let q = ((x - self.low) / FINE).clamp(0.0, (l.len() - 2) as f32); let i = q as usize; l[i] + (l[i + 1] - l[i]) * (q - i as f32) };
        (read(s + half) - read(s - half)) / (half * 2.0)
    }

    pub fn at(&self, q: V3, face: V3, px: f32) -> (V3, f32, f32) {
        let sp = &self.spec;
        let p = self.axes.map(|a| dot(q, a));
        let (s, w) = (sp.seed, sp.wave * 0.001);
        let sway = |p: V3| w * (1.5 * perlin([p[0] * 0.55, p[1] * 0.55, p[2] * 1.1], s) + 0.55 * perlin([p[0] * 2.3, p[1] * 2.3, p[2] * 5.0], s + 1) + 0.16 * perlin([p[0] * 9.0, p[1] * 9.0, p[2] * 26.0], s + 2) + 0.05 * perlin([p[0] * 34.0, p[1] * 34.0, p[2] * 90.0], s + 3));
        let h = p[2] + sway(p);
        let steep = fm::sqrtf((1.0 - dot(face, self.axes[2]).powi(2)).max(0.0));
        let foot = px * steep.max(0.05);
        let k = crate::tnoise::sm(-0.28, 0.3, perlin([p[0] * 0.9, p[1] * 0.9, p[2] * 7.0], s + 4) + 0.4 * perlin([p[0] * 3.2, p[1] * 3.2, p[2] * 21.0], s + 5));
        let live = 0.55 + 0.9 * perlin([p[0] * 1.6, p[1] * 1.6, p[2] * 11.0], s + 6);
        let layer = (self.tone(0, h, foot) * (1.0 - k) + self.tone(1, h, foot) * k) * live.clamp(0.1, 1.2) + 0.22 * self.tone(2, h, foot) * (0.3 + 1.3 * perlin([p[0] * 1.3, p[1] * 1.3, p[2] * 16.0], s + 7)).clamp(0.0, 1.3);
        let flat = |x: f32, z: f32, k: u32| perlin([p[0] * x, p[1] * x, h * z], s + k);
        let soft = 0.42 * flat(2.6, 13.0, 10) + 0.3 * flat(8.0, 36.0, 11) + 0.16 * flat(26.0, 95.0, 12) * (0.004 / px.max(0.004)) + 0.2 * perlin(mul(q, 3.0), s + 13);
        let speck = perlin(mul(q, 420.0), s + 14) * (0.0012 / px.max(0.0012)) + 0.7 * perlin(mul(q, 150.0), s + 15) * (0.003 / px.max(0.003));
        let lump = |x: f32, z: f32, k: u32| perlin([p[0] * x + 0.4 * soft, p[1] * x, h * z], s + k);
        let mottle = 0.5 * lump(22.0, 44.0, 16) + 0.34 * lump(60.0, 105.0, 17) * (0.006 / px.max(0.006)) + 0.24 * lump(160.0, 230.0, 18) * (0.0025 / px.max(0.0025));
        let t = (0.34 * layer + 0.62 * soft + 0.5 * mottle) * sp.contrast;
        let mut c = if t > 0.0 { lerp(sp.color, sp.mud, t.min(1.0)) } else { lerp(sp.color, sp.pale, (-t * 1.1).min(1.0)) };
        let spar = 0.66 * lump(1.7, 8.0, 20) + 0.44 * lump(5.0, 18.0, 21) + 0.3 * lump(16.0, 42.0, 22) + 0.35 * mottle - 0.06;
        let flake = 0.5 + 0.55 * lump(75.0, 120.0, 23) + 0.5 * lump(210.0, 300.0, 24) * (0.0022 / px.max(0.0022));
        c = lerp(c, sp.pale, (crate::tnoise::sm(-0.06, 0.62, spar) * (0.45 + 0.55 * flake) * 0.95 * sp.contrast).clamp(0.0, 0.85));
        c = mul(c, 1.0 + sp.grit * speck);
        let (mut hole, mut deep) = (0f32, 0f32);
        if sp.holes > 0.0 {
            let big = sp.pore * 0.001;
            for (size, share, seed) in [(1.0f32, 1.0f32, 40u32), (0.42, 0.9, 60), (0.17, 0.8, 80)] {
                let a = big * size;
                let cell = [a * 1.5, a * 1.5, a * 0.72];
                let g = [p[0] / cell[0], p[1] / cell[1], h / cell[2]];
                let i = g.map(|x| x.floor() as i32);
                for dz in -1..=1 {
                    for dy in -1..=1 {
                        for dx in -1..=1 {
                            let j = [i[0] + dx, i[1] + dy, i[2] + dz];
                            let roll = |k: u32| (hash3(j[0], j[1], j[2], s + seed + k) >> 8) as f32 / 16_777_216.0;
                            let mid = [0, 1, 2].map(|k| (j[k] as f32 + 0.15 + 0.7 * roll(k as u32 + 1)) * cell[k]);
                            let band = self.open.get(((mid[2] - self.low) / FINE) as usize).copied().unwrap_or(0.0);
                            let clump = crate::tnoise::sm(-0.05, 0.42, perlin([mid[0] * 2.6, mid[1] * 2.6, mid[2] * 9.0], s + 30) + 0.45 * perlin([mid[0] * 9.0, mid[1] * 9.0, mid[2] * 26.0], s + 31)) * 1.7;
                            if roll(0) > sp.holes * share * band * clump * 0.62 {
                                continue;
                            }
                            let long = a * 0.5 * (0.22 + 1.05 * roll(4).powi(3) + 0.25 * roll(5));
                            let (wide, tall) = (long * (0.45 + 0.5 * roll(6)), long * (0.16 + 0.4 * roll(7)));
                            let turn = roll(8) * core::f32::consts::PI;
                            let d = [p[0] - mid[0], p[1] - mid[1], h - mid[2] + (p[0] - mid[0]) * 0.3 * (roll(9) - 0.5)];
                            let (cs, sn) = (fm::cosf(turn * 0.12), fm::sinf(turn * 0.12));
                            let e = [(d[0] * cs + d[1] * sn) / long, (d[1] * cs - d[0] * sn) / wide, d[2] / tall];
                            let r = fm::sqrtf(dot(e, e));
                            if r > 1.9 {
                                continue;
                            }
                            let rag = 0.5 * perlin(mul(d, 0.8 / tall), s + seed + 11) + 0.2 * perlin(mul(d, 2.1 / tall), s + seed + 12);
                            let f = (r + rag - 0.86) * tall.min(wide);
                            let k = (0.5 - f / px.max(tall * 0.12)).clamp(0.0, 1.0) * (tall * 2.0 / px).min(1.0);
                            if k > hole {
                                hole = k;
                                deep = wide * fm::sqrtf((1.0 - r * r).max(0.04));
                            }
                        }
                    }
                }
            }
        }
        let dark = [sp.mud[0] * 0.24, sp.mud[1] * 0.17, sp.mud[2] * 0.12];
        let plug = lerp(sp.mud, sp.color, 0.35);
        let plug = [plug[0] * 0.8, plug[1] * 0.68, plug[2] * 0.57];
        c = lerp(c, lerp(dark, plug, sp.fill), hole * (0.94 - 0.24 * sp.fill));
        (c.map(|x| x.clamp(0.0, 1.0)), -hole * (deep.min(0.004) * (1.0 - sp.fill) + 0.00012 * sp.fill), 0.55 * hole)
    }
}
