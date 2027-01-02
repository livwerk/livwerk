use crate::sheet::Sheet;
use crate::solid::{Put, Solid, joined};
use engine_core_mesh::v::*;
use std::collections::HashMap;

pub const STEPS: usize = 128;

#[derive(Clone)]
pub struct Rim {
    pub p: Vec<V3>,
    pub sides: Vec<Side>,
}

#[derive(Clone)]
pub struct Side {
    pub n: Vec<V3>,
    pub out: Vec<V3>,
    pub curl: Vec<f32>,
}

impl Rim {
    pub fn free(p: &[V3]) -> Rim {
        Rim { p: even(p, &[], STEPS).0, sides: Vec::new() }
    }
}

pub fn reach(p: &[V3]) -> f32 {
    p.windows(2).map(|w| dist(w[0], w[1])).sum()
}

pub fn halfway(p: &[V3]) -> V3 {
    let mut left = reach(p) * 0.5;
    for w in p.windows(2) {
        let d = dist(w[0], w[1]);
        if left <= d {
            return lerp(w[0], w[1], left / d.max(1e-12));
        }
        left -= d;
    }
    p[p.len() - 1]
}

fn even(p: &[V3], vals: &[&[V3]], n: usize) -> (Vec<V3>, Vec<Vec<V3>>) {
    let mut far = vec![0f32];
    p.windows(2).for_each(|w| far.push(far[far.len() - 1] + dist(w[0], w[1])));
    let all = far[far.len() - 1].max(1e-12);
    let at = |x: f32| { let i = far.partition_point(|f| *f <= x).clamp(1, p.len() - 1) - 1; (i, ((x - far[i]) / (far[i + 1] - far[i]).max(1e-12)).clamp(0.0, 1.0)) };
    let stops: Vec<(usize, f32)> = (0..=n).map(|k| at(all * k as f32 / n as f32)).collect();
    (stops.iter().map(|(i, t)| lerp(p[*i], p[i + 1], *t)).collect(), vals.iter().map(|v| stops.iter().map(|(i, t)| lerp(v[*i], v[i + 1], *t)).collect()).collect())
}

fn sideways(p: &[V3], i: usize, n: V3) -> V3 {
    let t = norm_or(sub(p[(i + 1).min(p.len() - 1)], p[i.saturating_sub(1)]), X);
    norm_or(cross(t, n), Y)
}

pub fn of_sheet(s: &Sheet, x: &Xf) -> Vec<Rim> {
    let mut out = Vec::new();
    for (k, end) in [(1usize, 0f32), (1, 1.0), (0, 0.0), (0, 1.0)] {
        if s.shut[k] {
            continue;
        }
        let spot = |t: f32, e: f32| if k == 1 { s.at(t, e) } else { s.at(e, t) };
        let fine: Vec<crate::sheet::Spot> = (0..=256).map(|i| spot(i as f32 / 256.0, end)).collect();
        let far: Vec<f32> = fine.iter().scan((0f32, None::<V3>), |(sum, last), q| { if let Some(l) = last { *sum += dist(*l, q.p) } *last = Some(q.p); Some(*sum) }).collect();
        let all = far[256];
        let stops: Vec<f32> = (0..=STEPS).map(|i| { let want = all * i as f32 / STEPS as f32; let j = far.partition_point(|f| *f <= want).clamp(1, 256) - 1; (j as f32 + ((want - far[j]) / (far[j + 1] - far[j]).max(1e-12)).clamp(0.0, 1.0)) / 256.0 }).collect();
        let inward = if end > 0.5 { -1.0 } else { 1.0 };
        let p: Vec<V3> = stops.iter().map(|t| x.point(spot(*t, end).p)).collect();
        let (mut n, mut way, mut curl) = (Vec::new(), Vec::new(), Vec::new());
        for (i, t) in stops.iter().enumerate() {
            let q = spot(*t, end);
            let nn = x.normal(q.n());
            let mut o = sideways(&p, i, nn);
            let into = |h: f32| sub(x.point(spot(*t, end + inward * h).p), p[i]);
            if dot(o, into(0.03)) > 0.0 {
                o = mul(o, -1.0);
            }
            let sag = |h: f32| { let d = into(h); let run = dot(d, o); 2.0 * dot(d, nn) / (run * run).max(1e-14) };
            curl.push(3.0 * (sag(0.02) - sag(0.04)) + sag(0.06));
            n.push(nn);
            way.push(o);
        }
        out.push(Rim { p, sides: vec![Side { n, out: way, curl }] });
    }
    out
}

