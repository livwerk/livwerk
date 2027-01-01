use crate::cma::Cma;
use crate::env::env;
use crate::fit::{Opts, Range, descend, over, stack};
use crate::fit_grain::{self as grain, Patch, Trait};
use crate::script::{Core, Tune, run_src};
use crate::stage::{Stage, Tex};
use engine_api::{Value, json};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};

const MOST: usize = 260;

fn build(src: &str, libs: &crate::pkg::Libs, tuned: &BTreeMap<String, f64>, like: &[Patch]) -> Result<(Vec<Vec<Patch>>, Vec<Tune>), String> {
    let (reg, ctx) = crate::boot_with(&[]);
    let mut core = Core::new(reg, ctx);
    (core.quiet, core.terse, core.draft, core.bare) = (true, true, true, true);
    core.capture = Some(Vec::new());
    core.tuned = tuned.clone();
    core.libs = libs.clone();
    core.asked = json!({"render": false, "patch": like.iter().map(|p| p.cell).fold(f32::MAX, f32::min) * 1000.0});
    let core = Rc::new(RefCell::new(core));
    let mut js = env(core.clone())?;
    run_src(&mut js, &core, src)?;
    js.action("season", "")?;
    let c = core.borrow();
    let st = c.ctx.get::<Stage>();
    Ok((kinds(like).iter().map(|i| grain::made(st, &like[*i])).collect::<Result<_, _>>()?, c.tunes.clone()))
}

fn same(a: &Patch, b: &Patch) -> bool {
    a.w == b.w && a.h == b.h && (a.cell / b.cell - 1.0).abs() < 1e-3
}

fn kinds(like: &[Patch]) -> Vec<usize> {
    (0..like.len()).filter(|i| like.iter().position(|q| same(q, &like[*i])) == Some(*i)).collect()
}

fn told(l: &[Vec<Patch>], of: &[usize]) -> Vec<Trait> {
    let t: Vec<Trait> = l.iter().map(|w| grain::mean(&w.iter().map(grain::traits).collect::<Vec<_>>())).collect();
    of.iter().map(|k| t[*k].clone()).collect()
}

fn beside(l: Vec<Tex>) -> Tex {
    let (w, h) = (l.iter().map(|t| t.w + 6).sum::<u32>(), l.iter().map(|t| t.h).max().unwrap_or(1));
    let mut out = Tex::new(w, h, true);
    out.px.fill(255);
    let mut x0 = 0;
    for t in l {
        (0..t.h).for_each(|y| (0..t.w).for_each(|x| out.put(x0 + x, y, t.at(x, y))));
        x0 += t.w + 6;
    }
    out
}

