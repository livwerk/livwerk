use crate::ask::{r, rv, span};
use crate::ink;
use crate::panel::{self, Look};
use crate::reel_out::paste;
use crate::scene::RScene;
use crate::script::Core;
use crate::space::World;
use crate::stage::{Stage, Tex};
use crate::view::Mode;
use engine_api::{ApiError, Value, json};
use engine_core_mesh::v::*;
use std::collections::{BTreeMap, HashSet};

const W: u32 = 1200;
const GAP: u32 = 4;
const MOST: usize = 24;

struct Shot {
    title: String,
    lo: V3,
    hi: V3,
    from: (f32, f32),
}

fn leaf(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}

fn best(core: &Core, at: V3, wide: f32) -> (f32, f32) {
    let b = crate::feel::scene(core);
    let all = (0..12).flat_map(|i| [18.0f32, 42.0].map(|el| (i as f32 * 30.0, el)));
    all.map(|(az, el)| {
        let d = [az.to_radians().sin() * el.to_radians().cos(), el.to_radians().sin(), az.to_radians().cos() * el.to_radians().cos()];
        let open = (0..9).filter(|k| { let o = add(at, [(k % 3 - 1) as f32 * wide * 0.3, (k / 3 - 1) as f32 * wide * 0.3, 0.0]); b.cast(madd(o, d, wide * 0.08), d, wide * 40.0).is_none() }).count();
        (open as f32 + if (az - 30.0).abs() < 1.0 { 0.5 } else { 0.0 } - (el - 18.0) * 0.01, (az, el))
    }).max_by(|a, b| a.0.total_cmp(&b.0)).map_or((30.0, 20.0), |x| x.1)
}

fn grown(lo: V3, hi: V3, k: f32, least: f32) -> (V3, V3) {
    let (c, h) = (mul(add(lo, hi), 0.5), mul(sub(hi, lo), 0.5 * k).map(|x| x.max(least).max(dist(lo, hi) * 0.18 * (k - 1.0))));
    (sub(c, h), add(c, h))
}

fn plan(core: &Core, w: &World, a: &Value, own: Option<&[u32]>) -> Result<Vec<Shot>, ApiError> {
    let all = dist(w.lo, w.hi);
    let inside: Option<HashSet<u32>> = own.map(|l| l.iter().copied().collect());
    let mine = |i: u32| inside.as_ref().is_none_or(|s| s.contains(&i));
    let mut out = Vec::new();
    if a["contacts"] == true {
        let mut seen: BTreeMap<(String, String), usize> = BTreeMap::new();
        for (x, y, m) in w.meets().iter().filter(|m| mine(m.0) || mine(m.1)) {
            let (p, q) = (w.name(*x as usize), w.name(*y as usize));
            let key = |s: &str| s.split('.').map(crate::space::bare).collect::<Vec<_>>().join(".");
            let n = seen.entry((key(p), key(q))).or_default();
            *n += 1;
            if *n > 1 || p == q {
                continue;
            }
            let (a, b) = (&w.nodes[*x as usize].put, &w.nodes[*y as usize].put);
            let (lo, hi) = (vmax(a.lo, b.lo), vmin(a.hi, b.hi));
            let at = mul(add(lo, hi), 0.5);
            let wide = (dist(lo, hi) * 0.8).max(a.size().min(b.size()) * 0.4).clamp(all * 0.004, all * 0.5);
            out.push(Shot { title: format!("{} and {}: {}", leaf(p), leaf(q), if m.deep > 1e-4 { format!("{} deep", crate::audit::cm(m.deep)) } else { "touching".into() }), lo: sub(at, [wide * 0.5; 3]), hi: add(at, [wide * 0.5; 3]), from: best(core, at, wide) });
        }
        if out.is_empty() {
            return Err(ApiError::not_found("No parts touch each other"));
        }
    } else if let Some(n) = a["smallest"].as_u64() {
        let mut by: BTreeMap<String, Vec<u32>> = BTreeMap::new();
        (0..w.nodes.len() as u32).filter(|i| mine(*i)).for_each(|i| by.entry(w.name(i as usize).split('.').map(crate::space::bare).collect::<Vec<_>>().join(".")).or_default().push(i));
        let mut l: Vec<(f32, String, u32, usize)> = by.into_iter().map(|(k, l)| { let i = *l.iter().min_by(|a, b| w.nodes[**a as usize].put.size().total_cmp(&w.nodes[**b as usize].put.size())).unwrap_or(&0); (w.nodes[i as usize].put.size(), k, i, l.len()) }).collect();
        l.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (size, k, i, many) in l.into_iter().take(n as usize) {
            let p = &w.nodes[i as usize].put;
            let (lo, hi) = grown(p.lo, p.hi, 2.2, all * 1e-3);
            out.push(Shot { title: format!("{}{} {}", leaf(&k), if many > 1 { format!("×{many}") } else { String::new() }, crate::audit::cm(size)), lo, hi, from: best(core, p.mid(), size * 2.0) });
        }
    } else {
        let l = crate::ask::find(w, &a["focus"])?;
        let (lo, hi) = span(w, &l);
        let n = a["views"].as_u64().unwrap_or(4).clamp(1, 12) as usize;
        let (first, _) = best(core, mul(add(lo, hi), 0.5), dist(lo, hi));
        let (lo2, hi2) = grown(lo, hi, 1.12, all * 1e-3);
        for k in 0..n {
            let (az, el) = if n >= 4 && k == n - 1 { (first, 72.0) } else { (first + 360.0 * k as f32 / (if n >= 4 { n - 1 } else { n }) as f32, 18.0) };
            out.push(Shot { title: format!("{} {az:.0}°, elevation {el:.0}°", leaf(&w.sum(&l))), lo: lo2, hi: hi2, from: (az % 360.0, el) });
        }
    }
    Ok(out)
}

