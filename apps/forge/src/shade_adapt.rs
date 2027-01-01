use engine_core_mesh::{Mesh, Xf};
use engine_core_mesh::v::*;
use std::collections::{HashMap, HashSet};
use crate::shade_memo::Area;

type Edge = (usize, usize);

fn pair(a: usize, b: usize) -> Edge {
    (a.min(b), a.max(b))
}

fn sample<T: Send>(few: bool, count: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    super::spread(few, count.div_ceil(256) as u32, &|r| {
        let start = r as usize * 256;
        (start..(start + 256).min(count)).map(&f).collect::<Vec<_>>()
    }).into_iter().flatten().collect()
}

pub(super) fn refine(
    mesh: &mut Mesh, place: Xf, area: &Area, step: f32, limit: usize,
    wear: &[f32], few: bool, shut: &(dyn Fn(V3, V3) -> f32 + Sync),
) -> Vec<f32> {
    let details = area.details(step);
    let mut classes = HashMap::new();
    let mut ids = Vec::new();
    let mut pos = Vec::new();
    let mut normals = Vec::new();
    let mut ao = Vec::<f32>::new();
    let mut known = Vec::<Option<f32>>::new();
    let mut probes = HashMap::<Edge, f32>::new();
    for pass in 0..=8 {
        let start = ao.len();
        for v in start..mesh.nv() {
            let key = mesh.pos[v].map(|x| (x + 0.0).to_bits());
            ids.push(*classes.entry(key).or_insert(v));
            pos.push(place.point(mesh.pos[v]));
            normals.push(norm_or(place.normal(mesh.nrm[v]), Y));
        }
        ao.extend(sample(few, mesh.nv() - start, |i| {
            known.get(i).copied().flatten().unwrap_or_else(|| shut(pos[start + i], normals[start + i]))
        }));
        if pass == 8 || mesh.nt() >= limit { break; }
        let group = |(a, b): Edge| pair(ids[a], ids[b]);
        let mut costs = HashMap::<Edge, usize>::new();
        let mut scores = HashMap::<Edge, f32>::new();
        let mut check = Vec::new();
        for t in 0..mesh.nt() {
            let v = mesh.tri(t);
            let worn = wear.get(mesh.tri_mat[t] as usize).is_some_and(|k| *k > 0.0);
            let [p, q, r] = v.map(|i| pos[i]);
            let lo = vmin(p, vmin(q, r));
            let hi = vmax(p, vmax(q, r));
            let close = details.iter().any(|(l, h)| (0..3).all(|i| lo[i] <= h[i] && hi[i] >= l[i]));
            for i in 0..3 {
                let e @ (a, b) = pair(v[i], v[(i + 1) % 3]);
                let span = len(place.dir(sub(mesh.pos[a], mesh.pos[b]))) / step;
                if span <= 1.0 { continue; }
                let key = group(e);
                *costs.entry(key).or_default() += 1;
                let bend = (1.0 - dot(normals[a], normals[b])).max(0.0);
                let change = (ao[a] - ao[b]).abs();
                let mut score = (span / 6.0).max(change / 0.19).max(bend / 0.18);
                if close { score = score.max(span / 1.25); }
                if worn { score = score.max(span / 1.6); }
                if score > 1.0 {
                    let best = scores.entry(key).or_default();
                    *best = best.max(score);
                } else if span > 3.25 || change > 0.055 || bend > 0.045 {
                    check.push(e);
                }
            }
        }
        if costs.is_empty() { break; }
        check.sort_unstable();
        check.dedup();
        check.retain(|e| !scores.contains_key(&group(*e)));
        let fresh: Vec<_> = check.iter().copied().filter(|e| !probes.contains_key(e)).collect();
        let values = sample(few, fresh.len(), |i| {
            let (a, b) = fresh[i];
            let p = mul(add(mesh.pos[a], mesh.pos[b]), 0.5);
            let n = norm_or(mul(add(mesh.nrm[a], mesh.nrm[b]), 0.5), mesh.nrm[a]);
            shut(place.point(p), norm_or(place.normal(n), Y))
        });
        probes.extend(fresh.into_iter().zip(values));
        for e @ (a, b) in check {
            let error = (probes[&e] - 0.5 * (ao[a] + ao[b])).abs();
            if error > 0.075 {
                let best = scores.entry(group(e)).or_default();
                *best = best.max(error / 0.075);
            }
        }
        if scores.is_empty() { break; }
        let mut ranked: Vec<_> = scores.into_iter().collect();
        ranked.sort_unstable_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        let mut room = limit - mesh.nt();
        let mut cuts = HashSet::new();
        for (key, _) in ranked {
            let cost = costs[&key];
            if cost <= room {
                room -= cost;
                cuts.insert(key);
            }
        }
        if cuts.is_empty() { break; }
        let select = |_: &Mesh, a: u32, b: u32| cuts.contains(&group((a as usize, b as usize)));
        let Some(mids) = super::split(mesh, limit, &select) else { break };
        known = vec![None; mesh.nv() - ao.len()];
        for ((a, b), v) in mids {
            known[v as usize - ao.len()] = probes.get(&(a as usize, b as usize)).copied();
        }
    }
    ao
}
