use crate::sm::Sm;
use crate::stage::Tex;
use crate::way::{Hint, Way, ways_of};
use engine_core_base::fm;
use engine_core_mesh::noise;
use engine_core_mesh::v::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Brush {
    Draw,
    Inflate,
    Clay,
    Flatten,
    Scrape,
    Fill,
    Smooth,
    Pinch,
    Crease,
    Grab,
    Stamp,
    Noise,
    Mask,
}

pub const BRUSHES: &[(&str, Brush)] = &[("draw", Brush::Draw), ("inflate", Brush::Inflate), ("clay", Brush::Clay), ("flatten", Brush::Flatten), ("scrape", Brush::Scrape), ("fill", Brush::Fill), ("smooth", Brush::Smooth), ("pinch", Brush::Pinch), ("crease", Brush::Crease), ("grab", Brush::Grab), ("stamp", Brush::Stamp), ("noise", Brush::Noise), ("mask", Brush::Mask)];

#[derive(Clone)]
pub enum Profile {
    Smooth,
    Sharp,
    Round,
    Flat,
    Linear,
    Curve(Vec<f32>),
}

impl Profile {
    fn at(&self, d: f32) -> f32 {
        let x = 1.0 - d.clamp(0.0, 1.0);
        let s = |t: f32| { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
        match self {
            Profile::Smooth => s(x),
            Profile::Sharp => x * x * x,
            Profile::Round => fm::sqrtf((1.0 - (1.0 - x) * (1.0 - x)).max(0.0)),
            Profile::Flat => s(x * 3.0),
            Profile::Linear => x,
            Profile::Curve(c) => {
                let t = (1.0 - x) * (c.len() - 1) as f32;
                let i = (t as usize).min(c.len() - 2);
                c[i] + (c[i + 1] - c[i]) * (t - i as f32)
            }
        }
    }
}

#[derive(Clone)]
pub struct Stamp {
    pub tex: std::sync::Arc<Tex>,
    pub up: Option<V3>,
    pub turn: f32,
    pub aspect: f32,
    pub tile: bool,
    pub mid: f32,
}

#[derive(Clone)]
pub struct Stroke {
    pub brush: Brush,
    pub path: Vec<V3>,
    pub r: Vec<f32>,
    pub depth: Vec<f32>,
    pub strength: f32,
    pub profile: Profile,
    pub detail: f32,
    pub ray: Option<V3>,
    pub snap: bool,
    pub through: bool,
    pub mirror: Vec<(usize, f32)>,
    pub mv: V3,
    pub rot: V3,
    pub scale: f32,
    pub iters: u32,
    pub freq: f32,
    pub seed: u32,
    pub pinch: f32,
    pub stamp: Option<Stamp>,
    pub value: f32,
    pub along: Option<V3>,
}

struct Touch {
    v: u32,
    d: f32,
    i: usize,
    t: f32,
    w: f32,
    n: V3,
}

fn region(m: &Sm, w: &Way) -> Vec<u32> {
    let hit: Vec<bool> = m.pos.iter().map(|p| w.inside(*p, 0.0)).collect();
    (0..m.tris.len() as u32).filter(|t| m.tris[*t as usize].iter().any(|v| hit[*v as usize])).collect()
}

fn refine(m: &mut Sm, w: &Way, l: f32, limit: usize) {
    let l2 = (l * 1.35) * (l * 1.35);
    for _ in 0..24 {
        let n = m.split(
            &|m, _, a, b| { let d = sub(m.pos[a as usize], m.pos[b as usize]); dot(d, d) > l2 },
            &|m, t| {
                let p = m.tris[t].map(|v| m.pos[v as usize]);
                let (lo, hi) = (vmin(vmin(p[0], p[1]), p[2]), vmax(vmax(p[0], p[1]), p[2]));
                if (0..3).any(|k| hi[k] < w.lo[k] || lo[k] > w.hi[k]) {
                    return false;
                }
                let c = mul(add(add(p[0], p[1]), p[2]), 1.0 / 3.0);
                let size = p.iter().map(|q| dist(*q, c)).fold(0f32, f32::max);
                let (d, i, _) = w.near(c);
                d * w.r[i].max(1e-9) < w.r[i] * 1.08 + size
            },
            limit,
        );
        if n == 0 {
            break;
        }
        let r = region(m, w);
        m.flips(&r, 35.0);
    }
}

fn touched(m: &Sm, w: &Way, tris: &[u32], o: &Stroke) -> Vec<Touch> {
    let mut nrm: crate::vox::FastMap<u32, V3> = Default::default();
    for &t in tris {
        let f = m.face(t as usize);
        for v in m.tris[t as usize] {
            let e = nrm.entry(v).or_insert([0.0; 3]);
            *e = add(*e, f);
        }
    }
    let mut verts: Vec<(u32, V3)> = nrm.into_iter().map(|(v, n)| (v, norm_or(n, Y))).collect();
    verts.sort_unstable_by_key(|x| x.0);
    let chunk = 2048usize;
    let mut out: Vec<Touch> = crate::par::rows(verts.len().div_ceil(chunk) as u32, &|r| {
        verts[r as usize * chunk..((r as usize + 1) * chunk).min(verts.len())].iter().filter_map(|(v, n)| {
            let (d, i, t) = w.near(m.pos[*v as usize]);
            (d < 1.0).then_some(Touch { v: *v, d, i, t, w: 0.0, n: *n })
        }).collect::<Vec<_>>()
    }).into_iter().flatten().collect();
    if !o.through && !out.is_empty() {
        let slot: crate::vox::FastMap<u32, u32> = out.iter().enumerate().map(|(k, x)| (x.v, k as u32)).collect();
        let mut link: Vec<Vec<u32>> = vec![Vec::new(); out.len()];
        for &t in tris {
            let s = m.tris[t as usize].map(|v| slot.get(&v).copied());
            for k in 0..3 {
                if let (Some(a), Some(b)) = (s[k], s[(k + 1) % 3]) {
                    link[a as usize].push(b);
                    link[b as usize].push(a);
                }
            }
        }
        let mut lead: Vec<(f32, u32)> = vec![(f32::INFINITY, u32::MAX); w.p.len()];
        for (k, x) in out.iter().enumerate() {
            let e = &mut lead[x.i];
            if x.d < e.0 {
                *e = (x.d, k as u32);
            }
        }
        let best = lead.iter().map(|x| x.0).fold(f32::INFINITY, f32::min);
        let mut keep = vec![false; out.len()];
        let mut stack: Vec<u32> = lead.iter().filter(|x| x.1 != u32::MAX && x.0 <= (best * 1.5).max(0.35)).map(|x| x.1).collect();
        stack.iter().for_each(|s| keep[*s as usize] = true);
        while let Some(s) = stack.pop() {
            for &j in &link[s as usize] {
                if !keep[j as usize] {
                    keep[j as usize] = true;
                    stack.push(j);
                }
            }
        }
        let mut k = 0;
        out.retain(|_| {
            k += 1;
            keep[k - 1]
        });
    }
    for x in &mut out {
        x.w = o.profile.at(x.d) * if o.brush == Brush::Mask { 1.0 } else { 1.0 - m.mask[x.v as usize] };
    }
    out
}

fn frames(w: &Way, ts: &[Touch], m: &Sm) -> (Vec<V3>, Vec<V3>) {
    let n = w.p.len();
    let (mut nn, mut cc, mut ww) = (vec![[0f32; 3]; n], vec![[0f32; 3]; n], vec![0f32; n]);
    for x in ts {
        let k = (1.0 - x.d) * (1.0 - x.d) + 1e-4;
        nn[x.i] = madd(nn[x.i], x.n, k);
        cc[x.i] = madd(cc[x.i], sub(m.pos[x.v as usize], w.p[x.i]), k);
        ww[x.i] += k;
    }
    let reach = ((w.big / (w.s[n - 1] / n as f32).max(1e-9)) as usize).clamp(1, n);
    let blur = |v: &[V3], k: &[f32]| -> (Vec<V3>, Vec<f32>) {
        let (mut a, mut b) = (vec![[0f32; 3]; n + 1], vec![0f32; n + 1]);
        for i in 0..n {
            (a[i + 1], b[i + 1]) = (add(a[i], v[i]), b[i] + k[i]);
        }
        (0..n).map(|i| { let (l, h) = (i.saturating_sub(reach), (i + reach + 1).min(n)); (sub(a[h], a[l]), b[h] - b[l]) }).unzip()
    };
    let (ns, _) = blur(&nn, &ww);
    let (cs, k) = blur(&cc, &ww);
    let c = (0..n).map(|i| madd(w.p[i], cs[i], 1.0 / k[i].max(1e-9))).collect();
    (ns.into_iter().map(|x| norm_or(x, Y)).collect(), c)
}

fn stamp_at(s: &Stamp, w: &Way, x: &Touch, n: V3, p: V3) -> f32 {
    let r = w.mix(&w.r, x.i, x.t);
    let t = w.tangent(x.i);
    let up = s.up.unwrap_or(if w.p.len() > 1 && !s.tile { t } else { Y });
    let right = norm_or(cross(up, n), perp(n));
    let up = norm_or(cross(n, right), Y);
    let q = sub(p, w.point(x.i, x.t));
    let size = r * std::f32::consts::SQRT_2;
    let (mut u, mut v) = if s.tile {
        let side = norm_or(cross(n, t), right);
        ((w.mix(&w.s, x.i, x.t) + dot(q, t)) / (size * s.aspect), 0.5 - dot(q, side) / size)
    } else {
        let c = sub(p, w.p[0]);
        let (a, b) = (dot(c, right), dot(c, up));
        let (sn, cs) = (fm::sinf(rad(s.turn)), fm::cosf(rad(s.turn)));
        (0.5 + (a * cs + b * sn) / (size * s.aspect.min(1.0)), 0.5 - (b * cs - a * sn) / (size / s.aspect.max(1.0)))
    };
    if s.tile { u = u.rem_euclid(1.0) } else if !(0.0..=1.0).contains(&u) { return 0.0 }
    if !(0.0..=1.0).contains(&v) {
        return 0.0;
    }
    (u, v) = (u.clamp(0.0, 1.0), v.clamp(0.0, 1.0));
    let c = crate::scene::sample(&s.tex, [u, v]);
    let g = if s.tex.srgb { let b = crate::color::to_byte; (b(c[0]) as f32 + b(c[1]) as f32 + b(c[2]) as f32) / 765.0 } else { (c[0] + c[1] + c[2]) / 3.0 };
    (g - s.mid) * c[3]
}

fn moves(m: &Sm, w: &Way, ts: &[Touch], o: &Stroke, rot: V3, mv: V3) -> Vec<V3> {
    let (ns, cs) = frames(w, ts, m);
    let turn = if rot == [0.0; 3] { None } else { Some(Xf::euler(rot)) };
    let chunk = 4096usize;
    crate::par::rows(ts.len().div_ceil(chunk) as u32, &|r| {
        ts[r as usize * chunk..((r as usize + 1) * chunk).min(ts.len())].iter().map(|x| {
            let p = m.pos[x.v as usize];
            let n = o.along.unwrap_or(ns[x.i]);
            let depth = w.mix(&w.d, x.i, x.t);
            let q = w.point(x.i, x.t);
            let side = |k: f32| { let e = sub(q, p); mul(sub(e, mul(n, dot(e, n))), k) };
            let plane = dot(sub(cs[x.i], p), n);
            match o.brush {
                Brush::Draw => mul(n, depth * x.w),
                Brush::Inflate => mul(x.n, depth * x.w),
                Brush::Clay => {
                    let h = plane + depth;
                    if h * depth > 0.0 { mul(n, h * o.profile.at(x.d * x.d) * o.strength * (1.0 - m.mask[x.v as usize])) } else { [0.0; 3] }
                }
                Brush::Flatten => mul(n, (plane + depth) * x.w * o.strength),
                Brush::Scrape => mul(n, (plane + depth).min(0.0) * x.w * o.strength),
                Brush::Fill => mul(n, (plane + depth).max(0.0) * x.w * o.strength),
                Brush::Pinch => side(x.w * o.strength * 0.8),
                Brush::Crease => add(mul(n, depth * x.w), side((x.w * o.pinch).min(0.95))),
                Brush::Grab => {
                    let c = w.p[w.p.len() / 2];
                    let mut e = mul(sub(p, c), o.scale);
                    if let Some(t) = turn {
                        e = t.dir(e);
                    }
                    mul(add(sub(add(c, e), p), mv), x.w)
                }
                Brush::Stamp => o.stamp.as_ref().map_or([0.0; 3], |s| mul(n, stamp_at(s, w, x, n, p) * depth * (1.0 - m.mask[x.v as usize]))),
                Brush::Noise => mul(x.n, noise::fbm(mul(p, o.freq), 4, 2.0, 0.5, o.seed) * depth * x.w * 2.0),
                Brush::Smooth | Brush::Mask => [0.0; 3],
            }
        }).collect::<Vec<_>>()
    }).into_iter().flatten().collect()
}

pub fn smooth(m: &mut Sm, tris: &[u32], ws: &crate::vox::FastMap<u32, f32>, iters: u32, tangential: bool) {
    let verts: Vec<u32> = { let mut v: Vec<u32> = ws.keys().copied().collect(); v.sort_unstable(); v };
    let slot: crate::vox::FastMap<u32, u32> = verts.iter().enumerate().map(|(i, v)| (*v, i as u32)).collect();
    for _ in 0..iters {
        let mut sum = vec![([0f32; 3], 0f32, [0f32; 3], 0i32); verts.len()];
        for &t in tris {
            let tri = m.tris[t as usize];
            let f = m.face(t as usize);
            for k in 0..3 {
                if let Some(s) = slot.get(&tri[k]) {
                    let e = &mut sum[*s as usize];
                    let (a, b) = (m.pos[tri[(k + 1) % 3] as usize], m.pos[tri[(k + 2) % 3] as usize]);
                    e.0 = add(e.0, add(a, b));
                    e.1 += 2.0;
                    e.2 = add(e.2, f);
                }
            }
        }
        for (v, (s, n, f, _)) in verts.iter().zip(sum) {
            if n > 0.0 {
                let p = m.pos[*v as usize];
                let mut e = sub(mul(s, 1.0 / n), p);
                if tangential {
                    let u = norm_or(f, Y);
                    e = sub(e, mul(u, dot(e, u)));
                }
                m.pos[*v as usize] = madd(p, e, ws[v]);
            }
        }
    }
}

pub fn together(m: &mut Sm, list: &[Stroke], h: &Hint, limit: usize, melt: u32) -> Vec<usize> {
    let all: Vec<Vec<(Way, V3, V3)>> = list.iter().map(|o| ways_of(o, h)).collect();
    for (o, ways) in list.iter().zip(&all).filter(|(o, _)| o.detail > 0.0) {
        ways.iter().for_each(|(w, _, _)| refine(m, w, o.detail, limit));
    }
    let nrm = m.normals();
    let n = m.pos.len();
    let (mut up, mut down, mut free) = (vec![0f32; n], vec![0f32; n], vec![[0f32; 3]; n]);
    let mut hit = vec![false; n];
    let mut count = Vec::new();
    for (o, ways) in list.iter().zip(&all) {
        let mut c = 0;
        for (w, mv, rot) in ways {
            let tris = region(m, w);
            let ts = touched(m, w, &tris, o);
            c += ts.len();
            for (x, d) in ts.iter().zip(moves(m, w, &ts, o, *rot, *mv)) {
                let v = x.v as usize;
                let k = dot(d, nrm[v]);
                hit[v] = true;
                if k >= 0.0 { up[v] = up[v].max(k) + up[v].min(k) * 0.12 } else { down[v] = down[v].min(k) + down[v].max(k) * 0.12 }
                free[v] = madd(free[v], sub(d, mul(nrm[v], k)), 0.6);
            }
        }
        count.push(c);
    }
    for v in 0..n {
        m.pos[v] = add(madd(m.pos[v], nrm[v], up[v] + down[v]), free[v]);
    }
    let tris: Vec<u32> = (0..m.tris.len() as u32).filter(|t| m.tris[*t as usize].iter().any(|v| hit[*v as usize])).collect();
    m.flips(&tris, 40.0);
    let ws: crate::vox::FastMap<u32, f32> = (0..n as u32).filter(|v| hit[*v as usize]).map(|v| (v, 0.5 * (1.0 - m.mask[v as usize]))).collect();
    smooth(m, &tris, &ws, 3, true);
    smooth(m, &tris, &ws, melt, false);
    count
}

pub fn apply(m: &mut Sm, o: &Stroke, h: &Hint, limit: usize) -> usize {
    let ways = ways_of(o, h);
    let mut total: crate::vox::FastMap<u32, (V3, f32)> = Default::default();
    if o.detail > 0.0 {
        ways.iter().for_each(|(w, _, _)| refine(m, w, o.detail, limit));
    }
    let mut hit = 0;
    for (w, mv, rot) in &ways {
        let tris = region(m, w);
        let ts = touched(m, w, &tris, o);
        hit += ts.len();
        match o.brush {
            Brush::Mask => ts.iter().for_each(|x| { let k = &mut m.mask[x.v as usize]; *k = (*k + (o.value - *k) * x.w).clamp(0.0, 1.0) }),
            Brush::Smooth => {
                let ws = ts.iter().map(|x| (x.v, (x.w * o.strength).clamp(0.0, 1.0) * 0.8)).collect();
                smooth(m, &tris, &ws, o.iters, false);
            }
            _ => {
                for (x, d) in ts.iter().zip(moves(m, w, &ts, o, *rot, *mv)) {
                    let k = x.w.max(1e-4);
                    let e = total.entry(x.v).or_insert(([0.0; 3], 0.0));
                    *e = (madd(e.0, d, k), e.1 + k);
                }
            }
        }
    }
    for (v, (d, k)) in total {
        m.pos[v as usize] = madd(m.pos[v as usize], d, 1.0 / k);
    }
    if !matches!(o.brush, Brush::Mask | Brush::Smooth) && o.detail > 0.0 {
        for (w, _, _) in &ways {
            let tris = region(m, w);
            m.flips(&tris, 40.0);
            let ws = touched(m, w, &tris, o).iter().map(|x| (x.v, 0.35 * (1.0 - x.d))).collect();
            smooth(m, &tris, &ws, 2, true);
        }
    }
    hit
}