pub fn of_grid(g: &[Vec<(V3, V3)>], shut: bool, x: &Xf) -> Vec<Rim> {
    let (nv, nu) = (g.len(), g[0].len());
    let line = |at: &dyn Fn(usize, usize) -> (V3, V3), n: usize| {
        let raw: Vec<V3> = (0..n).map(|i| x.point(at(i, 0).0)).collect();
        let nrm: Vec<V3> = (0..n).map(|i| x.normal(at(i, 0).1)).collect();
        let deep: Vec<Vec<V3>> = [2, 4, 6].iter().map(|k| (0..n).map(|i| x.point(at(i, *k).0)).collect()).collect();
        let (p, v) = even(&raw, &[&nrm, &deep[0], &deep[1], &deep[2]], STEPS);
        let n: Vec<V3> = v[0].iter().map(|n| norm(*n)).collect();
        let (mut out, mut curl) = (Vec::new(), Vec::new());
        for i in 0..p.len() {
            let mut o = sideways(&p, i, n[i]);
            if dot(o, sub(v[1][i], p[i])) > 0.0 {
                o = mul(o, -1.0);
            }
            let sag = |q: V3| { let d = sub(q, p[i]); let run = dot(d, o); 2.0 * dot(d, n[i]) / (run * run).max(1e-14) };
            curl.push(3.0 * (sag(v[1][i]) - sag(v[2][i])) + sag(v[3][i]));
            out.push(o);
        }
        Rim { p, sides: vec![Side { n, out, curl }] }
    };
    let mut l = vec![line(&|i, k| g[k.min(nv - 1)][i], nu), line(&|i, k| g[nv - 1 - k.min(nv - 1)][i], nu)];
    if !shut {
        l.extend([line(&|j, k| g[j][k.min(nu - 1)], nv), line(&|j, k| g[j][nu - 1 - k.min(nu - 1)], nv)]);
    }
    l.into_iter().filter(|r| reach(&r.p) > 1e-5).collect()
}

struct Chain {
    pts: Vec<V3>,
    faces: Vec<[Option<u32>; 2]>,
}

fn chains(s: &Solid, x: &Xf) -> Vec<Chain> {
    let flat: Vec<V3> = s.tris.iter().flatten().map(|p| x.point(*p)).collect();
    let w = joined(&flat);
    let v = |t: usize, k: usize| w.class[t * 3 + k];
    let mut at = vec![[0f32; 3]; w.n];
    flat.iter().zip(&w.class).for_each(|(p, c)| at[*c as usize] = *p);
    let n: Vec<V3> = (0..s.tris.len()).map(|t| norm_or(cross(sub(flat[t * 3 + 1], flat[t * 3]), sub(flat[t * 3 + 2], flat[t * 3])), Y)).collect();
    let mut edges: HashMap<(u32, u32), Vec<u32>> = HashMap::new();
    for t in 0..s.tris.len() {
        for k in 0..3 {
            let (a, b) = (v(t, k), v(t, (k + 1) % 3));
            if a != b {
                edges.entry((a.min(b), a.max(b))).or_default().push(t as u32);
            }
        }
    }
    let mut sharp: Vec<((u32, u32), [Option<u32>; 2])> = edges.into_iter().filter_map(|(e, l)| match l[..] {
        [a] => Some((e, [Some(a), None])),
        [a, b] if dot(n[a as usize], n[b as usize]) < 0.906 => Some((e, [Some(a), Some(b)])),
        _ => None,
    }).collect();
    sharp.sort_by_key(|e| e.0);
    let mut hub: HashMap<u32, Vec<usize>> = HashMap::new();
    sharp.iter().enumerate().for_each(|(i, (e, _))| { hub.entry(e.0).or_default().push(i); hub.entry(e.1).or_default().push(i); });
    let next = |i: usize, at_v: u32| -> Option<(usize, u32)> {
        let l = &hub[&at_v];
        let [a, b] = l[..] else { return None };
        let j = if a == i { b } else { a };
        let (from, to) = (sharp[i].0, sharp[j].0);
        let (p, q) = (if from.0 == at_v { from.1 } else { from.0 }, if to.0 == at_v { to.1 } else { to.0 });
        (dot(norm(sub(at[at_v as usize], at[p as usize])), norm(sub(at[q as usize], at[at_v as usize]))) > 0.82).then_some((j, q))
    };
    let mut used = vec![false; sharp.len()];
    let mut out = Vec::new();
    for i in 0..sharp.len() {
        if used[i] {
            continue;
        }
        used[i] = true;
        let (mut ids, mut own) = (vec![sharp[i].0.0, sharp[i].0.1], vec![sharp[i].1]);
        for tail in [true, false] {
            let mut cur = i;
            loop {
                let end = if tail { ids[ids.len() - 1] } else { ids[0] };
                let Some((j, q)) = next(cur, end).filter(|x| !used[x.0]) else { break };
                used[j] = true;
                cur = j;
                if tail { ids.push(q); own.push(sharp[j].1) } else { ids.insert(0, q); own.insert(0, sharp[j].1) }
            }
        }
        let mut faces: Vec<[Option<u32>; 2]> = Vec::with_capacity(own.len());
        for f in own {
            let last = faces.last().copied();
            faces.push(match (last, f) {
                (Some([Some(p), _]), [Some(a), Some(b)]) if dot(n[p as usize], n[a as usize]) < dot(n[p as usize], n[b as usize]) => [Some(b), Some(a)],
                _ => f,
            });
        }
        out.push(Chain { pts: ids.iter().map(|k| at[*k as usize]).collect(), faces });
    }
    out
}

