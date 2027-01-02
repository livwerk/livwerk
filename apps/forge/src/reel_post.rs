use crate::args;
use crate::stage::Tex;
use engine_api::{ApiError, Value};
use std::path::{Path, PathBuf};

pub struct Sub {
    pub path: String,
    pub at: f32,
    pub secs: f32,
    pub fade: f32,
}

#[derive(Default)]
pub struct Post {
    pub size: Option<(u32, u32)>,
    pub cube: Option<String>,
    pub vignette: f32,
    pub grain: f32,
    pub titles: Vec<Sub>,
    pub score: Option<String>,
    pub left: Vec<PathBuf>,
}

fn lin(c: f32) -> f32 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

fn coded(c: f32) -> f32 {
    if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }
}

fn grade(g: &Value, c: [f32; 3]) -> [f32; 3] {
    let f = |k: &str, d: f32| args::f(g, k, d);
    let three = |k: &str, d: f32| -> [f32; 3] { match &g[k] { Value::Array(l) if l.len() == 3 => [0, 1, 2].map(|i| l[i].as_f64().unwrap_or(d as f64) as f32), v => [v.as_f64().unwrap_or(d as f64) as f32; 3] } };
    let (warm, tint, gain) = (f("warmth", 0.0), f("tint", 0.0), 2f32.powf(f("exposure", 0.0)));
    let balance = [1.0 + 0.22 * warm + 0.05 * tint, 1.0 - 0.09 * tint, 1.0 - 0.26 * warm + 0.05 * tint];
    let (lift, gamma, high) = (three("lift", 0.0), three("gamma", 1.0), three("gain", 1.0));
    let (shade, light) = (three("shadows", 0.0), three("highlights", 0.0));
    let x: [f32; 3] = [0, 1, 2].map(|i| coded((lin(c[i]) * gain * balance[i]).clamp(0.0, 1.0)));
    let y = 0.2126 * x[0] + 0.7152 * x[1] + 0.0722 * x[2];
    let (dark, bright) = ((1.0 - y).powi(3), y * y);
    let (contrast, rich) = (f("contrast", 1.0), f("saturation", 1.0));
    let curve = |v: f32| {
        let p = 0.42;
        if v < p { p * (v / p).max(0.0).powf(contrast) } else { 1.0 - (1.0 - p) * ((1.0 - v) / (1.0 - p)).max(0.0).powf(contrast) }
    };
    let out = [0, 1, 2].map(|i| {
        let v = (x[i] + shade[i] * dark + light[i] * bright) * high[i];
        let v = v + lift[i] * (1.0 - v);
        curve(v.clamp(0.0, 1.0).powf(1.0 / gamma[i].max(0.05)))
    });
    let y = 0.2126 * out[0] + 0.7152 * out[1] + 0.0722 * out[2];
    out.map(|v| (y + (v - y) * rich).clamp(0.0, 1.0))
}

fn cube(g: &Value) -> String {
    const N: usize = 33;
    let mut s = format!("LUT_3D_SIZE {N}\n");
    for i in 0..N * N * N {
        let c = [i % N, i / N % N, i / N / N].map(|k| k as f32 / (N - 1) as f32);
        let o = grade(g, c);
        s += &format!("{:.6} {:.6} {:.6}\n", o[0], o[1], o[2]);
    }
    s
}

fn lettering(t: &Value, (w, h): (u32, u32)) -> Result<Tex, ApiError> {
    let file = match t["font"].as_str() { Some(_) => { let p = args::path(t, "font")?; std::fs::read(&p).map_err(|e| crate::cmd_io::io_err("read font", &p, e))? } None => Vec::new() };
    let own = if file.is_empty() { Vec::new() } else { vec![crate::ttf::Font::parse(&file).map_err(|e| ApiError::new("bad_file", format!("Cannot use the font: {e}. Use a TrueType file (.ttf)")))?] };
    let fonts = if own.is_empty() { crate::ink::fonts() } else { own.as_slice() };
    let lines: Vec<&str> = args::s(t, "text", "").split('\n').collect();
    let size = args::f(t, "size", 0.06) * h as f32;
    let (gap, track) = (args::f(t, "leading", 1.3) * size, args::f(t, "spacing", 0.0) * size);
    let at = args::floats(t, "place");
    let (x, y) = (at.first().copied().unwrap_or(0.5) * w as f32, at.get(1).copied().unwrap_or(0.5) * h as f32);
    let color = args::floats(t, "color");
    let c = [0, 1, 2].map(|i| (coded(color.get(i).copied().unwrap_or(1.0)) * 255.0 + 0.5) as u8);
    let bold = args::f(t, "bold", 0.0) * size * 0.03;
    let long = |s: &str| crate::ink::wide_in(fonts, s, size) + track * (s.chars().count().max(1) - 1) as f32;
    let share = match args::s(t, "align", "center") { "left" => 0.0, "right" => 1.0, _ => 0.5 };
    let mut ink = Tex::new(w, h, true);
    (3..ink.px.len()).step_by(4).for_each(|i| ink.px[i] = 255);
    for (k, s) in lines.iter().enumerate() {
        let mut pen = x - long(s) * share;
        let base = y + gap * (k as f32 - (lines.len() - 1) as f32 * 0.5) + size * 0.35;
        for ch in s.chars() {
            let mut buf = [0u8; 4];
            let one: &str = ch.encode_utf8(&mut buf);
            let steps = (bold * 2.0).ceil() as i32;
            for d in -steps..=steps {
                let off = if steps > 0 { bold * d as f32 / steps as f32 } else { 0.0 };
                crate::ink::text_in(fonts, &mut ink, (pen + off, base), size, [255; 4], one);
            }
            pen += crate::ink::wide_in(fonts, one, size) + track;
        }
    }
    let soft = args::f(t, "shadow", 0.0);
    let cover: Vec<f32> = ink.px.chunks_exact(4).map(|p| p[0] as f32 / 255.0).collect();
    let halo = if soft > 0.0 { blur(&cover, w as usize, h as usize, (size * 0.16).max(1.0) as usize) } else { vec![0.0; cover.len()] };
    ink.px = cover.iter().zip(halo).flat_map(|(a, s)| {
        let under = (s * soft).min(1.0) * (1.0 - a);
        let all = a + under;
        let k = if all > 0.0 { a / all } else { 1.0 };
        [(c[0] as f32 * k) as u8, (c[1] as f32 * k) as u8, (c[2] as f32 * k) as u8, (all * 255.0 + 0.5) as u8]
    }).collect();
    Ok(ink)
}

