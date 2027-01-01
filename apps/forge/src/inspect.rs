use crate::audit::Issue;
use crate::ink;
use crate::panel::{self, Look};
use crate::reel_out::paste;
use crate::scene::RScene;
use crate::space::World;
use crate::stage::{Stage, Tex};
use crate::view::Mode;
use engine_api::{ApiError, Value, json};
use engine_core_mesh::v::*;
use std::collections::{BTreeMap, HashSet};

pub const SHOW: [&str; 6] = ["persp", "front", "side", "top", "section", "parts"];
const ALL: &str = "persp, front, side, back, left, top, section, explode, parts, depth, normal, wire, uv, zebra (stripes should cross seams smoothly)";
const W: u32 = 1200;
const GAP: u32 = 4;
const CELL: (u32, u32) = (397, 298);
const NEAR: (u32, u32) = (297, 212);
const FOOT: u32 = 58;

pub struct Ask<'a> {
    pub own: Option<Vec<u32>>,
    pub show: Vec<String>,
    pub from: Option<(f32, f32)>,
    pub cut: Value,
    pub lines: &'a BTreeMap<String, String>,
    pub most: usize,
    pub wide: u32,
}

fn core_of(w: &World) -> (V3, V3) {
    let all = dist(w.lo, w.hi);
    let small: Vec<&crate::solid::Put> = w.nodes.iter().map(|n| &n.put).filter(|p| p.size() < all * 0.25).collect();
    let mut by: Vec<(V3, V3)> = Vec::new();
    let mut last = u32::MAX;
    for n in w.nodes.iter().filter(|n| n.put.size() < all * 0.25) {
        if n.name != last {
            by.push((n.put.lo, n.put.hi));
            last = n.name;
        } else if let Some(b) = by.last_mut() {
            *b = (vmin(b.0, n.put.lo), vmax(b.1, n.put.hi));
        }
    }
    if small.len() < 12 {
        return (w.lo, w.hi);
    }
    let pick = |k: usize, hi: bool| {
        let mut l: Vec<f32> = by.iter().map(|b| if hi { b.1[k] } else { b.0[k] }).collect();
        l.sort_by(f32::total_cmp);
        l[if hi { (l.len() * 97 / 100).min(l.len() - 1) } else { l.len() * 3 / 100 }]
    };
    let (lo, hi) = ([0, 1, 2].map(|k| pick(k, false)), [0, 1, 2].map(|k| pick(k, true)));
    if dist(lo, hi) > all * 0.5 { (w.lo, w.hi) } else { ([lo[0], lo[1].max(w.lo[1]), lo[2]], [hi[0], w.nodes.iter().filter(|n| n.put.size() < all * 0.25 && (0..3).step_by(2).all(|k| n.put.lo[k] >= lo[k] && n.put.hi[k] <= hi[k])).map(|n| n.put.hi[1]).fold(hi[1], f32::max), hi[2]]) }
}

fn depth(look: &Look, cam: &crate::cam::Cam, near: f32, w: u32, h: u32) -> Tex {
    let t: Vec<f32> = crate::par::rows(h, &|y| (0..w).map(|x| {
        let (o, d) = cam.ray((x as f32 + 0.5) / w as f32 * 2.0 - 1.0, 1.0 - (y as f32 + 0.5) / h as f32 * 2.0, w as f32 / h as f32);
        look.sc.bvh.closest(o, d, near, 1e9, &mut |t, u, v, _| look.sc.solid_at(t, u, v)).map_or(f32::INFINITY, |h| h.t)
    }).collect::<Vec<_>>()).into_iter().flatten().collect();
    let mut l: Vec<f32> = t.iter().copied().filter(|x| x.is_finite()).collect();
    l.sort_by(f32::total_cmp);
    let (a, b) = if l.is_empty() { (0.0, 1.0) } else { (l[l.len() / 100], l[l.len() * 97 / 100]) };
    let mut out = Tex::new(w, h, true);
    for (i, x) in t.iter().enumerate() {
        let c = if x.is_finite() { (245.0 - 215.0 * ((x - a) / (b - a).max(1e-6)).clamp(0.0, 1.0)) as u8 } else { 12 };
        out.put(i as u32 % w, i as u32 / w, [c, c, c, 255]);
    }
    out
}