pub fn of_body(puts: &[Put], near: &dyn Fn(V3, f32) -> Option<V3>, x: &Xf) -> Vec<Rim> {
    let size = puts.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| (vmin(l, p.lo), vmax(h, p.hi)));
    let step = dist(size.0, size.1) * len(x.x) * 0.004;
    let back = x.inverse().unwrap_or(Xf::ID);
    let k = len(x.x);
    puts.iter().flat_map(|q| {
        let whole = x.mul(q.x);
        chains(&q.s, &whole).into_iter().filter(|c| reach(&c.pts) > step * 4.0).map(|c| {
            let sides = [0, 1].iter().filter(|s| c.faces.iter().all(|f| f[**s].is_some())).map(|s| {
                let face: Vec<V3> = c.faces.iter().map(|f| { let t = q.s.tris[f[*s].unwrap_or(0) as usize].map(|p| whole.point(p)); norm_or(cross(sub(t[1], t[0]), sub(t[2], t[0])), Y) }).collect();
                let own: Vec<V3> = (0..c.pts.len()).map(|i| norm_or(add(face[i.saturating_sub(1)], face[i.min(face.len() - 1)]), Y)).collect();
                let mid: Vec<V3> = c.faces.iter().map(|f| { let t = q.s.tris[f[*s].unwrap_or(0) as usize].map(|p| whole.point(p)); mul(add(add(t[0], t[1]), t[2]), 1.0 / 3.0) }).collect();
                let (p, v) = even(&c.pts, &[&own, &(0..c.pts.len()).map(|i| mid[i.min(mid.len() - 1)]).collect::<Vec<_>>()], STEPS);
                let n: Vec<V3> = v[0].iter().map(|n| norm(*n)).collect();
                let turn = (0..p.len()).map(|i| dot(sideways(&p, i, n[i]), sub(v[1][i], p[i]))).sum::<f32>();
                let out: Vec<V3> = (0..p.len()).map(|i| mul(sideways(&p, i, n[i]), if turn > 0.0 { -1.0 } else { 1.0 })).collect();
                let raw: Vec<f32> = (0..p.len()).map(|i| {
                    let seek = back.point(madd(p[i], out[i], -step));
                    let Some(at) = near(seek, step / k * 2.0) else { return 0.0 };
                    let d = sub(x.point(at), p[i]);
                    let run = dot(d, out[i]);
                    2.0 * dot(d, n[i]) / (run * run).max(step * step * 0.1)
                }).collect();
                let curl = (0..raw.len()).map(|i| { let l = &raw[i.saturating_sub(4)..(i + 5).min(raw.len())]; l.iter().sum::<f32>() / l.len() as f32 }).collect();
                Side { n, out, curl }
            }).collect();
            Rim { p: even(&c.pts, &[], STEPS).0, sides }
        }).collect::<Vec<_>>()
    }).collect()
}

pub fn told(l: &[Rim]) -> String {
    l.iter().take(12).map(|r| format!("[{}]", halfway(&r.p).map(|x| format!("{:.3}", x)).join(", "))).collect::<Vec<_>>().join(", ")
}

pub fn nearest(l: Vec<Rim>, p: V3) -> Option<Rim> {
    let far = |r: &Rim| r.p.windows(2).map(|w| { let d = sub(w[1], w[0]); let t = (dot(sub(p, w[0]), d) / dot(d, d).max(1e-18)).clamp(0.0, 1.0); dist(p, madd(w[0], d, t)) }).fold(f32::MAX, f32::min);
    l.into_iter().min_by(|a, b| far(a).total_cmp(&far(b)))
}

pub fn toward(l: Vec<Rim>, d: V3, size: f32) -> Result<Rim, Vec<Rim>> {
    let how = |r: &Rim| r.p.iter().map(|p| dot(*p, d)).sum::<f32>() / r.p.len() as f32;
    let most = l.iter().map(how).fold(f32::MIN, f32::max);
    let mut near: Vec<Rim> = l.into_iter().filter(|r| how(r) > most - size * 0.02).collect();
    if near.len() == 1 { Ok(near.remove(0)) } else { Err(near) }
}