fn blur(l: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let mut a = l.to_vec();
    for _ in 0..3 {
        for (many, count, step, row) in [(h, w, 1usize, w), (w, h, w, 1usize)] {
            for k in 0..many {
                let line: Vec<f32> = (0..count).map(|i| a[k * row + i * step]).collect();
                let mut sum: f32 = line.iter().take(r + 1).sum();
                for i in 0..count {
                    a[k * row + i * step] = sum / (2 * r + 1) as f32;
                    sum += line.get(i + r + 1).copied().unwrap_or(0.0) - if i >= r { line[i - r] } else { 0.0 };
                }
            }
        }
    }
    a
}

impl Post {
    pub fn read(a: &Value, dir: &Path, secs: f32) -> Result<Post, ApiError> {
        let size = args::floats(a, "size");
        let (w, h) = (size.first().map_or(1280, |x| *x as u32), size.get(1).map_or(720, |x| *x as u32));
        let mut out = Post { size: Some((w, h)), vignette: args::f(&a["grade"], "vignette", 0.0), grain: args::f(&a["grade"], "grain", 0.0), ..Post::default() };
        let mut left = Vec::new();
        let mut keep = |name: String| { let p = dir.join(&name); left.push(p.clone()); (name, p) };
        if a["grade"].is_object() {
            let (name, p) = keep("film.grade.cube".into());
            std::fs::write(&p, cube(&a["grade"])).map_err(|e| crate::cmd_io::io_err("write grade", &p, e))?;
            out.cube = Some(name);
        }
        for (i, t) in a["titles"].as_array().into_iter().flatten().enumerate() {
            let (name, p) = keep(format!("film.title{i}.png"));
            crate::cmd_io::save_png(&p, &lettering(t, (w, h))?)?;
            out.titles.push(Sub { path: name, at: args::f(t, "at", 0.0), secs: args::f(t, "for", 2.0), fade: args::f(t, "fade", 0.4) });
        }
        if a["score"].as_array().is_some_and(|l| !l.is_empty()) {
            let (name, p) = keep("film.score.wav".into());
            crate::tune::save(&a["score"], secs as f64, &p)?;
            out.score = Some(name);
        }
        out.left = left;
        Ok(out)
    }

    pub fn paints(&self) -> bool {
        self.cube.is_some() || self.vignette > 0.0 || self.grain > 0.0 || !self.titles.is_empty()
    }

    pub fn chain(&self, last: &str, first: usize, secs: f32, fps: f32) -> (String, String) {
        let mut g = format!("[{last}]format=gbrp16le");
        if let Some(c) = &self.cube {
            g += &format!(",lut3d=file={c}:interp=tetrahedral");
        }
        if self.vignette > 0.0 {
            g += &format!(",format=yuv444p,vignette=angle={:.3}:dither=1", self.vignette.min(1.0) * 0.9);
        }
        if self.grain > 0.0 {
            g += &format!(",format=yuv444p,noise=c0s={:.0}:c0f=t+u", self.grain.min(1.0) * 24.0);
        }
        g += "[g0];";
        let mut name = "g0".to_string();
        for (i, t) in self.titles.iter().enumerate() {
            let (long, next) = (t.secs.min(secs - t.at).max(0.05), format!("g{}", i + 1));
            g += &format!("[{}:v]trim=duration={long:.3},fps={fps},format=rgba,fade=t=in:st=0:d={f:.3}:alpha=1,fade=t=out:st={:.3}:d={f:.3}:alpha=1,setpts=PTS-STARTPTS+{:.3}/TB[t{i}];[{name}][t{i}]overlay=eof_action=pass:format=auto[{next}];", first + i, (long - t.fade).max(0.0), t.at, f = t.fade.max(0.001));
            name = next;
        }
        (g, name)
    }
}