fn one(look: &Look, ask: &Ask, name: &str, w: u32, h: u32, marks: &[(usize, V3)]) -> Result<(Tex, Value), ApiError> {
    let aspect = w as f32 / h as f32;
    let e = sub(look.hi, look.lo);
    let m = |x: f32| if x >= 100.0 { format!("{x:.0}") } else if x >= 1.0 { format!("{x:.2}") } else { format!("{x:.3}") };
    let (mut t, cam, title) = match name {
        "persp" | "normal" | "wire" | "uv" | "zebra" | "depth" | "parts" => {
            let (cam, near) = panel::eye(look, ask.from, aspect);
            let t = match name {
                "depth" => depth(look, &cam, near, w, h),
                "parts" => panel::parts(look, &cam, near, w, h),
                n => panel::shaded(look, &cam, near, w, h, if n == "persp" { Mode::Lit } else { Mode::parse(n)? }),
            };
            (t, Some(cam), match name { "persp" => format!("Perspective  W {} H {} D {} m", m(e[0]), m(e[1]), m(e[2])), "depth" => "Depth (near light, far dark)".into(), "parts" => "Parts".into(), "normal" => "Normals".into(), "wire" => "Wireframe".into(), "zebra" => "Zebra".into(), _ => "UV grid".into() })
        }
        "front" | "side" | "right" | "left" | "back" | "top" => {
            let v = if name == "side" { "right" } else { name };
            let (cam, near) = panel::side(v, look.lo, look.hi, aspect);
            let (word, p, q) = match v { "front" => ("Front", e[0], e[1]), "back" => ("Back", e[0], e[1]), "top" => ("Top", e[0], e[2]), "left" => ("Left", e[2], e[1]), _ => ("Side", e[2], e[1]) };
            (panel::shaded(look, &cam, near.max(0.02), w, h, Mode::Lit), Some(cam), format!("{word}  {} × {}", m(p), m(q)))
        }
        "section" => {
            let mut c = ask.cut.clone();
            if c["axis"].is_null() {
                let flat = e[1] < 0.35 * e[0].max(e[2]);
                c = if flat { json!({"axis": "y", "at": look.lo[1] + (e[1] * 0.3).min(1.2)}) } else { json!({"axis": "z"}) };
            }
            let (u, at) = crate::slice::axis(&c, look.lo, look.hi)?;
            let (t, cam) = panel::section(look, None, u, at, w, h);
            (t, Some(cam), format!("Section {} = {}", ["x", "y", "z"][u], m(at)))
        }
        "explode" => {
            let all: Vec<u32> = (0..look.w.nodes.len() as u32).collect();
            (panel::explode(look, ask.own.as_ref().unwrap_or(&all), w, h), None, "Exploded".to_string())
        }
        x => return Err(ApiError::bad_args(format!("Unknown inspection view {x}. Available: {ALL}"))),
    };
    let lens = cam.as_ref().map_or(Value::Null, |c| crate::imprint::lens(&|x, y| c.ray(x, y, aspect)));
    if let Some(cam) = cam.filter(|_| name != "section") {
        let mut put: Vec<[f32; 2]> = Vec::new();
        for (n, at) in marks {
            let Some(mut p) = panel::spot(&cam, *at, w, h) else { continue };
            for k in 0..12 {
                if put.iter().all(|q| (q[0] - p[0]).abs().max((q[1] - p[1]).abs()) >= 17.0) {
                    break;
                }
                p[k % 2] += [18.0, -18.0, -18.0, 18.0][k % 4];
            }
            put.push(p);
            ink::badge(&mut t, p[0], p[1], *n, 12.0);
        }
    }
    Ok((panel::titled(t, &title), lens))
}

fn fit(s: &str, size: f32, most: f32) -> String {
    if ink::wide(s, size) <= most {
        return s.to_string();
    }
    let mut l: Vec<char> = s.chars().collect();
    while l.len() > 3 && ink::wide(&l.iter().collect::<String>(), size) > most - size {
        l.pop();
    }
    l.into_iter().collect::<String>() + "…"
}

