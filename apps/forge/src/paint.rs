use crate::cmd_io::{io_err, save_png};
use crate::stage::Tex;
use crate::args;
use engine_api::{ApiError, Registry, Value, json};
use engine_core_base::fm;
use engine_core_mesh::noise::Rng;

type C = [f32; 3];

struct Plane {
    w: usize,
    h: usize,
    px: Vec<C>,
}

impl Plane {
    fn at(&self, x: i32, y: i32) -> C {
        self.px[y.clamp(0, self.h as i32 - 1) as usize * self.w + x.clamp(0, self.w as i32 - 1) as usize]
    }

    fn blur(&self, r: f32) -> Plane {
        let mut out = Plane { w: self.w, h: self.h, px: self.px.clone() };
        let n = (r * 0.7).ceil().max(1.0) as i32;
        for pass in 0..6 {
            let across = pass % 2 == 0;
            let (len, lines) = if across { (self.w, self.h) } else { (self.h, self.w) };
            let src = out.px.clone();
            let id = |i: i32, l: usize| if across { l * self.w + i.clamp(0, len as i32 - 1) as usize } else { i.clamp(0, len as i32 - 1) as usize * self.w + l };
            for l in 0..lines {
                let mut s = [0.0; 3];
                for i in -n..=n {
                    let c = src[id(i, l)];
                    (0..3).for_each(|k| s[k] += c[k]);
                }
                for i in 0..len as i32 {
                    out.px[id(i, l)] = s.map(|v| v / (2 * n + 1) as f32);
                    let (a, b) = (src[id(i + n + 1, l)], src[id(i - n, l)]);
                    (0..3).for_each(|k| s[k] += a[k] - b[k]);
                }
            }
        }
        out
    }
}

fn load(a: &Value, key: &str, wide: usize) -> Result<Plane, ApiError> {
    let path = args::path(a, key)?;
    let bytes = std::fs::read(&path).map_err(|e| io_err("read image", &path, e))?;
    let im = engine_assets::img::decode(&bytes).map_err(|e| ApiError::new("bad_file", format!("{}:{e}", path.display())))?;
    let (w, h) = (im.width as usize, im.height as usize);
    let (nw, nh) = (wide, (wide * h).div_ceil(w));
    let get = |x: usize, y: usize, k: usize| im.data[(y.min(h - 1) * w + x.min(w - 1)) * 4 + k] as f32 / 255.0;
    let px = (0..nw * nh).map(|i| {
        let (x, y) = (((i % nw) as f32 + 0.5) * w as f32 / nw as f32 - 0.5, ((i / nw) as f32 + 0.5) * h as f32 / nh as f32 - 0.5);
        let (fx, fy) = (x.max(0.0), y.max(0.0));
        let (ix, iy, tx, ty) = (fx as usize, fy as usize, fx.fract(), fy.fract());
        [0, 1, 2].map(|k| (get(ix, iy, k) * (1.0 - tx) + get(ix + 1, iy, k) * tx) * (1.0 - ty) + (get(ix, iy + 1, k) * (1.0 - tx) + get(ix + 1, iy + 1, k) * tx) * ty)
    }).collect();
    Ok(Plane { w: nw, h: nh, px })
}

fn gap(a: C, b: C) -> f32 {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    fm::sqrtf(0.35 * d[0] * d[0] + 0.5 * d[1] * d[1] + 0.25 * d[2] * d[2])
}

fn flow(p: &Plane, r: f32) -> Plane {
    let luma = |x, y| { let c = p.at(x, y); 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2] };
    let mut t = Plane { w: p.w, h: p.h, px: vec![[0.0; 3]; p.w * p.h] };
    for y in 0..p.h as i32 {
        for x in 0..p.w as i32 {
            let gx = luma(x + 1, y - 1) + 2.0 * luma(x + 1, y) + luma(x + 1, y + 1) - luma(x - 1, y - 1) - 2.0 * luma(x - 1, y) - luma(x - 1, y + 1);
            let gy = luma(x - 1, y + 1) + 2.0 * luma(x, y + 1) + luma(x + 1, y + 1) - luma(x - 1, y - 1) - 2.0 * luma(x, y - 1) - luma(x + 1, y - 1);
            t.px[y as usize * p.w + x as usize] = [gx * gx, gy * gy, gx * gy];
        }
    }
    t.blur(r)
}

struct Hair {
    tone: Vec<f32>,
}

impl Hair {
    fn new(r: &mut Rng, n: usize) -> Hair {
        Hair { tone: (0..n + 2).map(|_| r.f32()).collect() }
    }

    fn at(&self, t: f32) -> f32 {
        let x = (t * 0.5 + 0.5).clamp(0.0, 0.9999) * (self.tone.len() - 2) as f32;
        let (i, f) = (x as usize, x.fract());
        let k = f * f * (3.0 - 2.0 * f);
        self.tone[i] * (1.0 - k) + self.tone[i + 1] * k
    }
}