pub fn fit(src: &str, o: &Opts, dir: &Path) -> Result<Value, String> {
    let t0 = Instant::now();
    let mut like = Vec::new();
    for s in o.shots.iter().filter(|s| s.corner.is_some()) {
        let bytes = std::fs::read(&s.photo).map_err(|e| format!("Cannot read photo {}: {e}", s.photo))?;
        let i = crate::imgfile::decode(&bytes, Path::new(&s.photo))?;
        if s.size.iter().any(|x| *x <= 0.0) {
            return Err(format!("{}: --patch requires --size width,height in meters", s.photo));
        }
        like.push(grain::flat(&Tex { w: i.w, h: i.h, px: i.px, srgb: true }, s.corner.unwrap_or_default(), s.size, MOST).map_err(|e| format!("{}: {e}", s.photo))?);
    }
    let of: Vec<usize> = like.iter().map(|p| kinds(&like).iter().position(|k| same(&like[*k], p)).unwrap_or(0)).collect();
    let want: Vec<Trait> = like.iter().map(grain::traits).collect();
    let (first, tunes) = build(src, &o.libs, &BTreeMap::new(), &like)?;
    let one = t0.elapsed().as_secs_f64();
    let gap = |t: &[Trait]| t.iter().zip(&want).map(|(a, b)| grain::far(a, b)).sum::<f64>() / want.len() as f64;
    let was = told(&first, &of);
    let (mut now, mut shown, mut tries) = (was.clone(), None, 0);
    let mut tuned: BTreeMap<String, f64> = BTreeMap::new();
    let mut edge: Vec<String> = Vec::new();
    if !tunes.is_empty() {
        let r: Vec<Range> = tunes.iter().map(|t| Range { lo: t.lo, hi: t.hi }).collect();
        let x0: Vec<f64> = tunes.iter().zip(&r).map(|(t, r)| r.back(t.value)).collect();
        let put = |x: &[f64]| -> BTreeMap<String, f64> { tunes.iter().zip(x).zip(&r).map(|((t, v), r)| (t.name.clone(), r.at(*v))).collect() };
        let f = |x: &[f64]| -> f64 {
            let drift = x.iter().zip(&x0).map(|(a, b)| (a - b) * (a - b)).sum::<f64>() / x.len() as f64;
            build(src, &o.libs, &put(x), &like).map_or(9.0, |(l, _)| gap(&told(&l, &of))) + 0.5 * over(x) + 0.02 * drift
        };
        let n = x0.len();
        let lambda = (4 + (3.0 * (n as f64).ln()) as usize).max(12);
        let until = |k: f64| t0 + Duration::from_secs_f64(o.secs.max(5.0) * k);
        let mut best = (f(&x0), x0.clone());
        for (k, (sigma, from)) in [(0.3, false), (0.16, true), (0.05, true)].into_iter().enumerate() {
            let start = if from { best.1.clone() } else { x0.clone() };
            let (y, x, c) = descend(&mut Cma::new(start, vec![1.0; n], sigma, lambda, 5 + k as u64), until([0.5, 0.8, 1.0][k]), 16, &f);
            tries += c;
            if y < best.0 {
                best = (y, x);
            }
        }
        let (l, _) = build(src, &o.libs, &put(&best.1), &like)?;
        let t = told(&l, &of);
        if gap(&t) < gap(&was) {
            edge = tunes.iter().zip(&best.1).filter(|(_, v)| **v < 0.01 || **v > 0.99).map(|(t, _)| t.name.clone()).collect();
            (tuned, now, shown) = (put(&best.1), t, Some(l));
        }
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("Cannot create {}: {e}", dir.display()))?;
    let pic = dir.join("fit.png");
    let row = |k: usize| beside([Some(&like[k]), Some(&first[of[k]][0]), shown.as_ref().map(|l| &l[of[k]][0])].into_iter().flatten().map(grain::shown).collect());
    crate::cmd_io::save_png(&pic, &stack((0..like.len()).map(row).collect())).map_err(|e| e.msg)?;
    let list = crate::fit::listed(&tunes, &tuned, &edge);
    let unwritten = if tuned.is_empty() || o.keep { Vec::new() } else { crate::fit::written(src, &list)? };
    let near = |x: f32| (x as f64 * 100.0).round() / 100.0;
    let parts: serde_json::Map<String, Value> = (0..5).map(|i| {
        let of = |t: &[Trait]| near(t.iter().zip(&want).map(|(a, b)| grain::parts(a, b)[i].1).sum::<f32>() / want.len() as f32);
        (grain::parts(&was[0], &want[0])[i].0.to_string(), json!([of(&was), of(&now)]))
    }).collect();
    Ok(json!({"ok": true, "tunes": list, "unwritten": unwritten, "cost": [near(gap(&was) as f32), near(gap(&now) as f32)], "parts": parts, "mm": like.iter().map(|p| near(p.cell * 1000.0)).collect::<Vec<_>>(), "tries": tries, "ms": (t0.elapsed().as_secs_f64() * 1000.0).round(), "first_ms": (one * 1000.0).round(), "picture": pic.display().to_string()}))
}
