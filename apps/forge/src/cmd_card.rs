use crate::args;
use crate::bake::dilate;
use crate::color::to_byte;
use crate::scene::RScene;
use crate::stage::{Alpha, Stage, Tex, stage};
use engine_api::{ApiError, Ctx, Registry, Value, json};
use engine_core_mesh::v::*;
use std::sync::Arc;

struct Cell {
    sc: Arc<RScene>,
    mid: V3,
    ax: [V3; 3],
    half: [f32; 2],
    deep: f32,
}

type Dot = ([u8; 4], [u8; 4], [u8; 4], f32, f32);
const EMPTY: Dot = ([0; 4], [128, 128, 255, 255], [200, 128, 255, 0], 0.0, 0.0);

fn byte(x: f32) -> u8 {
    (x.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

impl Cell {
    fn light(&self, p: V3, n: V3) -> f32 {
        let open = |d: V3| self.sc.bvh.closest(madd(p, d, 0.004), d, 0.0, 1e3, &mut |t, a, b, _| self.sc.solid_at(t, a, b)).is_none() as u32 as f32;
        let sun = (0..8).map(|k| {
            let (s, c) = (k as f32 * std::f32::consts::FRAC_PI_4 + 0.3).sin_cos();
            let d = [0.766 * s, 0.643, 0.766 * c];
            let g = dot(n, d);
            if g > 0.0 { g * open(d) } else { -0.3 * g * open(d) }
        }).sum::<f32>() / 8.0;
        sun + 0.12 * (0.5 + 0.5 * n[1]) * (0.35 + 0.65 * open(Y))
    }

    fn dot(&self, x: f32, y: f32, step: [f32; 2], fine: u32, shade: bool) -> Dot {
        let [right, up, to] = self.ax;
        let (mut c, mut n, mut rm, mut all, mut lit) = ([0f32; 3], [0f32; 3], [0f32; 2], 0f32, 0f32);
        for k in 0..fine * fine {
            let (i, j) = ((k % fine) as f32, (k / fine) as f32);
            let (u, v) = (x + (i + 0.5) / fine as f32 * step[0], y + (j + 0.5) / fine as f32 * step[1]);
            let at = add(add(self.mid, mul(right, (u * 2.0 - 1.0) * self.half[0])), mul(up, (1.0 - v * 2.0) * self.half[1]));
            let hit = self.sc.bvh.closest(madd(at, to, self.deep), mul(to, -1.0), 0.0, self.deep * 2.0, &mut |t, a, b, _| self.sc.solid_at(t, a, b));
            let Some(h) = hit else { continue };
            let s = self.sc.surf(&h);
            let (b, w) = (self.sc.base(&s), self.sc.shading_normal(&s));
            let w = if dot(w, to) < 0.0 { mul(w, -1.0) } else { w };
            let (r, m) = self.sc.rough_metal(&s);
            (c, n) = (add(c, [b[0], b[1], b[2]]), add(n, [dot(w, right), dot(w, up), dot(w, to)]));
            (rm, all) = ([rm[0] + r, rm[1] + m], all + 1.0);
            if shade {
                lit += self.light(madd(at, to, self.deep - h.t), w);
            }
        }
        if all == 0.0 {
            return EMPTY;
        }
        let k = 1.0 / all;
        let n = norm_or(n, Z);
        let c = mul(c, k);
        ([to_byte(c[0]), to_byte(c[1]), to_byte(c[2]), 255], [byte(n[0] * 0.5 + 0.5), byte(n[1] * 0.5 + 0.5), byte(n[2] * 0.5 + 0.5), 255], [byte(rm[0] * k), 128, 255, byte(rm[1] * k)], all / (fine * fine) as f32, lit * k)
    }
}

fn card(ctx: &mut Ctx, a: &Value) -> Result<Value, ApiError> {
    shoot(stage(ctx), a)
}

pub fn shoot(st: &mut Stage, a: &Value) -> Result<Value, ApiError> {
    let into = args::s(a, "into", "").to_string();
    let list = a["cells"].as_array().filter(|l| !l.is_empty()).ok_or_else(|| args::bad("cells", "must be a list of cells: [{ids: [object], from: \"front\"}]", &a["cells"]))?;
    let size = args::floats(a, "size");
    let (w, h) = (size.first().map_or(512, |x| *x as u32).clamp(16, 4096), size.get(1).or(size.first()).map_or(512, |x| *x as u32).clamp(16, 4096));
    let fine = args::u(a, "fine", 3).clamp(1, 8);
    let shade = args::f(a, "shade", 0.0).clamp(0.0, 4.0);
    let cols = args::u(a, "cols", (list.len() as f32).sqrt().ceil() as u32).clamp(1, 64);
    let rows = (list.len() as u32).div_ceil(cols);
    let margin = args::u(a, "margin", 4).min(w.min(h) / 4);
    let mut known: Vec<(Vec<String>, Arc<RScene>)> = Vec::new();
    let mut cells = Vec::new();
    for c in list {
        let ids = st.pick(&args::strs(c, "ids"))?;
        let sc = match known.iter().find(|k| k.0 == ids) {
            Some(k) => k.1.clone(),
            None => {
                let s = Arc::new(RScene::build(st, &ids, &Default::default()));
                known.push((ids, s.clone()));
                s
            }
        };
        let cam = crate::cam::named(args::s(c, "from", "front"), sc.lo, sc.hi, 1.0)?;
        let ax = [cam.right, cam.up, mul(cam.fwd, -1.0)];
        let far: Vec<[V3; 3]> = sc.bvh.list.iter().flat_map(|x| sc.bvh.protos[x.proto as usize].soup.pos.iter().map(|t| t.map(|p| x.xf.point(p)))).collect();
        let span = |d: V3| sc.soup.pos.iter().chain(&far).flatten().fold((f32::MAX, f32::MIN), |(l, h), p| { let q = dot(*p, d); (l.min(q), h.max(q)) });
        let s = ax.map(span);
        let mid = ax.iter().zip(&s).fold([0.0; 3], |m, (d, s)| madd(m, *d, (s.0 + s.1) * 0.5));
        let open = [w, h].map(|x| x as f32 / (x - 2 * margin) as f32);
        let half = [0, 1].map(|k| ((s[k].1 - s[k].0) * 0.5).max(1e-4) * open[k]);
        cells.push(Cell { sc, mid, ax, half, deep: (s[2].1 - s[2].0) * 0.5 + 0.01 });
    }
    let (tw, th) = (cols * w, rows * h);
    let step = [1.0 / w as f32, 1.0 / h as f32];
    let lines = crate::par::rows(th, &|y| (0..tw).map(|x| match cells.get((y / h * cols + x / w) as usize) {
        Some(c) => c.dot((x % w) as f32 * step[0], (y % h) as f32 * step[1], step, fine, shade > 0.0),
        None => EMPTY,
    }).collect::<Vec<Dot>>());
    let mut dots: Vec<Dot> = lines.into_iter().flatten().collect();
    if shade > 0.0 {
        let (sum, n) = dots.iter().filter(|d| d.3 > 0.0).fold((0f32, 0f32), |(s, n), d| (s + d.4 * d.3, n + d.3));
        let mid = (sum / n.max(1e-6)).max(1e-4);
        let gain = |d: &Dot| (d.4 / mid).max(0.02).powf(shade);
        let (sum, n) = dots.iter().filter(|d| d.3 > 0.0).fold((0f32, 0f32), |(s, n), d| (s + gain(d) * d.3, n + d.3));
        let even = n / sum.max(1e-6);
        dots.iter_mut().filter(|d| d.3 > 0.0).for_each(|d| {
            let k = gain(d) * even;
            (0..3).for_each(|i| d.0[i] = to_byte(crate::color::to_linear(d.0[i]) * k));
        });
    }
    let paint = |srgb: bool, f: &dyn Fn(&Dot) -> [u8; 4]| {
        let mut t = Tex::new(tw, th, srgb);
        dots.iter().enumerate().for_each(|(i, d)| t.px[i * 4..i * 4 + 4].copy_from_slice(&f(d)));
        let mut full: Vec<bool> = dots.iter().map(|d| d.3 > 0.0).collect();
        dilate(&mut t, &mut full, w.max(h) / 4);
        t
    };
    let maps = args::u(a, "maps", tw.max(th)).clamp(16, 4096);
    let small = |f: &dyn Fn(&Dot) -> [u8; 4]| crate::imgfile::shrink(paint(false, f), maps);
    let solid = dots.iter().filter(|d| d.3 > 0.0).map(|d| d.2);
    let even = [0, 3].map(|k| {
        let (lo, hi) = solid.clone().fold((255u8, 0u8), |(l, h), c| (l.min(c[k]), h.max(c[k])));
        (hi.saturating_sub(lo) <= 3).then(|| (lo as f32 + hi as f32) / 510.0)
    });
    let (mut base, normal) = (paint(true, &|d| d.0), small(&|d| d.1));
    dots.iter().enumerate().for_each(|(i, d)| base.px[i * 4 + 3] = byte(d.3));
    let (nn, dn) = (format!("{into}.normal"), format!("{into}.data"));
    let mut m = st.mat(&into);
    let flat = if let [Some(r), Some(q)] = even { Some([r, q]) } else { None };
    (m.base, m.base_tex, m.normal_tex, m.data_tex) = ([1.0; 4], Some(into.clone()), Some(nn.clone()), flat.is_none().then(|| dn.clone()));
    (m.alpha, m.two_sided) = (Alpha::Mask(args::f(a, "cut", 0.4).clamp(0.01, 0.99)), true);
    m.put("surf.normal", 1.0);
    let [r, q] = flat.unwrap_or([1.0; 2]);
    [("surf.rough", r), ("surf.rough_map", if flat.is_some() { 0.0 } else { 1.0 }), ("surf.metal", q)].iter().for_each(|(k, v)| m.put(k, *v));
    [(into.clone(), base), (nn, normal)].into_iter().for_each(|(n, t)| drop(st.texs.insert(n, Arc::new(t))));
    st.texs.remove(&dn);
    if flat.is_none() {
        st.texs.insert(dn, Arc::new(small(&|d| d.2)));
    }
    st.mats.insert(into.clone(), m);
    let out: Vec<Value> = cells.iter().enumerate().map(|(i, c)| {
        let (x, y) = ((i as u32 % cols) as f32 / cols as f32, (i as u32 / cols) as f32 / rows as f32);
        json!({"uv": [x, y, x + 1.0 / cols as f32, y + 1.0 / rows as f32], "size": [c.half[0] * 2.0, c.half[1] * 2.0], "at": c.mid, "right": c.ax[0], "up": c.ax[1]})
    }).collect();
    let full = dots.iter().map(|d| d.3).sum::<f32>() / dots.len() as f32;
    Ok(json!({"mat": into, "size": [tw, th], "covered": full, "cells": out}))
}

pub fn register(reg: &mut Registry) {
    reg.command("bake.card", "把物体拍成一张带镂空的贴图(正投影):底色、法线、粗糙金属各一张,挂成同名的双面镂空材质。几样东西或几个方向拼在一张里,交回每一格在贴图上的位置和真实大小,照着贴到一片或几片交叉的面上:一枝叶子、一丛草、远处的整棵树、招牌、栏杆花", card)
        .arg("into", "string", "贴图和材质叫什么(另有 <名字>.normal;粗糙、金属各处不一样时再有 <名字>.data)")
        .arg("cells", "{ids: string | string[], from?: string}[]", format!("each cell says which objects to picture and from which side; from: {}", crate::cam::VIEWS).leak() as &'static str)
        .opt("size", "number | [number, number]", "512", "一格多少像素:边长,或 [宽, 高]")
        .opt("cols", "number", "尽量方", "一行排几格")
        .opt("margin", "number", "4", "每格四边留几个像素的空")
        .opt("cut", "number", "0.4", "遮住几成以上算实的(镂空的门槛)")
        .opt("maps", "number", "和底色一样大", "法线、粗糙金属贴图的最长边(像素):远看的东西取底色的一半,省贴图")
        .opt("shade", "number", "0", "把明暗也烘进底色:0 不烘,1 照实,更大更强。光从四周一圈斜照下来,转到哪边都一样;整张的平均亮度不变")
        .opt("fine", "number", "3", "每个像素细分成几乘几个点来量")
        .ret("{mat: string, size: [number, number], covered: number, cells: {uv: [number, number, number, number], size: [number, number], at: [number, number, number], right: [number, number, number], up: [number, number, number]}[]}")
        .example(r#"{"into": "sprig", "size": 512, "cells": [{"ids": ["twig1"], "from": "front"}, {"ids": ["twig2"], "from": "front"}]}"#);
}