struct Board {
    col: Plane,
    high: Vec<f32>,
    mark: Vec<(u32, f32, [f32; 3])>,
    turn: u32,
}

struct Brush {
    r: f32,
    load: f32,
    wet: f32,
}

impl Board {
    fn stroke(&mut self, l: &[[f32; 2]], c: C, b: &Brush, rng: &mut Rng) {
        self.turn += 1;
        let (w, h) = (self.col.w as i32, self.col.h as i32);
        let hair = Hair::new(rng, (b.r * 1.1).clamp(5.0, 40.0) as usize);
        let fine = Hair::new(rng, (b.r * 2.6).clamp(9.0, 90.0) as usize);
        let far: f32 = l.windows(2).map(|s| fm::sqrtf((s[1][0] - s[0][0]).powi(2) + (s[1][1] - s[0][1]).powi(2))).sum::<f32>().max(1e-3);
        let mut run = 0.0;
        let mut seen: Vec<usize> = Vec::new();
        for s in l.windows(2) {
            let d = [s[1][0] - s[0][0], s[1][1] - s[0][1]];
            let len = fm::sqrtf(d[0] * d[0] + d[1] * d[1]).max(1e-4);
            let u = [d[0] / len, d[1] / len];
            let lo = [s[0][0].min(s[1][0]) - b.r, s[0][1].min(s[1][1]) - b.r].map(|v| v.floor() as i32);
            let hi = [s[0][0].max(s[1][0]) + b.r, s[0][1].max(s[1][1]) + b.r].map(|v| v.ceil() as i32);
            for y in lo[1].max(0)..=hi[1].min(h - 1) {
                for x in lo[0].max(0)..=hi[0].min(w - 1) {
                    let q = [x as f32 - s[0][0], y as f32 - s[0][1]];
                    let a = q[0] * u[0] + q[1] * u[1];
                    let over = (a - a.clamp(0.0, len)).abs();
                    let side = (q[0] * -u[1] + q[1] * u[0]) / b.r;
                    let reach = fm::sqrtf(side * side + (over / (b.r * 0.75)).powi(2));
                    if reach >= 1.0 {
                        continue;
                    }
                    let i = (y * w + x) as usize;
                    if self.mark[i].0 != self.turn {
                        self.mark[i] = (self.turn, reach, [0.0; 3]);
                        seen.push(i);
                    } else if reach >= self.mark[i].1 {
                        continue;
                    }
                    self.mark[i] = (self.turn, reach, [side, (run + a.clamp(0.0, len)) / far, over / (b.r * 0.75)]);
                }
            }
            run += len;
        }
        for i in seen {
            let (_, _, [side, s, out]) = self.mark[i];
            let reach = side.abs();
            let (big, thin) = (hair.at(side), fine.at(side));
            let dry = ((s - 0.55) / 0.5).clamp(0.0, 1.0);
            let edge = ((1.0 - reach) * b.r / 1.6 + 0.6 * (big - 0.5)).clamp(0.0, 1.0);
            let left = 1.0 - ((dry * 1.25 - 0.35 - 0.75 * (0.6 * big + 0.4 * thin)) * 4.0).clamp(0.0, 1.0);
            let tip = 1.0 - ((out - (0.12 + 0.75 * big) * (0.6 + 0.4 * thin)) * 5.0).clamp(0.0, 1.0);
            let k = edge * left * tip;
            if k <= 0.002 {
                continue;
            }
            let shade = 1.0 + 0.08 * (thin - 0.5) + 0.06 * (big - 0.5);
            let under = self.col.px[i];
            let mix = (1.0 - b.wet * (0.3 + 0.7 * s.clamp(0.0, 1.0)) * (0.4 + 0.6 * thin)) * k;
            for q in 0..3 {
                self.col.px[i][q] = (under[q] * (1.0 - mix) + c[q] * shade * mix).clamp(0.0, 1.0);
            }
            let ridge = 0.55 * fm::expf(-((reach - 0.86) / 0.09).powi(2)) + if s > 0.99 { 0.35 * out.min(0.6) } else { 0.0 };
            let thick = b.load * (0.3 + 0.45 * big + 0.35 * thin + ridge) * (1.0 - 0.45 * dry);
            self.high[i] = self.high[i] * (1.0 - 0.72 * k) + thick * k;
        }
    }
}

