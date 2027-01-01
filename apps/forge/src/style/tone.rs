use engine_core_base::fm;
use engine_core_mesh::v::*;
use engine_core_trace::tex::Texels;

pub fn lab(c: V3) -> V3 {
    let c = c.map(|x| x.max(0.0));
    let q = [
        0.412_221_47 * c[0] + 0.536_332_54 * c[1] + 0.051_445_995 * c[2],
        0.211_903_5 * c[0] + 0.680_699_55 * c[1] + 0.107_396_96 * c[2],
        0.088_302_46 * c[0] + 0.281_718_84 * c[1] + 0.629_978_7 * c[2],
    ].map(|x| fm::powf(x, 1.0 / 3.0));
    [
        0.210_454_26 * q[0] + 0.793_617_8 * q[1] - 0.004_072_047 * q[2],
        1.977_998_5 * q[0] - 2.428_592_2 * q[1] + 0.450_593_7 * q[2],
        0.025_904_037 * q[0] + 0.782_771_77 * q[1] - 0.808_675_77 * q[2],
    ]
}

pub fn rgb(l: V3) -> V3 {
    let q = [l[0] + 0.396_337_78 * l[1] + 0.215_803_76 * l[2], l[0] - 0.105_561_346 * l[1] - 0.063_854_17 * l[2], l[0] - 0.089_484_18 * l[1] - 1.291_485_5 * l[2]].map(|x| x * x * x);
    [
        4.076_741_7 * q[0] - 3.307_711_6 * q[1] + 0.230_969_94 * q[2],
        -1.268_438 * q[0] + 2.609_757_4 * q[1] - 0.341_319_4 * q[2],
        -0.004_196_086_3 * q[0] - 0.703_418_6 * q[1] + 1.707_614_7 * q[2],
    ].map(|x| x.max(0.0))
}

pub fn smooth(lo: f32, hi: f32, x: f32) -> f32 {
    let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn unit(x: i32, y: i32, k: u32) -> f32 {
    (engine_core_mesh::noise::hash3(x, y, 77, k) >> 8) as f32 / 16_777_216.0
}

pub fn wave(x: f32, y: f32, seed: u32) -> f32 {
    let (fx, fy) = (x.floor(), y.floor());
    let (i, j) = (fx as i32, fy as i32);
    let f = |t: f32| t * t * (3.0 - 2.0 * t);
    let (u, v) = (f(x - fx), f(y - fy));
    let g = |a: i32, b: i32| unit(i + a, j + b, seed) * 2.0 - 1.0;
    let (p, q) = (g(0, 0) + (g(1, 0) - g(0, 0)) * u, g(0, 1) + (g(1, 1) - g(0, 1)) * u);
    p + (q - p) * v
}

pub fn cloud(x: f32, y: f32, seed: u32) -> f32 {
    (wave(x, y, seed) + 0.5 * wave(x * 2.03, y * 2.03, seed + 1) + 0.25 * wave(x * 4.1, y * 4.1, seed + 2)) / 1.75
}

struct Mip {
    w: usize,
    h: usize,
    px: Vec<V3>,
}

pub struct Flat {
    mips: Vec<Mip>,
    full: f32,
    tones: Vec<V3>,
}

fn half(m: &Mip) -> Mip {
    let (w, h) = ((m.w / 2).max(1), (m.h / 2).max(1));
    let px = (0..w * h).map(|i| {
        let (x, y) = (i % w * 2, i / w * 2);
        let g = |a: usize, b: usize| m.px[(y + b).min(m.h - 1) * m.w + (x + a).min(m.w - 1)];
        mul(add(add(g(0, 0), g(1, 0)), add(g(0, 1), g(1, 1))), 0.25)
    }).collect();
    Mip { w, h, px }
}

impl Flat {
    pub fn of(t: &dyn Texels, tones: usize) -> Flat {
        let (w, h) = t.size();
        let lut = crate::color::lut();
        let step = (w.max(h) / 1024).max(1);
        let (sw, sh) = ((w / step).max(1) as usize, (h / step).max(1) as usize);
        let first = crate::par::rows(sh as u32, &|y| (0..sw).map(|x| {
            let mut s = [0f32; 3];
            for (a, b) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let c = t.rgba((x as u32 * step + a * step / 2).min(w - 1), (y * step + b * step / 2).min(h - 1));
                s = add(s, [c[0], c[1], c[2]].map(|v| if t.srgb() { lut[v as usize] } else { v as f32 / 255.0 }));
            }
            mul(s, 0.25)
        }).collect::<Vec<V3>>()).concat();
        let mut mips = vec![Mip { w: sw, h: sh, px: first }];
        while mips[mips.len() - 1].w.max(mips[mips.len() - 1].h) > 1 {
            let next = half(&mips[mips.len() - 1]);
            mips.push(next);
        }
        let pick = mips.iter().position(|m| m.w.max(m.h) <= 96).unwrap_or(0);
        let tones = palette(&mips[pick].px, tones);
        Flat { full: (w as f32 * h as f32).sqrt(), mips, tones }
    }

    fn tap(&self, level: usize, uv: V2) -> V3 {
        let m = &self.mips[level];
        let (x, y) = (uv[0] * m.w as f32 - 0.5, uv[1] * m.h as f32 - 0.5);
        let (i, j) = (x.floor(), y.floor());
        let g = |a: i64, b: i64| m.px[(j as i64 + b).rem_euclid(m.h as i64) as usize * m.w + (i as i64 + a).rem_euclid(m.w as i64) as usize];
        lerp(lerp(g(0, 0), g(1, 0), x - i), lerp(g(0, 1), g(1, 1), x - i), y - j)
    }

    pub fn at(&self, uv: V2, wide: f32) -> V3 {
        let own = (self.mips[0].w as f32 * self.mips[0].h as f32).sqrt();
        let l = (fm::logf((wide * own / self.full).max(1.0)) / core::f32::consts::LN_2).min(self.mips.len() as f32 - 1.0);
        let (a, k) = (l.floor() as usize, l - l.floor());
        let c = lerp(self.tap(a, uv), self.tap((a + 1).min(self.mips.len() - 1), uv), k);
        if self.tones.is_empty() {
            return c;
        }
        let q = lab(c);
        let far = |t: &V3| { let d = sub(*t, q); dot(d, d) };
        rgb(*self.tones.iter().min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(&q))
    }

    pub fn size(&self) -> f32 {
        self.full
    }
}

