use crate::cma::Cma;
use crate::fit_img::{self as im, Shape2, Soup2};
use crate::env::env;
use crate::script::{Core, Tune, run_src};
use crate::stage::{Stage, Tex};
use engine_api::{Value, json};
use engine_core_mesh::v::*;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Instant;

#[derive(Default, Clone)]
pub struct Shot {
    pub photo: String,
    pub outline: Vec<V2>,
    pub view: Option<(f64, f64)>,
    pub corner: Option<[V2; 4]>,
    pub size: V2,
}

pub struct Opts {
    pub shots: Vec<Shot>,
    pub secs: f64,
    pub keep: bool,
    pub libs: crate::pkg::Libs,
}

const GRID: [u32; 2] = [128, 224];
const CAM: usize = 4;

fn build(src: &str, libs: &crate::pkg::Libs, tuned: &BTreeMap<String, f64>) -> Result<(Soup2, Vec<Tune>, Vec<PathBuf>), String> {
    let (reg, ctx) = crate::boot_with(&[]);
    let mut core = Core::new(reg, ctx);
    (core.quiet, core.terse, core.draft, core.bare) = (true, true, true, true);
    core.capture = Some(Vec::new());
    core.tuned = tuned.clone();
    core.libs = libs.clone();
    let core = Rc::new(RefCell::new(core));
    let mut js = env(core.clone())?;
    let done = run_src(&mut js, &core, src);
    let c = core.borrow();
    if !c.libs.missing.is_empty() {
        return Err(json!({"ok": false, "missing": c.libs.missing}).to_string());
    }
    done?;
    Ok((im::soup(c.ctx.get::<Stage>()), c.tunes.clone(), c.libs.sources.keys().cloned().collect()))
}

fn mine(src: &str, used: Vec<PathBuf>) -> Vec<PathBuf> {
    let main = std::path::absolute(src).unwrap_or_else(|_| src.into());
    let home = main.parent().unwrap_or(Path::new("")).to_path_buf();
    let own = |p: &PathBuf| *p != main && p.strip_prefix(&home).is_ok_and(|r| !r.components().any(|c| c.as_os_str() == "node_modules" || c.as_os_str().to_string_lossy().starts_with('.')));
    let more: Vec<PathBuf> = used.into_iter().filter(own).collect();
    [vec![main.clone()], more].concat()
}

pub struct Range {
    pub lo: f64,
    pub hi: f64,
}

impl Range {
    pub fn at(&self, x: f64) -> f64 {
        self.lo + (self.hi - self.lo) * x.clamp(0.0, 1.0)
    }
    pub fn back(&self, v: f64) -> f64 {
        ((v - self.lo) / (self.hi - self.lo).max(1e-12)).clamp(0.0, 1.0)
    }
}

pub fn over(x: &[f64]) -> f64 {
    x.iter().map(|v| (v - v.clamp(0.0, 1.0)).abs()).sum::<f64>()
}

fn look(s: &Soup2, c: &[f64], like: &Shape2) -> Option<im::Fitted> {
    im::draw(s, &im::camera(s, c[0] as f32, c[1] as f32, c[2] as f32), like, c[3] as f32)
}

fn cost(s: &Soup2, c: &[f64], like: &Shape2) -> f64 {
    let odd = ((c[2] - 34.0) / 40.0).powi(2) * 0.02 + (c[3] / 6.0).powi(2) * 0.01;
    look(s, c, like).map_or(9.0, |f| im::score(&f.shape, like).0 as f64) + odd
}

pub fn descend(m: &mut Cma, until: Instant, stall: usize, f: &(dyn Fn(&[f64]) -> f64 + Sync)) -> (f64, Vec<f64>, usize) {
    let mut best = (f64::INFINITY, m.mean.clone());
    let (mut tries, mut idle) = (0, 0);
    while Instant::now() < until && m.width() > 2e-4 && idle < stall {
        let xs = m.ask();
        let ys = crate::par::rows(xs.len() as u32, &|i| f(&xs[i as usize]));
        tries += xs.len();
        let got: Vec<(f64, Vec<f64>)> = ys.into_iter().zip(xs).collect();
        idle += 1;
        for (y, x) in &got {
            if *y < best.0 {
                if *y < best.0 - 2e-4 {
                    idle = 0;
                }
                best = (*y, x.clone());
            }
        }
        m.tell(got);
    }
    (best.0, best.1, tries)
}