fn strokes(a: &Value) -> Result<Value, ApiError> {
    let wide = args::u(a, "size", 1536).clamp(64, 4096) as usize;
    let src = load(a, "image", wide)?;
    let ids = if a["ids"].is_string() { Some(load(a, "ids", wide)?) } else { None };
    let sizes: Vec<f32> = match a["brushes"].as_array() {
        Some(l) => l.iter().filter_map(Value::as_f64).map(|v| v as f32).collect(),
        None => vec![44.0, 22.0, 11.0, 6.0, 3.2],
    };
    if sizes.is_empty() || sizes.iter().any(|r| *r < 1.0 || *r > 400.0) {
        return Err(args::bad("brushes", "must be brush radii in pixels from large to small, each 1 … 400", &a["brushes"]));
    }
    let (care, load_, wet, vary) = (args::f(a, "care", 0.06), args::f(a, "load", 1.0), args::f(a, "wet", 0.22), args::f(a, "vary", 0.05));
    let ground = args::color(a, "ground", [0.42, 0.31, 0.21, 1.0])?;
    let mut rng = Rng::new(args::u(a, "seed", 1) as u64);
    let (w, h) = (src.w, src.h);
    let mut board = Board { col: Plane { w, h, px: vec![[ground[0], ground[1], ground[2]]; w * h] }, high: vec![0.0; w * h], mark: vec![(0, 0.0, [0.0; 3]); w * h], turn: 0 };
    let lean = [rng.range(0.0, 6.0), rng.range(0.0, 6.0)];
    let mut count = Vec::new();
    for (level, r) in sizes.iter().enumerate() {
        let (r, soft) = (*r, src.blur((*r * 0.45).max(0.8)));
        let way = flow(&soft, (r * 1.4).max(3.0));
        let step = (r * 0.95).max(2.0);
        let mut spots: Vec<[i32; 2]> = (0..(h as f32 / step) as i32 + 1).flat_map(|j| (0..(w as f32 / step) as i32 + 1).map(move |i| [i, j])).collect();
        for i in (1..spots.len()).rev() {
            spots.swap(i, rng.u32() as usize % (i + 1));
        }
        let brush = Brush { r, load: load_ * (r / 11.0).powf(0.55), wet };
        let mut made = 0;
        for s in spots {
            let mut best = (0.0, [0.0; 2]);
            let mut sum = 0.0;
            for k in 0..9 {
                let p = [(s[0] as f32 + (k % 3) as f32 / 3.0 + 0.33 * rng.f32()) * step, (s[1] as f32 + (k / 3) as f32 / 3.0 + 0.33 * rng.f32()) * step];
                let e = gap(board.col.at(p[0] as i32, p[1] as i32), soft.at(p[0] as i32, p[1] as i32));
                sum += e / 9.0;
                if e >= best.0 {
                    best = (e, p);
                }
            }
            if level > 0 && sum < care * (1.0 + 0.5 / level as f32) {
                continue;
            }
            let p0 = best.1;
            let mut c = soft.at(p0[0] as i32, p0[1] as i32);
            let (tone, warm) = (rng.range(-vary, vary), rng.range(-vary, vary) * 0.6);
            c = [(c[0] * (1.0 + tone) + warm * 0.5).clamp(0.0, 1.0), (c[1] * (1.0 + tone)).clamp(0.0, 1.0), (c[2] * (1.0 + tone) - warm * 0.5).clamp(0.0, 1.0)];
            let own = ids.as_ref().map(|m| m.at(p0[0] as i32, p0[1] as i32));
            let most = (3.0 + 7.0 * rng.f32() + if level == 0 { 3.0 } else { 0.0 }) as usize;
            let trace = |sign: f32, most: usize| {
                let (mut l, mut p, mut go) = (Vec::new(), p0, [0.0f32; 2]);
                for k in 0..most {
                    let t = way.at(p[0] as i32, p[1] as i32);
                    let sure = fm::sqrtf((t[0] - t[1]).powi(2) + 4.0 * t[2] * t[2]) / (t[0] + t[1] + 0.0025);
                    let edge = 0.5 * fm::atan2f(2.0 * t[2], t[0] - t[1]) + 1.570_796_4;
                    let calm = 0.5 + 0.9 * fm::sinf(p[0] / w as f32 * 3.1 + lean[0]) * fm::cosf(p[1] / h as f32 * 2.3 + lean[1]);
                    let (mut d, idle) = ([fm::cosf(edge), fm::sinf(edge)], [fm::cosf(calm), fm::sinf(calm)]);
                    if d[0] * idle[0] + d[1] * idle[1] < 0.0 {
                        d = [-d[0], -d[1]];
                    }
                    let m = (sure * 1.6).clamp(0.0, 1.0);
                    d = [d[0] * m + idle[0] * (1.0 - m), d[1] * m + idle[1] * (1.0 - m)];
                    let flip = if k == 0 { sign } else if d[0] * go[0] + d[1] * go[1] < 0.0 { -1.0 } else { 1.0 };
                    d = [d[0] * flip, d[1] * flip];
                    if k > 0 {
                        d = [d[0] * 0.55 + go[0] * 0.45, d[1] * 0.55 + go[1] * 0.45];
                    }
                    let n = fm::sqrtf(d[0] * d[0] + d[1] * d[1]).max(1e-4);
                    go = [d[0] / n, d[1] / n];
                    let q = [p[0] + go[0] * r, p[1] + go[1] * r];
                    if q[0] < 0.0 || q[1] < 0.0 || q[0] >= w as f32 || q[1] >= h as f32 {
                        break;
                    }
                    let here = soft.at(q[0] as i32, q[1] as i32);
                    if own.zip(ids.as_ref()).is_some_and(|(o, m)| gap(m.at(q[0] as i32, q[1] as i32), o) > 0.04) || k > 1 && gap(here, c) > gap(here, board.col.at(q[0] as i32, q[1] as i32)).max(care * 0.8) {
                        break;
                    }
                    l.push(q);
                    p = q;
                }
                l
            };
            let mut l = trace(-1.0, most / 2);
            l.reverse();
            l.push(p0);
            l.extend(trace(1.0, most - most / 2));
            if l.len() == 1 {
                let t = way.at(p0[0] as i32, p0[1] as i32);
                let e = 0.5 * fm::atan2f(2.0 * t[2], t[0] - t[1]) + 1.570_796_4;
                l.push([p0[0] + fm::cosf(e) * r * 0.6, p0[1] + fm::sinf(e) * r * 0.6]);
            }
            if rng.f32() < 0.5 {
                l.reverse();
            }
            board.stroke(&l, c, &brush, &mut rng);
            made += 1;
        }
        count.push(made);
    }
    let tooth = |x: i32, y: i32| 0.09 * (fm::sinf(x as f32 * 1.9) + fm::sinf(y as f32 * 1.9));
    let high = |x: i32, y: i32| { let (x, y) = (x.clamp(0, w as i32 - 1), y.clamp(0, h as i32 - 1)); let v = board.high[y as usize * w + x as usize]; v + tooth(x, y) * (1.0 - (v * 0.8).clamp(0.0, 0.85)) };
    let relief = args::f(a, "relief", 1.0);
    let (mut col, mut nor) = (Vec::with_capacity(w * h * 4), Vec::with_capacity(w * h * 4));
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let c = board.col.at(x, y);
            let dip = (0.5 * (high(x, y) - 0.25 * (high(x - 2, y) + high(x + 2, y) + high(x, y - 2) + high(x, y + 2)))).clamp(-0.06, 0.03);
            col.extend(c.map(|v| ((v * (1.0 + dip)).clamp(0.0, 1.0) * 255.0 + 0.5) as u8));
            col.push(255);
            let (dx, dy) = ((high(x + 1, y) - high(x - 1, y)) * 0.55 * relief, (high(x, y + 1) - high(x, y - 1)) * 0.55 * relief);
            let n = 1.0 / fm::sqrtf(dx * dx + dy * dy + 1.0);
            nor.extend([-dx * n, dy * n, n].map(|v| ((v * 0.5 + 0.5) * 255.0 + 0.5) as u8));
            nor.push(255);
        }
    }
    let out = args::path(a, "path")?;
    save_png(&out, &Tex { w: w as u32, h: h as u32, px: col, srgb: true })?;
    if a["normal"].is_string() {
        save_png(&args::path(a, "normal")?, &Tex { w: w as u32, h: h as u32, px: nor, srgb: false })?;
    }
    Ok(json!({"size": [w, h], "strokes": count, "path": out.display().to_string()}))
}

