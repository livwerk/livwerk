use crate::ray::Bvh;
use engine_core_mesh::mesh::mix_skin;
use engine_core_mesh::sparse::{Csr, pcg};
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, topo};
use std::collections::BTreeMap;

pub struct Opts<'a> {
    pub max_dist: f32,
    pub min_dot: f32,
    pub from_tris: Option<&'a [bool]>,
    pub bones: &'a [u16],
}

#[derive(Default)]
pub struct Report {
    pub farthest: f32,
    pub points: usize,
    pub trusted: usize,
    pub filled: usize,
    pub islands: usize,
    pub bones: usize,
    pub residual: f64,
}

pub fn transfer(from: &Mesh, to: &mut Mesh, o: &Opts) -> Report {
    let pick: Vec<usize> = (0..from.nt()).filter(|t| o.from_tris.is_none_or(|m| m[*t])).collect();
    let soup: Vec<[V3; 3]> = pick.iter().map(|t| from.tri_pos(*t)).collect();
    let bvh = Bvh::build(&soup);
    let (lo, hi) = from.bounds();
    let reach = len(sub(hi, lo)) * 4.0 + 1.0;
    let w = topo::weld(&to.pos, 0.0);
    let nc = w.n;
    let mut cn = vec![[0f32; 3]; nc];
    for v in 0..to.nv() {
        let c = w.class[v] as usize;
        cn[c] = add(cn[c], to.nrm[v]);
    }
    let mut rep = Report { points: nc, ..Default::default() };
    let mut skin: Vec<([u16; 4], [f32; 4])> = Vec::with_capacity(nc);
    let mut ok = vec![false; nc];
    for c in 0..nc {
        let Some((k, q, d2)) = bvh.nearest(to.pos[w.rep[c] as usize], reach) else {
            skin.push(([0; 4], [1.0, 0.0, 0.0, 0.0]));
            continue;
        };
        let d = d2.sqrt();
        rep.farthest = rep.farthest.max(d);
        let tri = from.tri(pick[k as usize]);
        let b = crate::carry::bary(&soup[k as usize], q);
        let corner = |i: usize, mask: bool| {
            let (jj, mut ww) = (from.joints[tri[i]], from.weights[tri[i]]);
            if mask {
                for s in 0..4 {
                    if !o.bones.contains(&jj[s]) {
                        ww[s] = 0.0;
                    }
                }
            }
            (jj, ww, b[i])
        };
        let kept: f32 = if o.bones.is_empty() { 0.0 } else { (0..3).map(|i| corner(i, true).1.iter().sum::<f32>() * b[i]).sum() };
        skin.push(mix_skin((0..3).map(|i| corner(i, kept > 1e-6))));
        let ns = (0..3).fold([0f32; 3], |s, i| madd(s, from.nrm[tri[i]], b[i]));
        let (ns, nt) = (norm_or(ns, [0.0; 3]), norm_or(cn[c], [0.0; 3]));
        let facing = o.min_dot <= -2.0 || dot(ns, ns) == 0.0 || dot(nt, nt) == 0.0 || dot(ns, nt) > o.min_dot;
        ok[c] = d <= o.max_dist && facing;
    }
    let mut nbr: Vec<Vec<u32>> = vec![Vec::new(); nc];
    for t in 0..to.nt() {
        let tri = to.tri(t);
        for k in 0..3 {
            let (a, b) = (w.class[tri[k]], w.class[tri[(k + 1) % 3]]);
            if a != b {
                nbr[a as usize].push(b);
                nbr[b as usize].push(a);
            }
        }
    }
    for l in &mut nbr {
        l.sort_unstable();
        l.dedup();
    }
    let mut uidx = vec![u32::MAX; nc];
    let mut unk: Vec<usize> = Vec::new();
    let mut seen = ok.clone();
    for s in 0..nc {
        if seen[s] {
            continue;
        }
        let (mut comp, mut head, mut touches) = (vec![s], 0, false);
        seen[s] = true;
        while head < comp.len() {
            let c = comp[head];
            head += 1;
            for &n in &nbr[c] {
                if ok[n as usize] {
                    touches = true;
                } else if !seen[n as usize] {
                    seen[n as usize] = true;
                    comp.push(n as usize);
                }
            }
        }
        if touches {
            unk.extend(comp);
        } else {
            rep.islands += comp.len();
        }
    }
    unk.sort_unstable();
    for (i, c) in unk.iter().enumerate() {
        uidx[*c] = i as u32;
    }
    rep.trusted = ok.iter().filter(|x| **x).count();
    rep.filled = unk.len();
    let nu = unk.len();
    if nu > 0 {
        let mut trips: Vec<(u32, u32, f64)> = Vec::with_capacity(nu * 7);
        let mut rhs: BTreeMap<u16, Vec<(u32, f64)>> = BTreeMap::new();
        for (i, &c) in unk.iter().enumerate() {
            trips.push((i as u32, i as u32, nbr[c].len() as f64 + 1e-9));
            for &n in &nbr[c] {
                let j = uidx[n as usize];
                if j != u32::MAX {
                    trips.push((i as u32, j, -1.0));
                } else {
                    let (jj, ww) = skin[n as usize];
                    for s in 0..4 {
                        if ww[s] > 0.0 {
                            rhs.entry(jj[s]).or_default().push((i as u32, ww[s] as f64));
                        }
                    }
                }
            }
        }
        let a = Csr::from_triplets(nu, &trips);
        let bones: Vec<u16> = rhs.keys().copied().collect();
        let cols: Vec<&Vec<(u32, f64)>> = rhs.values().collect();
        let sols: Vec<(Vec<f64>, f64)> = crate::par::rows(bones.len() as u32, &|k| {
            let mut b = vec![0.0; nu];
            for (i, v) in cols[k as usize] {
                b[*i as usize] += *v;
            }
            let r = pcg(&a, &b, &[], 1e-7, 6000);
            (r.x, r.rel)
        });
        rep.bones = bones.len();
        rep.residual = sols.iter().map(|s| s.1).fold(0.0, f64::max);
        for i in 0..nu {
            let mut l: Vec<(u16, f32)> = bones.iter().zip(&sols).map(|(b, s)| (*b, s.0[i] as f32)).filter(|x| x.1 > 1e-4).collect();
            l.sort_by(|x, y| y.1.total_cmp(&x.1).then(x.0.cmp(&y.0)));
            l.truncate(4);
            let sum: f32 = l.iter().map(|x| x.1).sum();
            if sum > 1e-6 {
                let (mut jj, mut ww) = ([0u16; 4], [0f32; 4]);
                for (k, (b, x)) in l.iter().enumerate() {
                    (jj[k], ww[k]) = (*b, x / sum);
                }
                skin[unk[i]] = (jj, ww);
            }
        }
    }
    to.joints = (0..to.nv()).map(|v| skin[w.class[v] as usize].0).collect();
    to.weights = (0..to.nv()).map(|v| skin[w.class[v] as usize].1).collect();
    rep
}