pub fn shots(core: &Core, w: &World, sc: &RScene, a: &Value, own: Option<&[u32]>) -> Result<(Tex, Vec<Value>), ApiError> {
    let st = core.ctx.get::<Stage>();
    let l = plan(core, w, a, own)?;
    let more = l.len().saturating_sub(MOST);
    let n = l.len().min(MOST);
    let cols = if n == 1 { 1 } else if n <= 4 { 2 } else { 4 };
    let (cw, ch) = ((W - GAP * (cols - 1)) / cols, (W - GAP * (cols - 1)) / cols * 3 / 4);
    let rows = (n as u32).div_ceil(cols);
    let mut img = Tex::new(W, rows * (ch + GAP) - GAP + if more > 0 { 26 } else { 0 }, true);
    img.px.fill(250);
    let mut cells = Vec::new();
    for (k, s) in l.iter().take(n).enumerate() {
        let (x, y) = (k as u32 % cols * (cw + GAP), k as u32 / cols * (ch + GAP));
        let look = Look { st, w, sc, lo: s.lo, hi: s.hi };
        let asp = cw as f32 / ch as f32;
        let (cam, _) = panel::eye(&look, Some(s.from), asp);
        let near = dist(s.lo, s.hi) * 0.02;
        paste(&mut img, &panel::titled(panel::shaded(&look, &cam, near, cw, ch, Mode::Lit), &s.title), x, y);
        cells.push(json!({"rect": [x, y, cw, ch], "lens": crate::imprint::lens(&|x, y| cam.ray(x, y, asp))}));
    }
    if more > 0 {
        ink::text(&mut img, 8.0, (rows * (ch + GAP)) as f32 + 16.0, 15.0, ink::DARK, &format!("{more} more not shown. Name a part: inspect <script> <part> --contacts"));
    }
    Ok((img, cells))
}

pub fn cast(core: &Core, w: &World, a: &Value) -> Value {
    let b = crate::feel::scene(core);
    let far = dist(w.lo, w.hi) * 50.0 + 100.0;
    let l = a["rays"].as_array().cloned().unwrap_or_default();
    let v = |x: &Value, i: usize| [0, 1, 2].map(|k| x[i + k].as_f64().unwrap_or(0.0) as f32);
    let got = crate::par::rows(l.len() as u32, &|i| {
        let (o, d) = (v(&l[i as usize], 0), v(&l[i as usize], 3));
        b.cast(o, d, far).map(|(t, n, i)| (madd(o, d, t), n, b.names[b.name[i as usize] as usize].clone(), t))
    });
    json!(got.into_iter().map(|h| h.map_or(Value::Null, |(p, n, who, t)| json!({"at": rv(p), "normal": rv(n), "who": who, "far": r(t)}))).collect::<Vec<_>>())
}