fn picture(t: &Tex, like: &Shape2, was: Option<&Shape2>, now: &im::Fitted) -> Tex {
    let s = &now.shape;
    let k = (640 / s.w.max(s.h)).max(2);
    let (w, h) = (s.w * k, s.h * k);
    let mut img = Tex::new((w * 3 + 4) as u32, h as u32, true);
    img.px.fill(255);
    let near = |x: usize, y: usize| t.at((x as u32 * t.w / w as u32).min(t.w - 1), (y as u32 * t.h / h as u32).min(t.h - 1));
    for y in 0..h {
        for x in 0..w {
            let i = y / k * s.w + x / k;
            let p = near(x, y);
            img.put(x as u32, y as u32, if like.edge[i] { [250, 220, 40, 255] } else if like.on[i] { [p[0], p[1], p[2], 255] } else { [p[0] / 2, p[1] / 2, p[2] / 2, 255] });
            let side = |q: &Shape2| q.edge[i];
            let c = if side(s) { [255, 40, 30, 255] } else if was.is_some_and(side) { [40, 140, 255, 255] } else { [p[0] / 2 + 60, p[1] / 2 + 60, p[2] / 2 + 60, 255] };
            img.put((x + w + 2) as u32, y as u32, c);
            let n = now.nrm[i];
            let g = if s.on[i] { (0.25 + 0.7 * dot(n, norm([0.45, 0.75, 0.9])).max(0.0)) * 255.0 } else { 45.0 } as u8;
            img.put((x + w * 2 + 4) as u32, y as u32, [g, g, g, 255]);
        }
    }
    img
}

pub fn stack(l: Vec<Tex>) -> Tex {
    let (w, h) = (l.iter().map(|t| t.w).max().unwrap_or(1), l.iter().map(|t| t.h + 2).sum::<u32>());
    let mut out = Tex::new(w, h, true);
    let mut y0 = 0;
    for t in l {
        for y in 0..t.h {
            for x in 0..t.w {
                out.put(x, y0 + y, t.at(x, y));
            }
        }
        y0 += t.h + 2;
    }
    out
}

fn ranges(c: &[f64]) -> [Range; CAM] {
    [Range { lo: c[0] - 25.0, hi: c[0] + 25.0 }, Range { lo: (c[1] - 18.0).max(-80.0), hi: (c[1] + 18.0).min(85.0) }, Range { lo: 5.0, hi: 75.0 }, Range { lo: -8.0, hi: 8.0 }]
}

fn aim(first: &Soup2, like: &Shape2, view: Option<(f64, f64)>, until: Instant) -> (Vec<f64>, usize) {
    let (yaws, pitches): (Vec<f64>, Vec<f64>) = match view {
        Some((a, e)) => ([-24.0, -12.0, 0.0, 12.0, 24.0].map(|d| a + d).to_vec(), [-14.0, -7.0, 0.0, 7.0, 14.0].map(|d| e + d).to_vec()),
        None => ((-6..=6).map(|k| k as f64 * 15.0).collect(), vec![-10.0, 0.0, 10.0, 22.0, 38.0]),
    };
    let grid: Vec<Vec<f64>> = yaws.iter().flat_map(|y| pitches.iter().flat_map(move |p| [14.0, 34.0, 55.0].map(|f| vec![*y, *p, f, 0.0]))).collect();
    let near = |c: &[f64]| view.map_or(0.0, |(a, e)| (((c[0] - a) / 20.0).powi(2) + ((c[1] - e) / 12.0).powi(2)) * 0.05);
    let costs = crate::par::rows(grid.len() as u32, &|i| cost(first, &grid[i as usize], like) + near(&grid[i as usize]));
    let mut rank: Vec<(f64, Vec<f64>)> = costs.into_iter().zip(grid).collect();
    rank.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut best = rank[0].clone();
    let mut tries = rank.len();
    for (k, start) in rank.iter().take(3).enumerate() {
        let r = ranges(&start.1);
        let x0: Vec<f64> = r.iter().zip(&start.1).map(|(r, v)| r.back(*v)).collect();
        let real = |x: &[f64]| r.iter().zip(x).map(|(r, v)| r.at(*v)).collect::<Vec<f64>>();
        let (y, x, n) = descend(&mut Cma::new(x0, vec![1.0; CAM], 0.15, 16, 11 + k as u64), until, 10, &|x| cost(first, &real(x), like) + near(&real(x)) + over(x));
        tries += n;
        if y < best.0 {
            best = (y, real(&x));
        }
    }
    (best.1, tries)
}