pub fn unpose(m: &mut Mesh, mats: &[Xf]) -> (usize, f32) {
    let (mut flat, mut far) = (0usize, 0f32);
    for v in 0..m.nv() {
        let (jj, ww) = (m.joints[v], m.weights[v]);
        let mut a = Xf { x: [0.0; 3], y: [0.0; 3], z: [0.0; 3], t: [0.0; 3] };
        let mut top = (0f32, Xf::ID);
        for k in 0..4 {
            let Some(x) = mats.get(jj[k] as usize).filter(|_| ww[k] > 0.0) else { continue };
            a = Xf { x: madd(a.x, x.x, ww[k]), y: madd(a.y, x.y, ww[k]), z: madd(a.z, x.z, ww[k]), t: madd(a.t, x.t, ww[k]) };
            if ww[k] > top.0 {
                top = (ww[k], *x);
            }
        }
        if a.det() <= 0.05 * top.1.det().abs().max(1e-6) {
            flat += 1;
            a = top.1;
        }
        let inv = a.inverse().unwrap_or(Xf::ID);
        let tr = |d: V3| [dot(a.x, d), dot(a.y, d), dot(a.z, d)];
        let p = inv.point(m.pos[v]);
        far = far.max(dist(p, m.pos[v]));
        m.pos[v] = p;
        m.nrm[v] = norm_or(tr(m.nrm[v]), m.nrm[v]);
        for mo in &mut m.morphs {
            mo.dpos[v] = inv.dir(mo.dpos[v]);
            if !mo.dnrm.is_empty() {
                mo.dnrm[v] = tr(mo.dnrm[v]);
            }
        }
        for at in m.attrs.iter_mut().filter(|x| x.dir) {
            let x = at.vals[v];
            let d = norm_or(inv.dir([x[0], x[1], x[2]]), [x[0], x[1], x[2]]);
            at.vals[v] = [d[0], d[1], d[2], x[3]];
        }
    }
    (flat, far)
}