pub fn register(reg: &mut Registry) {
    reg.command("paint.strokes", "照一张图下笔:从大笔到小笔一层层盖,笔顺着明暗的走向走,出了轮廓就停,每笔有厚薄和刷毛沟;存成画和法线图", |_, a| strokes(a))
        .arg("image", "string", "底稿(PNG / JPG),常用自己渲染的小场景")
        .arg("path", "string", "画存到哪,.png")
        .opt("normal", "string", "不存", "笔触的法线图存到哪,.png")
        .opt("ids", "string", "只看颜色", "同一个机位、每样东西一个纯色的图:笔不越过颜色交界")
        .opt("size", "number", "1536", "画多宽,像素")
        .opt("brushes", "number[]", "[44, 22, 11, 6, 3.2]", "从大到小的笔,半径几像素")
        .opt("care", "number", "0.06", "差多少才补一笔:小 = 画得细")
        .opt("load", "number", "1", "蘸多少颜料")
        .opt("wet", "number", "0.22", "带起底下颜料几成")
        .opt("vary", "number", "0.05", "每笔颜色差多少")
        .opt("relief", "number", "1", "法线图的起伏倍数")
        .opt("ground", "Color", "暖褐", "底色")
        .opt("seed", "number", "1", "换一遍笔")
        .open()
        .inner();
}