pub fn listed(tunes: &[Tune], tuned: &BTreeMap<String, f64>, edge: &[String]) -> Vec<Value> {
    tunes.iter().map(|t| {
        let v = tuned.get(&t.name).copied().unwrap_or(t.value);
        let step = t.step.unwrap_or_else(|| 10f64.powf(((t.hi - t.lo) / 400.0).log10().floor()));
        let v = if t.step.is_some() { t.lo + ((v - t.lo) / step).round() * step } else { v };
        let s = format!("{:.6}", (v / step).round() * step);
        json!({"name": t.name, "from": t.value, "to": s.parse::<f64>().unwrap_or(v), "lo": t.lo, "hi": t.hi, "edge": edge.contains(&t.name)})
    }).collect()
}

pub fn written(src: &str, list: &[Value]) -> Result<Vec<Value>, String> {
    let (mut code, mut unwritten) = (std::fs::read_to_string(src).unwrap_or_default(), Vec::new());
    for t in list {
        match crate::rewrite::put(&code, t["name"].as_str().unwrap_or_default(), t["to"].as_f64().unwrap_or_default()) {
            Some(s) => code = s,
            None => unwritten.push(t["name"].clone()),
        }
    }
    std::fs::write(src, code).map_err(|e| format!("Cannot write the new values to {src}: {e}"))?;
    Ok(unwritten)
}