pub fn picture(st: &Stage, w: &World, sc: &RScene, shown: &[(Issue, usize)], ask: &Ask) -> Result<(Tex, Vec<Value>), ApiError> {
    let mut cells = Vec::new();
    let (mut lo, mut hi) = ask.own.as_ref().map_or_else(|| core_of(w), |l| crate::ask::span(w, l));
    let pad = dist(lo, hi) * if ask.own.is_some() { 0.04 } else { 0.0 } + 1e-3;
    (lo, hi) = (sub(lo, [pad; 3]), add(hi, [pad; 3]));
    let look = Look { st, w, sc, lo, hi };
    let near: Vec<(usize, &Issue)> = shown.iter().enumerate().map(|(k, i)| (k + 1, &i.0)).filter(|x| x.1.reach > 0.0).take(ask.most).collect();
    let marks: Vec<(usize, V3)> = near.iter().map(|(n, i)| (*n, i.at)).collect();
    let n = ask.show.len().max(1) as u32;
    let wide = if n == 1 && near.is_empty() && ask.wide > 0 { ask.wide.clamp(256, 2048) } else { W };
    let spots: Vec<(u32, u32, u32, u32)> = match n {
        1 => vec![(0, 0, wide - 1, wide * 2 / 3)],
        2 => vec![(0, 0, W / 2 - 2, 450), (W / 2 + 2, 0, W / 2 - 2, 450)],
        _ => {
            let (cw, ch) = CELL;
            let mut l = vec![(0, 0, cw * 2 + GAP, ch * 2 + GAP)];
            let mut free = (0..).map(|k| (k % 3, k / 3)).filter(|(x, y)| *x == 2 || *y > 1);
            (1..n).for_each(|_| if let Some((x, y)) = free.next() { l.push((x * (cw + GAP), y * (ch + GAP), cw, ch)) });
            l
        }
    };
    let top = spots.iter().map(|s| s.1 + s.3).max().unwrap_or(0);
    let rows = near.len().div_ceil(4) as u32;
    let mut img = Tex::new(wide, top + rows * (NEAR.1 + FOOT + GAP), true);
    img.px.chunks_exact_mut(4).for_each(|p| p.copy_from_slice(&[248, 249, 250, 255]));
    for (name, s) in ask.show.iter().zip(&spots) {
        let (t, lens) = one(&look, ask, name, s.2, s.3, &marks)?;
        paste(&mut img, &t, s.0, s.1);
        if !lens.is_null() {
            cells.push(json!({"rect": [s.0, s.1, s.2, s.3], "lens": lens}));
        }
        crate::voice::lap(&format!("image: {name}"));
    }
    let cams = crate::audit_view::best(sc, w, &near.iter().map(|x| x.1).collect::<Vec<_>>(), NEAR.0 as f32 / NEAR.1 as f32);
    for (k, (n, i)) in near.iter().enumerate() {
        let (x, y) = (k as u32 % 4 * (NEAR.0 + GAP), top + GAP + k as u32 / 4 * (NEAR.1 + FOOT + GAP));
        let mut t = crate::audit_view::close(sc, w, i, &cams[k], NEAR.0, NEAR.1);
        ink::badge(&mut t, 17.0, 17.0, *n, 15.0);
        paste(&mut img, &t, x, y);
        let (px, most) = (x as f32 + 4.0, NEAR.0 as f32 - 8.0);
        let who = i.who.first().map_or("", String::as_str);
        let what = match i.kind { "Intersection" => format!("penetrates {} by {}", i.by.as_deref().unwrap_or(""), crate::audit::cm(i.deep)), "Floating" => format!("floating by {}, below: {}", crate::audit::cm(i.deep), i.by.as_deref().unwrap_or("nothing")), k => format!("{k}{}", i.by.as_ref().map_or(String::new(), |b| format!(":{b}"))) };
        ink::text(&mut img, px, (y + NEAR.1) as f32 + 16.0, 14.0, ink::DARK, &fit(who, 14.0, most));
        ink::text(&mut img, px, (y + NEAR.1) as f32 + 33.0, 13.0, [160, 60, 20, 255], &fit(&what, 13.0, most));
        if let Some(l) = ask.lines.get(who) {
            ink::text(&mut img, px, (y + NEAR.1) as f32 + 50.0, 13.0, [70, 90, 130, 255], &fit(l, 13.0, most));
        }
    }
    crate::voice::lap("image: issue close-ups");
    Ok((img, cells))
}

pub fn focus(w: &World, a: &Value) -> Result<Option<Vec<u32>>, ApiError> {
    if a.is_null() { Ok(None) } else { crate::ask::find(w, a).map(Some) }
}

pub fn touching(l: Vec<Issue>, own: &Option<Vec<u32>>) -> Vec<Issue> {
    let Some(own) = own else { return l };
    let own: HashSet<u32> = own.iter().copied().collect();
    l.into_iter().filter(|i| i.hot.iter().flatten().any(|k| own.contains(k))).collect()
}
