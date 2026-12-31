pub const MIN_TRIANGLES: usize = 4096;
pub const MAX_LEVELS: usize = 6;
const FLOOR: usize = 256;
const WEIGHTS: [f32; 5] = [0.5, 0.5, 0.5, 2.0, 2.0];
const BACK_PPM: f64 = 1000.0;
const GARBAGE: f32 = 2.0;
const STRETCH: f32 = 8.0;

fn root(p: &mut [u32], mut x: u32) -> u32 {
    while p[x as usize] != x {
        p[x as usize] = p[p[x as usize] as usize];
        x = p[x as usize];
    }
    x
}

fn dist<const N: usize>(a: [f32; N], b: [f32; N]) -> f32 {
    a.iter().zip(b).map(|(x, y)| (x - y) * (x - y)).sum::<f32>().sqrt()
}

fn charts(n: usize, indices: &[u32]) -> Vec<u32> {
    let mut p: Vec<u32> = (0..n as u32).collect();
    for t in indices.chunks_exact(3) {
        let a = root(&mut p, t[0]);
        for &v in &t[1..] {
            let b = root(&mut p, v);
            p[b as usize] = a;
        }
    }
    (0..n as u32).map(|i| root(&mut p, i)).collect()
}

fn garbage(positions: &[[f32; 3]], uvs: &[[f32; 2]], chart: &[u32], ratio: f32, indices: &[u32]) -> f32 {
    let mut worst = 0.0f32;
    for t in indices.chunks_exact(3) {
        let [a, b, c] = [t[0] as usize, t[1] as usize, t[2] as usize];
        let e3 = dist(positions[a], positions[b]).max(dist(positions[b], positions[c])).max(dist(positions[c], positions[a]));
        let e2 = dist(uvs[a], uvs[b]).max(dist(uvs[b], uvs[c])).max(dist(uvs[c], uvs[a]));
        if chart[a] != chart[b] || chart[b] != chart[c] || e2 > e3 * ratio * STRETCH {
            worst = worst.max(e3);
        }
    }
    worst
}

#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
pub fn chain(positions: &[[f32; 3]], normals: &[[f32; 3]], uvs: &[[f32; 2]], indices: &[u32]) -> Vec<(Vec<u32>, f32)> {
    use meshopt::{SimplifyOptions, SimplifyVertex, VertexDataAdapter};
    let (n, tris) = (positions.len(), indices.len() / 3);
    if tris < MIN_TRIANGLES || normals.len() != n || uvs.len() != n || indices.iter().any(|i| *i as usize >= n) {
        return Vec::new();
    }
    let flat: Vec<f32> = positions.iter().flatten().copied().collect();
    let Ok(adapter) = VertexDataAdapter::new(meshopt::typed_to_bytes(&flat), 12, 0) else { return Vec::new() };
    let scale = meshopt::simplify_scale(&adapter);
    let attrs: Vec<f32> = (0..n).flat_map(|i| [normals[i][0], normals[i][1], normals[i][2], uvs[i][0], uvs[i][1]]).collect();
    let remap = meshopt::generate_position_remap(&adapter);
    let mut copies = vec![0u32; n];
    remap.iter().for_each(|r| copies[*r as usize] += 1);
    let seen = crate::lod_vis::visible(positions, indices, &remap);
    let hidden = seen.iter().filter(|s| !**s).count();
    let (mut base, mut cut) = (indices.to_vec(), vec![false; n]);
    if hidden as f32 >= crate::lod_vis::MIN_HIDDEN * tris as f32 {
        let (mut kept, mut gone) = (vec![false; n], vec![false; n]);
        for (t, tri) in indices.chunks_exact(3).enumerate() {
            tri.iter().for_each(|v| if seen[t] { kept[remap[*v as usize] as usize] = true } else { gone[remap[*v as usize] as usize] = true });
        }
        cut = (0..n).map(|i| kept[remap[i] as usize] && gone[remap[i] as usize]).collect();
        base = indices.chunks_exact(3).zip(&seen).filter(|(_, s)| **s).flat_map(|(t, _)| t.iter().copied()).collect();
    }
    let lock = |i: usize, v: SimplifyVertex| if cut[i] { SimplifyVertex::Lock } else { v };
    let guard: Vec<SimplifyVertex> = (0..n).map(|i| lock(i, if copies[remap[i] as usize] > 1 { SimplifyVertex::Protect } else { SimplifyVertex::None })).collect();
    let tris = base.len() / 3;
    let chart = charts(n, indices);
    let mut ratios: Vec<f32> = indices.chunks_exact(3).filter_map(|t| {
        let e3 = dist(positions[t[0] as usize], positions[t[1] as usize]);
        (e3 > 0.0).then(|| dist(uvs[t[0] as usize], uvs[t[1] as usize]) / e3)
    }).collect();
    ratios.sort_by(f32::total_cmp);
    let ratio = ratios.get(ratios.len() / 2).copied().unwrap_or(0.0);
    let gate = crate::lod_vis::Gate::new(positions, &base);
    let (mut out, mut from, mut total) = (Vec::<(Vec<u32>, f32)>::new(), base, 0.0f32);
    for k in 1..=MAX_LEVELS {
        let want = tris >> k;
        if want < FLOOR {
            break;
        }
        let shrunk = |got: &[u32]| !got.is_empty() && got.len() * 20 <= from.len() * 17;
        let step = [want, from.len() / 3 * 7 / 10, from.len() / 3 * 8 / 10].into_iter().filter(|w| *w >= want).find_map(|w| {
            let mut err = 0.0f32;
            let got = meshopt::simplify_with_attributes_and_locks(&from, &adapter, &attrs, &WEIGHTS, 5 * 4, &guard, w * 3, 1.0, SimplifyOptions::Permissive, Some(&mut err));
            let err = err.max(0.0) * scale;
            let ok = shrunk(&got) && (err <= 4.0 * total.max(1e-4) || err <= 0.02 * scale) && gate.back_ppm(positions, &got) <= BACK_PPM;
            ok.then_some((got, err))
        });
        let Some((got, err)) = step else { break };
        total = (total + err).max(GARBAGE * garbage(positions, uvs, &chart, ratio, &got));
        out.push((got.clone(), total));
        from = got;
    }
    out
}

