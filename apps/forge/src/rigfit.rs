use crate::q::{self, Q};
use crate::ray::Bvh;
use crate::rig::{Local, Rig};
use engine_core_base::fm;
use engine_core_mesh::v::*;

pub struct Opts {
    pub root: usize,
    pub root_rot: bool,
    pub fit: Vec<usize>,
    pub scale: bool,
    pub iters: usize,
    pub margin: f32,
    pub max_dist: f32,
    pub warmup: f32,
    pub stiff: f32,
    pub twist: f32,
}

#[derive(Clone)]
pub struct Sample {
    pub pos: V3,
    pub nrm: V3,
    pub joints: [u16; 4],
    pub weights: [f32; 4],
    pub attract: bool,
}

pub struct Fit {
    pub local: Vec<Local>,
    pub scale: f32,
    pub hist: Vec<(usize, f64, f32)>,
    pub attract_mm: [f32; 2],
    pub attract_n: usize,
    pub outside: f32,
    pub hinge_n: usize,
}

fn conj(a: Q) -> Q {
    [-a[0], -a[1], -a[2], a[3]]
}

fn solve_spd(a: &mut [f64], b: &mut [f64], n: usize) -> bool {
    for j in 0..n {
        let mut d = a[j * n + j];
        for k in 0..j {
            d -= a[j * n + k] * a[j * n + k];
        }
        if !(d > 0.0) {
            return false;
        }
        let d = d.sqrt();
        a[j * n + j] = d;
        for i in j + 1..n {
            let mut s = a[i * n + j];
            for k in 0..j {
                s -= a[i * n + k] * a[j * n + k];
            }
            a[i * n + j] = s / d;
        }
    }
    for i in 0..n {
        let mut s = b[i];
        for k in 0..i {
            s -= a[i * n + k] * b[k];
        }
        b[i] = s / a[i * n + i];
    }
    for i in (0..n).rev() {
        let mut s = b[i];
        for k in i + 1..n {
            s -= a[k * n + i] * b[k];
        }
        b[i] = s / a[i * n + i];
    }
    true
}

