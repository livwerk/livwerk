use crate::quant::Src;
use crate::sight::{Eye, Shots, Skin};
use crate::split::Tri;
use engine_assets::lod_vis::Gate;
use glam::Vec3;
use meshopt::{SimplifyOptions, SimplifyVertex, VertexDataAdapter};
use std::collections::{HashMap, HashSet};

const TURN: [f32; 5] = [0.03, 0.08, 0.16, 0.3, 0.7];
const SLIDE: [f32; 2] = [1.5, 10.0];
const PROBES: usize = 2500;
const MORE: f32 = 1.1;
const LOOSE: f32 = 1.35;
const FROM_TOP: f32 = 0.35;
const WORTH: f32 = 0.97;
const BACK: f64 = 1000.0;

pub struct Told {
    pub level: usize,
    pub tris: [usize; 2],
    pub gap: [f32; 2],
    pub own: usize,
}

struct Body {
    flat: Vec<f32>,
    attrs: Vec<f32>,
    same: Vec<u32>,
    scale: f32,
    rim: HashSet<u32>,
    span: f32,
}

fn flat(t: &[Tri]) -> Vec<u32> {
    t.iter().flatten().copied().collect()
}

fn tris(i: &[u32]) -> Vec<Tri> {
    i.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect()
}

impl Body {
    fn new(src: &Src) -> Option<Body> {
        let flat: Vec<f32> = src.pos.iter().flatten().copied().collect();
        let adapter = VertexDataAdapter::new(meshopt::typed_to_bytes(&flat), 12, 0).ok()?;
        let (same, scale) = (meshopt::generate_position_remap(&adapter), meshopt::simplify_scale(&adapter));
        let mut edge: HashMap<(u32, u32), i32> = HashMap::new();
        for t in &src.levels[0] {
            for k in 0..3 {
                let (a, b) = (same[t[k] as usize], same[t[(k + 1) % 3] as usize]);
                *edge.entry((a.min(b), a.max(b))).or_default() += 1;
            }
        }
        let rim = edge.into_iter().filter(|e| e.1 == 1).flat_map(|e| [e.0.0, e.0.1]).collect();
        let attrs = (0..src.pos.len()).flat_map(|i| {
            let (n, u, c) = (src.nrm[i], src.uv[i], src.color[i].map(|x| x as f32 / 255.0));
            [n[0], n[1], n[2], u[0], u[1], c[0], c[1], c[2]]
        }).collect();
        let (mut skin, mut map) = (0.0f64, 0.0f64);
        for t in &src.levels[0] {
            let [a, b, c] = t.map(|i| Vec3::from(src.pos[i as usize]));
            let [u, v, w] = t.map(|i| glam::Vec2::from(src.uv[i as usize]));
            skin += (b - a).cross(c - a).length() as f64;
            map += (v - u).perp_dot(w - u).abs() as f64;
        }
        let span = if map > 0.0 { (skin / map).sqrt() as f32 / scale.max(1e-9) } else { 0.0 };
        Some(Body { flat, attrs, same, scale, rim, span })
    }

    fn pinned(&self, l: &[Tri]) -> bool {
        let kept: HashSet<u32> = l.iter().flatten().map(|v| self.same[*v as usize]).filter(|v| self.rim.contains(v)).collect();
        !self.rim.is_empty() && kept.len() * 10 >= self.rim.len() * 8
    }

    fn shrink(&self, from: &[u32], want: usize, turn: f32, slide: f32, pin: bool) -> Option<Vec<Tri>> {
        let adapter = VertexDataAdapter::new(meshopt::typed_to_bytes(&self.flat), 12, 0).ok()?;
        let guard: Vec<SimplifyVertex> = self.same.iter().map(|s| if pin && self.rim.contains(s) { SimplifyVertex::Lock } else { SimplifyVertex::None }).collect();
        let mut opt = SimplifyOptions::Prune;
        if pin {
            opt |= SimplifyOptions::LockBorder;
        }
        let slide = slide * self.span;
        let weights = [turn, turn, turn, slide, slide, 0.5, 0.5, 0.5];
        Some(tris(&meshopt::simplify_with_attributes_and_locks(from, &adapter, &self.attrs, &weights, 8 * 4, &guard, want * 3, 1.0, opt, None)))
    }
}