#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
pub fn chain(_: &[[f32; 3]], _: &[[f32; 3]], _: &[[f32; 2]], _: &[u32]) -> Vec<(Vec<u32>, f32)> {
    Vec::new()
}

pub const WEB_CAP: f32 = 0.0025;

pub fn chain_rust(positions: &[[f32; 3]], normals: &[[f32; 3]], uvs: &[[f32; 2]], indices: &[u32]) -> Vec<(Vec<u32>, f32)> {
    use engine_core_mesh::simplify::{Opts, simplify};
    let (n, tris) = (positions.len(), indices.len() / 3);
    if tris < MIN_TRIANGLES || normals.len() != n || uvs.len() != n || indices.iter().any(|i| *i as usize >= n) {
        return Vec::new();
    }
    let key = |i: u32| positions[i as usize].map(|x| (x + 0.0).to_bits());
    let mut order: Vec<u32> = (0..n as u32).collect();
    order.sort_by_key(|i| (key(*i), *i));
    let mut locked = vec![false; n];
    for w in order.windows(2) {
        if key(w[0]) == key(w[1]) {
            (locked[w[0] as usize], locked[w[1] as usize]) = (true, true);
        }
    }
    let (lo, hi) = positions.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| ([0, 1, 2].map(|k| l[k].min(p[k])), [0, 1, 2].map(|k| h[k].max(p[k]))));
    let cap = dist(lo, hi) * WEB_CAP;
    let chart = charts(n, indices);
    let mut ratios: Vec<f32> = indices.chunks_exact(3).filter_map(|t| {
        let e3 = dist(positions[t[0] as usize], positions[t[1] as usize]);
        (e3 > 0.0).then(|| dist(uvs[t[0] as usize], uvs[t[1] as usize]) / e3)
    }).collect();
    ratios.sort_by(f32::total_cmp);
    let ratio = ratios.get(ratios.len() / 2).copied().unwrap_or(0.0);
    let mut from: Vec<[u32; 3]> = indices.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect();
    let (mut out, mut total) = (Vec::<(Vec<u32>, f32)>::new(), 0.0f32);
    for k in 1..=MAX_LEVELS {
        let want = tris >> k;
        if want < FLOOR {
            break;
        }
        let (mut p, mut t) = (positions.to_vec(), from.clone());
        let st = simplify(&mut p, &mut t, &Opts { target: want, max_error: cap, endpoints: true, locked: locked.clone(), keep_vertices: true });
        if t.is_empty() || t.len() * 20 > from.len() * 17 {
            break;
        }
        let flat: Vec<u32> = t.iter().flatten().copied().collect();
        total = (total + st.error).max(GARBAGE * garbage(positions, uvs, &chart, ratio, &flat));
        out.push((flat, total));
        from = t;
    }
    out
}
