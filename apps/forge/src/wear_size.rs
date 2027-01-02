use crate::stage::Stage;
use crate::wear::Job;
use engine_core_mesh::v::*;

const MOST: u32 = 4096;
const ROOM: u64 = 2_100_000_000;

pub(crate) type Eye = [f32; 8];

pub(crate) fn most(st: &Stage) -> u32 {
    st.budget["side"].as_u64().map_or(MOST, |s| (s as u32 + 1).next_power_of_two() / 2).clamp(256, MOST)
}

pub(crate) fn look(st: &Stage, all: &mut [Job], eyes: &[Eye], fine: f32) {
    let top = most(st);
    let close = st.budget["near"].as_f64().map_or(0.0, |x| x as f32 * 8.6e-4).max(fine);
    let close = if fine > 0.0 { close.min(fine) } else { close };
    let solid: Vec<Vec<[V3; 3]>> = crate::par::rows(all.len() as u32, &|i| {
        let j = &all[i as usize];
        j.ids.iter().filter_map(|id| st.objs.peek(id)).flat_map(|o| o.places().into_iter().take(64)).flat_map(|x| (0..j.own.nt()).map(move |t| j.own.tri_pos(t).map(|p| x.point(p)))).collect()
    });
    let whole = (!eyes.is_empty()).then(|| { let l: Vec<[V3; 3]> = solid.concat(); let n = l.len() as u32; crate::solid::Solid::new(0, l, (0..n).collect(), false) });
    let got = crate::par::rows(all.len() as u32, &|i| {
        let (tris, own) = (&solid[i as usize], &all[i as usize].own);
        let size = |p: &[V3; 3]| len(cross(sub(p[1], p[0]), sub(p[2], p[0]))) * 0.5;
        let mut sums = Vec::with_capacity(tris.len());
        let area = tris.iter().fold(0f32, |s, p| { sums.push(s + size(p)); s + size(p) });
        let one = tris.iter().take(own.nt()).map(size).sum::<f32>();
        let own = if close > 0.0 { (one * 1.7).sqrt() / close } else { 0.0 };
        let Some(whole) = &whole else { return (own.max((one * 1.7).sqrt() / 0.0035), f32::MAX) };
        let mut r = engine_core_mesh::noise::Rng::new(i as u64 * 977 + 5);
        let (mut best, mut far) = ((f32::MAX, f32::MAX), (f32::MAX, f32::MAX));
        for _ in 0..320 {
            let k = sums.partition_point(|x| *x < r.f32() * area).min(tris.len().saturating_sub(1));
            let Some(t) = tris.get(k) else { break };
            let (mut u, mut v) = (r.f32(), r.f32());
            if u + v > 1.0 {
                (u, v) = (1.0 - u, 1.0 - v);
            }
            let n = norm_or(cross(sub(t[1], t[0]), sub(t[2], t[0])), Y);
            let p = add(t[0], add(mul(sub(t[1], t[0]), u), mul(sub(t[2], t[0]), v)));
            for e in eyes {
                let d = sub([e[0], e[1], e[2]], p);
                let l = len(d).max(0.05);
                let (way, pair) = (mul(d, 1.0 / l), (l / e[3] * 0.75, l));
                far = if pair.0 < far.0 { pair } else { far };
                if pair.0 >= best.0 || dot(way, n) < 0.02 || dot(way, [-e[4], -e[5], -e[6]]) < (e[7] + 0.03).cos() || whole.bvh().hit(madd(p, n, 2e-3), way, 1e-4, l).is_some() {
                    continue;
                }
                best = pair;
            }
        }
        let (texel, near) = if best.0 < f32::MAX { best } else { (far.0 * 6.0, far.1) };
        (own.max((one * 1.7).sqrt() / texel.max(3e-4)), near)
    });
    for (j, (want, near)) in all.iter_mut().zip(got) {
        (j.want, j.near) = (want, near);
        j.size = j.fixed.unwrap_or_else(|| (want as u32).next_power_of_two().clamp(256, if eyes.is_empty() && fine <= 0.0 { top.min(MOST / 2) } else { top }));
    }
}

pub(crate) fn fit(all: &mut [Job], top: u32) -> Vec<String> {
    let mut told = Vec::new();
    let short: Vec<&Job> = all.iter().filter(|j| j.want > top as f32 * 1.4 && j.size == top).collect();
    if !short.is_empty() {
        told.push(format!("Textures reached the limit of {top} pixels and look blurred up close. Split these into several parts: {}", short.iter().take(4).map(|j| format!("{} ({:.1} m from the camera, needs {:.0})", j.ids[0], j.near, j.want)).collect::<Vec<_>>().join("、")));
    }
    let bytes = |s: u32| s as u64 * s as u64 * 16;
    let (mut sum, mut cut) = (all.iter().map(|j| bytes(j.size)).sum::<u64>(), 0);
    let whole = sum;
    while sum > ROOM {
        let Some(j) = all.iter_mut().filter(|j| j.size > 512).max_by(|a, b| (a.size as f32 / a.want.max(1.0) * a.size as f32).total_cmp(&(b.size as f32 / b.want.max(1.0) * b.size as f32))) else { break };
        sum -= bytes(j.size) - bytes(j.size / 2);
        j.size /= 2;
        cut += 1;
    }
    if cut > 0 {
        told.push(format!("Aged textures need {:.1} GB, over the limit of {:.0} GB. The least visible were halved {cut} times", whole as f64 / 1e9, ROOM as f64 / 1e9));
    }
    told
}
