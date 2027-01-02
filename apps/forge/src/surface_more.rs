use crate::tnoise::{cells, fbm, h01, perlin, sm};
use engine_core_base::fm;

const TURN: f32 = std::f32::consts::TAU;

pub struct Patch {
    pub u: f32,
    pub v: f32,
    pub tile: [f32; 2],
    pub px: f32,
    pub size: f32,
    pub amount: f32,
    pub seed: u32,
}

impl Patch {
    fn n(&self, m: f32) -> [i32; 2] {
        [0, 1].map(|k| ((self.tile[k] / m).round() as i32).clamp(1, 16_384))
    }

    fn two(&self, a: f32, b: f32) -> [i32; 2] {
        [self.n(a)[0], self.n(b)[1]]
    }

    fn bent(&self, scale: f32, by: f32, seed: u32) -> (f32, f32) {
        let n = self.n(scale);
        (self.u + fbm(self.u, self.v, n, 2, 0.5, self.seed + seed) * by / self.tile[0], self.v + fbm(self.u, self.v, n, 2, 0.5, self.seed + seed + 17) * by / self.tile[1])
    }

    pub fn hide(&self) -> (f32, f32, f32) {
        let a = self.size;
        let (x, y) = self.bent(a * 2.6, a * 0.9, 1);
        let see = sm(1.2, 2.6, a / self.px);
        let big = cells(x, y, self.two(a * 1.25, a), 0.92, self.seed + 3);
        let fine = cells(x, y, self.two(a * 0.72, a * 0.6), 0.95, self.seed + 5);
        let mix = sm(-0.18, 0.28, fbm(self.u, self.v, self.n(a * 16.0), 3, 0.5, self.seed + 7));
        let groove = |gap: f32, wide: f32| 1.0 - sm(0.0, wide, gap);
        let (p, q) = (groove(big.f2 - big.f1, 0.34), groove(fine.f2 - fine.f1, 0.42));
        let line = p + (q - p) * mix * 0.8;
        let dome = (1.0 - big.f1 * big.f1) * (1.0 - mix) + (1.0 - fine.f1 * fine.f1) * 0.55 * mix;
        let (fx, fy) = self.bent(a * 11.0, a * 4.5, 31);
        let long = cells(fx, fy, self.two(a * 26.0, a * 13.0), 1.0, self.seed + 37);
        let some = sm(0.02, 0.42, fbm(self.u, self.v, self.n(a * 34.0), 2, 0.5, self.seed + 41) + self.amount - 0.3);
        let crease = (1.0 - sm(0.0, 0.055, long.f2 - long.f1)) * some;
        let pore = cells(self.u, self.v, self.n(a * 1.7), 0.8, self.seed + 43);
        let pit = (1.0 - sm(0.06, 0.13, pore.f1)) * if pore.id < 0.3 { 1.0 } else { 0.0 };
        let k = (line * 0.85).max(crease * 0.8).max(pit * 0.9) * see;
        ((k).clamp(0.0, 1.0), (dome * 0.55 - line * 0.5 - crease * 1.1 - pit * 0.6) * see, big.id)
    }

    fn holes(&self, size: f32, share: f32, seed: u32) -> f32 {
        let room = size * 3.0;
        let c = cells(self.u, self.v, self.n(room), 0.62, self.seed + seed);
        let own = |k: i32| h01((c.id * 65_536.0) as i32, k, seed as i32, self.seed);
        let clump = sm(-0.25, 0.45, fbm(self.u, self.v, self.n(size * 42.0), 3, 0.55, self.seed + seed + 1));
        if own(1) > share * (0.25 + 1.5 * clump) {
            return 0.0;
        }
        let r = size * 0.5 * (0.35 + 0.65 * own(2) * own(2));
        let far = c.f1 * room * (1.0 + 0.5 * perlin(self.u, self.v, self.n(size * 0.9), self.seed + seed + 2)) * (1.0 + 0.3 * (own(3) - 0.5));
        let soft = self.px.max(r * 0.22);
        (0.5 - (far - r) / soft).clamp(0.0, 1.0) * (r * 2.0 / self.px).min(1.0)
    }

    pub fn cement(&self) -> (f32, f32, f32) {
        let a = self.size;
        let pit = self.holes(a, self.amount * 0.35, 51).max(self.holes(a * 0.5, self.amount * 0.6, 61)).max(self.holes(a * 0.24, self.amount, 71) * 0.75);
        let sand = perlin(self.u, self.v, self.n(1.1_f32.max(self.px * 2.2)), self.seed + 81) + 0.7 * perlin(self.u, self.v, self.n(2.7_f32.max(self.px * 2.2)), self.seed + 82);
        let wave = fbm(self.u, self.v, self.n(a * 14.0), 3, 0.5, self.seed + 83);
        let tone = 0.5 + 0.5 * (0.5 * sand + 0.7 * fbm(self.u, self.v, self.n(a * 3.0), 3, 0.6, self.seed + 84));
        (pit, 0.07 * sand + 0.16 * wave - pit, tone.clamp(0.0, 1.0))
    }

    pub fn ripple(&self) -> (f32, f32, f32) {
        const MANY: i32 = 26;
        let mut h = 0f32;
        for i in 0..MANY {
            let r = |k: i32| h01(i, k, 92, self.seed);
            let long = self.size * fm::powf(2.0, 2.6 * r(1) - 1.5);
            let way = if r(4) < self.amount { (r(2) - 0.5) * 1.5 } else { r(2) * TURN };
            let m = [(self.tile[0] / long * fm::cosf(way)).round(), (self.tile[1] / long * fm::sinf(way)).round()];
            let real = fm::sqrtf((m[0] / self.tile[0]).powi(2) + (m[1] / self.tile[1]).powi(2));
            if real > 0.0 {
                h += fm::sinf((self.u * m[0] + self.v * m[1] + r(3)) * TURN) / (real * self.size * TURN);
            }
        }
        let h = h / fm::sqrtf(MANY as f32 * 0.5);
        (0.0, h, 0.5)
    }
}

pub fn capped(st: &crate::stage::Stage) -> bool {
    let most = crate::surface::QUICK.load(std::sync::atomic::Ordering::Relaxed);
    most > 0 && st.texs.iter().any(|(_, t)| t.w as usize == most)
}