pub fn fit(src: &str, o: &Opts, dir: &Path) -> Result<Value, String> {
    if o.shots.iter().any(|s| s.corner.is_some()) {
        return crate::fit_tex::fit(src, o, dir);
    }
    let t0 = Instant::now();
    let mut photos = Vec::new();
    let mut likes: [Vec<Shape2>; 2] = [Vec::new(), Vec::new()];
    for s in &o.shots {
        let bytes = std::fs::read(&s.photo).map_err(|e| format!("Cannot read photo {}: {e}", s.photo))?;
        let i = crate::imgfile::decode(&bytes, Path::new(&s.photo))?;
        let photo = Tex { w: i.w, h: i.h, px: i.px, srgb: true };
        for (k, g) in GRID.iter().enumerate() {
            likes[k].push(im::photo(&photo, *g, &s.outline).map_err(|e| format!("{}: {e}", s.photo))?);
        }
        photos.push(photo);
    }
    let (first, tunes, used) = build(src, &o.libs, &BTreeMap::new())?;
    if first.tris.is_empty() {
        return Err("The script built nothing to compare with the photo".into());
    }
    let one = t0.elapsed().as_secs_f64();
    let share = |k: f64| t0 + std::time::Duration::from_secs_f64(o.secs.max(5.0) * k);
    let mut tries = 0;
    let mut cams: Vec<Vec<f64>> = Vec::new();
    for (k, s) in o.shots.iter().enumerate() {
        let (c, n) = aim(&first, &likes[0][k], s.view, share(0.2 * (k + 1) as f64 / o.shots.len() as f64));
        cams.push(c);
        tries += n;
    }
    let fine = &likes[1];
    let judge = |s: &Soup2, cams: &[Vec<f64>]| -> Option<(Vec<im::Fitted>, f32, f32)> {
        let l: Vec<im::Fitted> = cams.iter().zip(fine).map(|(c, like)| look(s, c, like)).collect::<Option<_>>()?;
        let m: Vec<(f32, f32)> = l.iter().zip(fine).map(|(f, like)| im::score(&f.shape, like)).collect();
        let n = m.len() as f32;
        Some((l, m.iter().map(|x| x.0).sum::<f32>() / n, m.iter().map(|x| x.1).sum::<f32>() / n))
    };
    let before = judge(&first, &cams).ok_or("The model cannot be rendered")?;

    let nt = tunes.len();
    let mut after = None;
    let mut edge: Vec<String> = Vec::new();
    let mut tuned: BTreeMap<String, f64> = BTreeMap::new();
    if nt > 0 {
        let mut r: Vec<Range> = tunes.iter().map(|t| Range { lo: t.lo, hi: t.hi }).collect();
        cams.iter().for_each(|c| r.extend(ranges(c)));
        let x0: Vec<f64> = tunes.iter().map(|t| t.value).chain(cams.iter().flatten().copied()).zip(&r).map(|(v, r)| r.back(v)).collect();
        let n = x0.len();
        let put = |x: &[f64]| -> BTreeMap<String, f64> { tunes.iter().zip(x).zip(&r).map(|((t, v), r)| (t.name.clone(), r.at(*v))).collect() };
        let eyes = |x: &[f64]| -> Vec<Vec<f64>> { x[nt..].iter().zip(&r[nt..]).map(|(v, r)| r.at(*v)).collect::<Vec<_>>().chunks(CAM).map(<[f64]>::to_vec).collect() };
        let f = |x: &[f64], likes: &[Shape2]| -> f64 {
            let Ok((s, ..)) = build(src, &o.libs, &put(x)) else { return 9.0 };
            if s.tris.is_empty() {
                return 9.0;
            }
            let drift = x.iter().zip(&x0).take(nt).map(|(a, b)| (a - b) * (a - b)).sum::<f64>() / nt as f64;
            let hint: f64 = eyes(x).iter().zip(&o.shots).filter_map(|(c, s)| s.view.map(|(a, e)| (((c[0] - a) / 20.0).powi(2) + ((c[1] - e) / 12.0).powi(2)) * 0.05)).sum();
            (eyes(x).iter().zip(likes).map(|(c, like)| cost(&s, c, like)).sum::<f64>() + hint) / likes.len() as f64 + 0.5 * over(x) + 0.01 * drift
        };
        let lambda = (4 + (3.0 * (n as f64).ln()) as usize).max(16);
        let wide: Vec<f64> = (0..n).map(|i| if i < nt { 1.0 } else { 0.4 }).collect();
        let mut best = (f64::INFINITY, x0.clone());
        for (k, sigma) in [0.18, 0.3].into_iter().enumerate() {
            let until = share(0.2 + 0.3 * (k + 1) as f64);
            let (_, x, c) = descend(&mut Cma::new(x0.clone(), wide.clone(), sigma, lambda, 5 + k as u64), until, 22, &|x| f(x, &likes[0]));
            tries += c;
            let y = f(&x, fine);
            if y < best.0 {
                best = (y, x);
            }
        }
        let (y, x, c) = descend(&mut Cma::new(best.1.clone(), wide, 0.04, lambda, 9), share(1.0), 20, &|x| f(x, fine));
        tries += c;
        if y < best.0 {
            best = (y, x);
        }
        let (s, ..) = build(src, &o.libs, &put(&best.1))?;
        let c = eyes(&best.1);
        if let Some(got) = judge(&s, &c).filter(|g| g.1 < before.1) {
            edge = tunes.iter().zip(&best.1).filter(|(_, v)| **v < 0.01 || **v > 0.99).map(|(t, _)| t.name.clone()).collect();
            (tuned, cams, after) = (put(&best.1), c, Some(got));
        }
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("Cannot create {}: {e}", dir.display()))?;
    let pic = dir.join("fit.png");
    let shown = after.as_ref().unwrap_or(&before);
    let rows = photos.iter().enumerate().map(|(k, p)| picture(p, &fine[k], after.is_some().then(|| &before.0[k].shape), &shown.0[k])).collect();
    crate::cmd_io::save_png(&pic, &stack(rows)).map_err(|e| e.msg)?;
    let list = listed(&tunes, &tuned, &edge);
    let (mut unwritten, mut wrote) = (Vec::new(), Vec::new());
    if after.is_some() && !o.keep {
        let mut code: Vec<(PathBuf, String, bool)> = mine(src, used).into_iter().map(|p| { let s = std::fs::read_to_string(&p).unwrap_or_default(); (p, s, false) }).collect();
        for t in &list {
            let (name, to) = (t["name"].as_str().unwrap_or_default(), t["to"].as_f64().unwrap_or_default());
            match code.iter_mut().find_map(|c| crate::rewrite::put(&c.1, name, to).map(|s| (c, s))) {
                Some((c, s)) => (c.1, c.2) = (s, true),
                None => unwritten.push(t["name"].clone()),
            }
        }
        for (p, s, _) in code.iter().filter(|c| c.2) {
            std::fs::write(p, s).map_err(|e| format!("Cannot write the new values to {}: {e}", p.display()))?;
            wrote.push(p.display().to_string());
        }
    }
    let round = |x: f32| (x as f64 * 1000.0).round() / 1000.0;
    let views: Vec<Value> = cams.iter().map(|c| json!({"view": format!("az{:.0}el{:.0}", c[0], c[1]), "fov": c[2].round(), "roll": (c[3] * 10.0).round() / 10.0})).collect();
    Ok(json!({
        "ok": true, "tunes": list, "unwritten": unwritten, "wrote": wrote, "overlap": [round(before.2), round(shown.2)], "cost": [round(before.1), round(shown.1)], "views": views,
        "tries": tries, "ms": (t0.elapsed().as_secs_f64() * 1000.0).round(), "first_ms": (one * 1000.0).round(), "picture": pic.display().to_string(),
    }))
}