fn palette(px: &[V3], want: usize) -> Vec<V3> {
    if want == 0 {
        return Vec::new();
    }
    let l: Vec<V3> = px.iter().map(|c| lab(*c)).collect();
    let mut order: Vec<f32> = l.iter().map(|c| c[0]).collect();
    order.sort_by(f32::total_cmp);
    let mut mid: Vec<V3> = (0..want).map(|k| {
        let goal = order[((k as f32 + 0.5) / want as f32 * order.len() as f32) as usize % order.len()];
        *l.iter().min_by(|a, b| (a[0] - goal).abs().total_cmp(&(b[0] - goal).abs())).unwrap_or(&[0.5, 0.0, 0.0])
    }).collect();
    let mut many = vec![0f32; want];
    for _ in 0..12 {
        let mut sum = vec![[0f32; 4]; want];
        for c in &l {
            let k = (0..want).min_by(|a, b| { let f = |k: usize| { let d = sub(mid[k], *c); dot(d, d) }; f(*a).total_cmp(&f(*b)) }).unwrap_or(0);
            (0..3).for_each(|i| sum[k][i] += c[i]);
            sum[k][3] += 1.0;
        }
        for k in 0..want {
            many[k] = sum[k][3];
            if sum[k][3] > 0.0 {
                mid[k] = [0, 1, 2].map(|i| sum[k][i] / sum[k][3]);
            }
        }
    }
    let mut out: Vec<(V3, f32)> = mid.into_iter().zip(many).filter(|x| x.1 > l.len() as f32 * 0.01).collect();
    while out.len() > 1 {
        let (mut best, mut gap) = ((0, 1), f32::MAX);
        for i in 0..out.len() {
            for j in i + 1..out.len() {
                let d = len(sub(out[i].0, out[j].0));
                if d < gap {
                    (best, gap) = ((i, j), d);
                }
            }
        }
        if gap > 0.055 {
            break;
        }
        let (b, a) = (out.remove(best.1), out[best.0]);
        out[best.0] = (mul(add(mul(a.0, a.1), mul(b.0, b.1)), 1.0 / (a.1 + b.1)), a.1 + b.1);
    }
    out.into_iter().map(|x| x.0).collect()
}