pub fn nearest(p: Vec3, [a, b, c]: [Vec3; 3]) -> f32 {
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return ap.length_squared();
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return bp.length_squared();
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return (ap - ab * (d1 / (d1 - d3))).length_squared();
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return cp.length_squared();
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return (ap - ac * (d2 / (d2 - d6))).length_squared();
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 >= d3 && d5 >= d6 {
        return (bp - (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6)))).length_squared();
    }
    let k = 1.0 / (va + vb + vc);
    (ap - ab * (vb * k) - ac * (vc * k)).length_squared()
}

fn drift(src: &Src, n: usize, l: &[Tri]) -> [f32; 2] {
    let used: Vec<u32> = { let mut s: Vec<u32> = src.levels[0].iter().flatten().copied().filter(|v| (*v as usize) < n).collect(); s.sort_unstable(); s.dedup(); s };
    let faces: Vec<[Vec3; 3]> = l.iter().map(|t| t.map(|i| src.pos[i as usize].into())).collect();
    let mut far: Vec<f32> = used.iter().step_by((used.len() / PROBES).max(1)).map(|v| {
        let p = Vec3::from(src.pos[*v as usize]);
        faces.iter().map(|f| nearest(p, *f)).fold(f32::MAX, f32::min).sqrt()
    }).collect();
    far.sort_by(f32::total_cmp);
    if far.is_empty() { [0.0; 2] } else { [far[far.len() / 2], far[far.len() * 98 / 100]] }
}

fn refit(src: &Src, fine: &[Tri], coarse: &[Tri]) -> Vec<(u32, [f32; 3])> {
    let used: HashSet<u32> = coarse.iter().flatten().copied().collect();
    let mut used: Vec<u32> = used.into_iter().collect();
    used.sort_unstable();
    let at: Vec<(Vec3, Vec3)> = used.iter().map(|v| (src.pos[*v as usize].into(), Vec3::from(src.nrm[*v as usize]).normalize_or_zero())).collect();
    let mut sums = vec![(Vec3::ZERO, 0.0f32); used.len()];
    let skip = (fine.len() * used.len() / 60_000_000).max(1);
    for t in fine.iter().step_by(skip) {
        let [a, b, c] = t.map(|i| Vec3::from(src.pos[i as usize]));
        let (mid, area) = ((a + b + c) / 3.0, (b - a).cross(c - a).length());
        let n = t.iter().map(|i| Vec3::from(src.nrm[*i as usize])).sum::<Vec3>().normalize_or_zero();
        let near = at.iter().enumerate().filter(|(_, p)| p.1.dot(n) > -0.2).map(|(k, p)| (p.0.distance_squared(mid), k)).min_by(|x, y| x.0.total_cmp(&y.0));
        if let Some((_, k)) = near {
            sums[k].0 += n * area;
            sums[k].1 += area;
        }
    }
    let mut spots: HashMap<[u32; 3], (Vec3, f32)> = HashMap::new();
    let key = |v: u32| src.pos[v as usize].map(f32::to_bits);
    for (v, s) in used.iter().zip(&sums) {
        let e = spots.entry(key(*v)).or_default();
        (e.0, e.1) = (e.0 + s.0, e.1 + s.1);
    }
    used.iter().zip(&at).map(|(v, p)| {
        let (n, area) = spots[&key(*v)];
        let new = if area > 0.0 && n.length() > 0.25 * area && n.dot(p.1) > 0.0 { (n.normalize() * 0.8 + p.1 * 0.2).normalize() } else { p.1 };
        (*v, new.to_array())
    }).collect()
}

