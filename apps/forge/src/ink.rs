use crate::stage::Tex;
use crate::ttf::Font;
use engine_core_base::fm;
use std::sync::OnceLock;

static BYTES: &[u8] = include_bytes!("../../../fonts/cjk-common.ttf");
static FONTS: OnceLock<Vec<Font<'static>>> = OnceLock::new();

pub const DARK: [u8; 4] = [24, 27, 33, 255];
pub const MARK: [u8; 4] = [255, 214, 64, 255];
pub const PAPER: [u8; 4] = [238, 240, 243, 255];

pub fn fonts() -> &'static [Font<'static>] {
    FONTS.get_or_init(|| [BYTES, engine_assets::font::FALLBACK].iter().filter_map(|b| Font::parse(b).ok()).collect())
}

fn mix(img: &mut Tex, x: i32, y: i32, c: [u8; 4], a: f32) {
    if a <= 0.0 || x < 0 || y < 0 || x as u32 >= img.w || y as u32 >= img.h {
        return;
    }
    let old = img.at(x as u32, y as u32);
    let a = a.min(1.0) * c[3] as f32 / 255.0;
    img.put(x as u32, y as u32, std::array::from_fn(|k| if k == 3 { 255 } else { (old[k] as f32 * (1.0 - a) + c[k] as f32 * a + 0.5) as u8 }));
}

pub fn wide(text: &str, size: f32) -> f32 {
    wide_in(fonts(), text, size)
}

pub fn wide_in(fonts: &[Font], text: &str, size: f32) -> f32 {
    text.chars().map(|c| fonts.iter().find_map(|f| Some(f.glyph(c)).filter(|g| *g != 0).map(|g| f.advance(g) / f.upem)).unwrap_or(0.5) * size).sum()
}

pub fn text(img: &mut Tex, x: f32, y: f32, size: f32, c: [u8; 4], s: &str) -> f32 {
    text_in(fonts(), img, (x, y), size, c, s)
}

pub fn text_in(fonts: &[Font], img: &mut Tex, (x, y): (f32, f32), size: f32, c: [u8; 4], s: &str) -> f32 {
    let mut pen = x;
    for ch in s.chars() {
        let Some((f, g)) = fonts.iter().find_map(|f| Some((f, f.glyph(ch))).filter(|x| x.1 != 0)) else {
            pen += size * 0.5;
            continue;
        };
        let k = size / f.upem;
        let polys: Vec<Vec<[f32; 2]>> = f.outline(g).iter().map(|c| crate::ttf::flatten(c, 4).into_iter().map(|p| [pen + p[0] * k, y - p[1] * k]).collect()).collect();
        fill(img, &polys, c);
        pen += f.advance(g) * k;
    }
    pen - x
}

pub fn fill(img: &mut Tex, polys: &[Vec<[f32; 2]>], c: [u8; 4]) {
    let all = polys.iter().flatten();
    let (lo, hi) = all.fold(([f32::MAX; 2], [f32::MIN; 2]), |(l, h), p| ([l[0].min(p[0]), l[1].min(p[1])], [h[0].max(p[0]), h[1].max(p[1])]));
    if lo[0] > hi[0] {
        return;
    }
    const V: i32 = 4;
    let (x0, x1) = ((lo[0].floor() as i32).max(0), (hi[0].ceil() as i32).min(img.w as i32));
    for y in (lo[1].floor() as i32).max(0)..(hi[1].ceil() as i32).min(img.h as i32) {
        let mut row = vec![0f32; (x1 - x0).max(0) as usize];
        for s in 0..V {
            let q = y as f32 + (s as f32 + 0.5) / V as f32;
            let mut hits: Vec<(f32, i32)> = Vec::new();
            for p in polys {
                for i in 0..p.len() {
                    let (a, b) = (p[i], p[(i + 1) % p.len()]);
                    if (a[1] <= q) != (b[1] <= q) {
                        hits.push((a[0] + (q - a[1]) / (b[1] - a[1]) * (b[0] - a[0]), if a[1] < b[1] { 1 } else { -1 }));
                    }
                }
            }
            hits.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut turn = 0;
            for w in hits.windows(2) {
                turn += w[0].1;
                if turn != 0 {
                    for x in (w[0].0.floor() as i32).max(x0)..(w[1].0.ceil() as i32).min(x1) {
                        row[(x - x0) as usize] += (w[1].0.min(x as f32 + 1.0) - w[0].0.max(x as f32)).max(0.0) / V as f32;
                    }
                }
            }
        }
        row.iter().enumerate().for_each(|(i, a)| mix(img, x0 + i as i32, y, c, *a));
    }
}

pub fn rect(img: &mut Tex, x: i32, y: i32, w: i32, h: i32, c: [u8; 4]) {
    for j in y..y + h {
        (x..x + w).for_each(|i| mix(img, i, j, c, 1.0));
    }
}

pub fn line(img: &mut Tex, a: [f32; 2], b: [f32; 2], thick: f32, c: [u8; 4]) {
    let d = [b[0] - a[0], b[1] - a[1]];
    let l = fm::sqrtf(d[0] * d[0] + d[1] * d[1]).max(1e-6);
    let n = [-d[1] / l * thick * 0.5, d[0] / l * thick * 0.5];
    fill(img, &[vec![[a[0] + n[0], a[1] + n[1]], [b[0] + n[0], b[1] + n[1]], [b[0] - n[0], b[1] - n[1]], [a[0] - n[0], a[1] - n[1]]]], c);
}

pub fn ring(img: &mut Tex, x: f32, y: f32, r: f32, thick: f32, c: [u8; 4]) {
    let go = |r: f32, back: bool| -> Vec<[f32; 2]> {
        (0..48).map(|i| if back { 48 - i } else { i } as f32 / 48.0 * std::f32::consts::TAU).map(|a| [x + r * fm::cosf(a), y + r * fm::sinf(a)]).collect()
    };
    if thick >= r { fill(img, &[go(r, false)], c) } else { fill(img, &[go(r, false), go(r - thick, true)], c) }
}

pub fn badge(img: &mut Tex, x: f32, y: f32, n: usize, size: f32) {
    let s = n.to_string();
    ring(img, x, y, size * 0.78, 99.0, DARK);
    ring(img, x, y, size * 0.68, 99.0, MARK);
    let w = wide(&s, size);
    text(img, x - w * 0.5, y + size * 0.36, size, DARK, &s);
}

pub fn tag(img: &mut Tex, x: i32, y: i32, size: f32, s: &str) {
    let w = wide(s, size);
    rect(img, x, y, (w + size * 0.9) as i32, (size * 1.5) as i32, [24, 27, 33, 205]);
    text(img, x as f32 + size * 0.45, y as f32 + size * 1.1, size, PAPER, s);
}