pub fn fit(rig: &Rig, mut local: Vec<Local>, samples: &[Sample], tgt: &[[V3; 3]], s0: f32, o: &Opts) -> Fit {
    let nb = rig.bones.len();
    let bvh = Bvh::build(tgt);
    let tn: Vec<V3> = tgt.iter().map(|t| norm(cross(sub(t[1], t[0]), sub(t[2], t[0])))).collect();
    let rest_inv: Vec<Xf> = rig.rest_world().iter().map(|r| r.inverse().unwrap_or(Xf::ID)).collect();
    let rot: Vec<usize> = o.root_rot.then_some(o.root).into_iter().chain(o.fit.iter().copied()).collect();
    let np = 3 + rot.len() * 3 + o.scale as usize;
    let mut anc: Vec<Vec<usize>> = vec![Vec::new(); nb];
    let mut under = vec![false; nb];
    for b in 0..nb {
        let p = rig.bones[b].parent;
        if p >= 0 {
            anc[b] = anc[p as usize].clone();
            under[b] = under[p as usize];
        }
        if let Some(k) = rot.iter().position(|x| *x == b) {
            anc[b].push(k);
        }
        under[b] = under[b] || b == o.root;
    }
    let init: Vec<Q> = local.iter().map(|l| l.1).collect();
    let rest_w = rig.rest_world();
    let axis: Vec<V3> = (0..nb).map(|b| norm_or(q::rotate(conj(q::decompose(rest_w[b]).map_or(q::QID, |x| x.1)), sub(rig.bones[b].tail, rest_w[b].t)), [0.0; 3])).collect();
    let mut s = s0.max(1e-6);
    let mut hist = Vec::new();
    let (mut att, mut hin): (Vec<f32>, Vec<f32>) = (Vec::new(), Vec::new());
    for it in 0..=o.iters {
        let world = rig.world(&local);
        let mats: Vec<Xf> = (0..nb).map(|i| world[i].mul(rest_inv[i])).collect();
        let (mut jtj, mut jtr) = (vec![0f64; np * np], vec![0f64; np]);
        let mut loss = 0f64;
        att.clear();
        hin.clear();
        let mut row: Vec<(usize, f64)> = Vec::with_capacity(np);
        for sm in samples {
            let (mut x, mut n) = ([0f32; 3], [0f32; 3]);
            let mut parts: [(usize, f32, V3); 4] = [(0, 0.0, [0.0; 3]); 4];
            for k in 0..4 {
                let (b, w) = (sm.joints[k] as usize, sm.weights[k]);
                if w > 0.0 && b < nb {
                    let y = mats[b].point(sm.pos);
                    parts[k] = (b, w, y);
                    x = madd(x, y, w);
                    n = madd(n, mats[b].normal(sm.nrm), w);
                }
            }
            let Some((ti, qp, _)) = bvh.nearest(mul(x, 1.0 / s), o.max_dist / s) else { continue };
            let (qq, nt) = (mul(qp, s), tn[ti as usize]);
            let d = sub(x, qq);
            let mut push = |g: V3, r: f32, w: f32| {
                row.clear();
                for k in 0..3 {
                    if g[k] != 0.0 {
                        row.push((k, g[k] as f64));
                    }
                }
                for (pi, part) in parts.iter().enumerate() {
                    let (b, pw, _) = *part;
                    if pw <= 0.0 {
                        continue;
                    }
                    for &k in &anc[b] {
                        if parts[..pi].iter().any(|q| q.1 > 0.0 && anc[q.0].contains(&k)) {
                            continue;
                        }
                        let c = world[rot[k]].t;
                        let mut tau = [0f32; 3];
                        for q in parts.iter().filter(|q| q.1 > 0.0 && anc[q.0].contains(&k)) {
                            tau = madd(tau, cross(sub(q.2, c), g), q.1);
                        }
                        for a in 0..3 {
                            row.push((3 + k * 3 + a, tau[a] as f64));
                        }
                    }
                }
                if o.scale {
                    row.push((np - 1, -(dot(g, qq) as f64)));
                }
                let (r, w) = (r as f64, w as f64);
                for &(i, vi) in &row {
                    jtr[i] += w * vi * r;
                    for &(j, vj) in &row {
                        jtj[i * np + j] += w * vi * vj;
                    }
                }
                loss += w * r * r;
            };
            let pl = dot(d, nt);
            if sm.attract {
                if dot(n, n) > 0.0 && dot(norm(n), nt) < 0.0 {
                    continue;
                }
                let rw = 1.0 / (1.0 + dot(d, d) / (0.05 * 0.05));
                push(nt, pl, rw);
                for k in 0..3 {
                    let mut e = [0f32; 3];
                    e[k] = 1.0;
                    push(e, d[k], rw * 0.15);
                }
                att.push(fm::absf(pl));
            } else {
                hin.push(pl);
                if pl + o.margin > 0.0 {
                    push(nt, pl + o.margin, 0.5);
                }
            }
        }
        if it % 10 == 0 || it == o.iters {
            let mut a2 = att.clone();
            a2.sort_by(|x, y| x.total_cmp(y));
            hist.push((it, loss / samples.len().max(1) as f64, a2.get(a2.len() / 2).copied().unwrap_or(0.0) * 1000.0));
        }
        if it == o.iters {
            break;
        }
        let (wp, wt) = (o.stiff as f64 * samples.len() as f64, o.twist as f64 * samples.len() as f64);
        for (k, &b) in rot.iter().enumerate() {
            let rel = q::mul(conj(init[b]), local[b].1);
            let rel = if rel[3] < 0.0 { [-rel[0], -rel[1], -rel[2], -rel[3]] } else { rel };
            let v = [rel[0], rel[1], rel[2]];
            let l = len(v);
            let r = if l > 1e-9 { mul(v, 2.0 * fm::atan2f(l, rel[3]) / l) } else { mul(v, 2.0) };
            let wq = q::decompose(world[b]).map_or(q::QID, |x| x.1);
            let (rw, aw) = (q::rotate(wq, r), q::rotate(wq, axis[b]));
            let (wb, wa) = if b == o.root { (wp * 0.1, wp * 0.1) } else { (wp, wt.max(wp)) };
            for i in 0..3 {
                for j in 0..3 {
                    let mij = if i == j { wb } else { 0.0 } + (wa - wb) * (aw[i] * aw[j]) as f64;
                    jtj[(3 + k * 3 + i) * np + 3 + k * 3 + j] += mij;
                    jtr[3 + k * 3 + i] += mij * rw[j] as f64;
                }
            }
        }
        let freeze = (it as f32) < o.iters as f32 * o.warmup;
        let dbar = (3..3 + rot.len() * 3).map(|i| jtj[i * np + i]).sum::<f64>() / (rot.len() * 3).max(1) as f64;
        for i in 0..np {
            jtj[i * np + i] = jtj[i * np + i] * 1.001 + 1e-9 + if i >= 3 && i < 3 + rot.len() * 3 { 1e-4 * dbar } else { 0.0 };
            if freeze && i >= 3 + (o.root_rot as usize) * 3 {
                jtj[i * np + i] += 1e12;
            }
        }
        let mut step: Vec<f64> = jtr.iter().map(|x| -x).collect();
        if !solve_spd(&mut jtj, &mut step, np) {
            break;
        }
        let mut k = 1f64;
        let l3 = |i: usize| (step[i] * step[i] + step[i + 1] * step[i + 1] + step[i + 2] * step[i + 2]).sqrt();
        k = k.min(0.04 / l3(0).max(1e-12));
        for r in 0..rot.len() {
            k = k.min(0.21 / l3(3 + r * 3).max(1e-12));
        }
        if o.scale {
            k = k.min(0.04 / step[np - 1].abs().max(1e-12));
        }
        let k = k.min(1.0);
        let st = |i: usize| (step[i] * k) as f32;
        let prot = |b: usize| -> Q {
            let p = rig.bones[b].parent;
            if p >= 0 { q::decompose(world[p as usize]).map_or(q::QID, |x| x.1) } else { q::QID }
        };
        let pq = prot(o.root);
        local[o.root].0 = add(local[o.root].0, q::rotate(conj(pq), [st(0), st(1), st(2)]));
        for (r, &b) in rot.iter().enumerate() {
            let w = [st(3 + r * 3), st(4 + r * 3), st(5 + r * 3)];
            let ang = len(w);
            if ang > 1e-9 {
                let (pq, dq) = (prot(b), q::axis_angle(mul(w, 1.0 / ang), ang * 57.295_78));
                local[b].1 = q::normalize(q::mul(conj(pq), q::mul(dq, q::mul(pq, local[b].1))));
            }
        }
        if o.scale {
            s *= fm::expf(st(np - 1));
        }
    }
    att.sort_by(|x, y| x.total_cmp(y));
    let pick = |f: f32| att.get(((att.len() as f32 * f) as usize).min(att.len().saturating_sub(1))).copied().unwrap_or(0.0) * 1000.0;
    let outside = hin.iter().filter(|x| **x > 0.002).count() as f32 / hin.len().max(1) as f32;
    Fit { local, scale: s, hist, attract_mm: [pick(0.5), pick(0.95)], attract_n: att.len(), outside, hinge_n: hin.len() }
}