fn adopt(src: &mut Src, l: &[Tri], new: &[(u32, [f32; 3])]) -> Vec<Tri> {
    let mut to: HashMap<u32, u32> = HashMap::new();
    for (v, n) in new {
        let i = *v as usize;
        to.insert(*v, src.pos.len() as u32);
        (src.pos.push(src.pos[i]), src.nrm.push(*n), src.uv.push(src.uv[i]), src.color.push(src.color[i]), src.bend.push(src.bend[i]));
        if let Some(u) = src.uv2.as_mut() {
            u.push(u[i]);
        }
    }
    l.iter().map(|t| t.map(|v| to[&v])).collect()
}

pub fn improve(src: &mut Src, skin: &Skin, own_from: usize) -> Vec<Told> {
    let Some(body) = Body::new(src) else { return Vec::new() };
    let top = flat(&src.levels[0]);
    let gate = Gate::new(&src.pos, &top);
    let n = src.pos.len();
    let mut plain = src.levels.clone();
    let mut told = Vec::new();
    for k in 1..src.levels.len() {
        let (old, err) = (plain[k].clone(), src.errors[k]);
        if old.is_empty() || err <= 0.0 {
            continue;
        }
        let eye = Eye::new(src, 1.0 / err);
        let (above, whole) = (eye.see(src, skin, &src.levels[k - 1]), eye.see(src, skin, &src.levels[0]));
        let judge = |s: &Shots| (eye.gap(&above, s), eye.gap(&whole, s));
        let cost = |g: (f32, f32)| g.0 + FROM_TOP * g.1;
        let was = judge(&eye.see(src, skin, &old));
        let pin = body.pinned(&old);
        let far = drift(src, n, &old).map(|d| d * LOOSE);
        let mut all: Vec<(f32, f32, Vec<Tri>)> = Vec::new();
        let higher = flat(&plain[k - 1]);
        for from in [&top, &higher] {
            for (turn, slide) in TURN.iter().flat_map(|t| SLIDE.iter().map(move |s| (*t, *s))) {
                let want = (old.len() as f32 * MORE) as usize;
                let Some(l) = body.shrink(from, want, turn, slide, pin) else { continue };
                if l.is_empty() || l.len() > want {
                    continue;
                }
                let g = judge(&eye.see(src, skin, &l));
                all.push((cost(g), g.0, l));
            }
        }
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        let limit = gate.back_ppm(&src.pos[..n], &flat(&old)).max(BACK);
        let fits = |l: &[Tri]| { let d = drift(src, n, l); d[0] <= far[0] && d[1] <= far[1] };
        let best = all.into_iter().take(8).find(|c| c.0 < cost(was) * WORTH && fits(&c.2) && gate.back_ppm(&src.pos[..n], &flat(&c.2)) <= limit);
        let (mut now, mut gap) = best.map_or((old.clone(), was), |b| { let g = (b.1, (b.0 - b.1) / FROM_TOP); (b.2, g) });
        plain[k] = now.clone();
        let mut own = 0;
        if k >= own_from {
            let new = refit(src, &src.levels[0], &now);
            let keep = (src.pos.len(), new.len());
            let made = adopt(src, &now, &new);
            let g = judge(&eye.see(src, skin, &made));
            if cost(g) < cost(gap) * 0.93 {
                (now, gap, own) = (made, g, keep.1);
            } else {
                (src.pos.truncate(keep.0), src.nrm.truncate(keep.0), src.uv.truncate(keep.0), src.color.truncate(keep.0), src.bend.truncate(keep.0));
                if let Some(u) = src.uv2.as_mut() {
                    u.truncate(keep.0);
                }
            }
        }
        told.push(Told { level: k, tris: [old.len(), now.len()], gap: [was.0, gap.0], own });
        src.levels[k] = now;
    }
    told
}
