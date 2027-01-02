use std::collections::{BTreeMap, HashMap};
use crate::{charts, lscm, pack};
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, normals, topo};

pub fn to_positions(m: &Mesh, tol: f32) -> (Vec<V3>, Vec<[u32; 3]>) {
    let w = topo::weld(&m.pos, tol);
    let pos: Vec<V3> = w.rep.iter().map(|r| m.pos[*r as usize]).collect();
    let tris = (0..m.nt()).map(|t| m.tri(t).map(|v| w.class[v])).filter(|t| t[0] != t[1] && t[1] != t[2] && t[0] != t[2]).collect();
    (pos, tris)
}

pub fn from_positions(pos: &[V3], tris: &[[u32; 3]], mat: &str, crease_deg: f32) -> Mesh {
    let mut m = Mesh::new();
    let id = m.mat(mat);
    for p in pos {
        m.push(*p, Y, [0.0; 2], [255; 4]);
    }
    for t in tris {
        m.push_tri(t[0], t[1], t[2], id);
    }
    normals::auto(&mut m, crease_deg);
    m
}

pub fn islands(m: &Mesh) -> usize {
    let key = |v: usize| [m.pos[v][0], m.pos[v][1], m.pos[v][2], m.uv[v][0], m.uv[v][1]].map(|x| (x + 0.0).to_bits());
    let mut order: Vec<u32> = (0..m.nv() as u32).collect();
    order.sort_by_key(|v| (key(*v as usize), *v));
    let mut class = vec![0u32; m.nv()];
    let mut n = 0u32;
    for (k, &v) in order.iter().enumerate() {
        if k > 0 && key(order[k - 1] as usize) != key(v as usize) {
            n += 1;
        }
        class[v as usize] = n;
    }
    topo::components(&m.idx, &class, n as usize + 1).1
}

pub fn uv_stats(m: &Mesh) -> (f32, f32, f32) {
    let (mut a3, mut a2) = (0f64, 0f64);
    let mut r: Vec<(f32, f32)> = Vec::new();
    for t in 0..m.nt() {
        let [a, b, c] = m.tri(t);
        let s3 = 0.5 * len(m.face_normal(t));
        let s2 = 0.5 * ((m.uv[b][0] - m.uv[a][0]) * (m.uv[c][1] - m.uv[a][1]) - (m.uv[b][1] - m.uv[a][1]) * (m.uv[c][0] - m.uv[a][0])).abs();
        if s3 > 1e-14 {
            r.push((s2 / s3, s3));
            a3 += s3 as f64;
            a2 += s2 as f64;
        }
    }
    let k = if a3 > 0.0 { ((a2 / a3) as f32).max(1e-20) } else { 1.0 };
    r.sort_by(|x, y| x.0.total_cmp(&y.0));
    let at = |share: f64| -> f32 {
        let mut acc = 0f64;
        for (x, s) in &r {
            acc += *s as f64;
            if acc >= share * a3 {
                return x / k;
            }
        }
        1.0
    };
    (a2 as f32, at(0.05), at(0.95))
}

pub struct Unwrapped {
    pub mesh: Mesh,
    pub charts: usize,
    pub small: usize,
    pub conformal: usize,
    pub fill: f32,
    pub density: f32,
    pub stretch: (f32, f32),
    pub flips: usize,
    pub corner_uv: Vec<[V2; 3]>,
}

pub struct Opts<'a> {
    pub mat: &'a str,
    pub cone_deg: f32,
    pub min_tris: usize,
    pub size: u32,
    pub pad: u32,
    pub crease_deg: f32,
    pub relax: u32,
}

fn relaxed(pos: &[V3], tris: &[[u32; 3]], iters: u32) -> Vec<V3> {
    let mut p = pos.to_vec();
    for _ in 0..iters {
        let (mut sum, mut cnt) = (vec![[0f32; 3]; p.len()], vec![0f32; p.len()]);
        for t in tris {
            for k in 0..3 {
                let (a, b) = (t[k] as usize, t[(k + 1) % 3] as usize);
                sum[a] = add(sum[a], p[b]);
                sum[b] = add(sum[b], p[a]);
                cnt[a] += 1.0;
                cnt[b] += 1.0;
            }
        }
        for v in 0..p.len() {
            if cnt[v] > 0.0 {
                p[v] = lerp(p[v], mul(sum[v], 1.0 / cnt[v]), 0.5);
            }
        }
    }
    p
}

pub fn unwrap(pos: &[V3], tris: &[[u32; 3]], o: &Opts) -> Unwrapped {
    let ch = charts::grow(&relaxed(pos, tris, o.relax), tris, o.cone_deg, o.min_tris);
    let mut local = vec![u32::MAX; pos.len()];
    let mut by_chart: Vec<Vec<u32>> = vec![Vec::new(); ch.n];
    for (t, c) in ch.of.iter().enumerate() {
        by_chart[*c as usize].push(t as u32);
    }
    let mut parts: Vec<(Vec<u32>, Vec<[u32; 3]>)> = Vec::with_capacity(ch.n);
    for list in &by_chart {
        let (mut verts, mut ts) = (Vec::new(), Vec::with_capacity(list.len()));
        for &t in list {
            ts.push(tris[t as usize].map(|v| {
                if local[v as usize] == u32::MAX {
                    local[v as usize] = verts.len() as u32;
                    verts.push(v);
                }
                local[v as usize]
            }));
        }
        for v in &verts {
            local[*v as usize] = u32::MAX;
        }
        parts.push((verts, ts));
    }
    let flatten_all = |parts: &[(Vec<u32>, Vec<[u32; 3]>)]| {
        crate::par::rows(parts.len() as u32, &|i| {
            let (verts, ts) = &parts[i as usize];
            let p: Vec<V3> = verts.iter().map(|v| pos[*v as usize]).collect();
            lscm::flatten(&p, ts)
        })
    };
    let mut flat = flatten_all(&parts);
    let mut cone = o.cone_deg;
    let mut settled = vec![false; parts.len()];
    for round in 1..=3 {
        cone *= 0.7;
        let bad: Vec<usize> = (0..parts.len()).filter(|i| !settled[*i] && flat[*i].bad()).collect();
        if bad.is_empty() {
            break;
        }
        let mut extra: Vec<(Vec<u32>, Vec<[u32; 3]>)> = Vec::new();
        let mut again: Vec<usize> = Vec::new();
        for &i in &bad {
            let (verts, ts) = &parts[i];
            let p: Vec<V3> = verts.iter().map(|v| pos[*v as usize]).collect();
            let sub = charts::grow(&p, ts, cone, o.min_tris >> (2 * round));
            let mut pieces: Vec<(Vec<u32>, Vec<[u32; 3]>)> = vec![(Vec::new(), Vec::new()); sub.n];
            let mut seen: Vec<Vec<u32>> = vec![vec![u32::MAX; verts.len()]; if sub.n > 1 { sub.n } else { 0 }];
            if sub.n <= 1 && round < 3 {
                continue;
            }
            if sub.n <= 1 {
                let proj = lscm::flatten_by_projection(&p, ts);
                if proj.flips < flat[i].flips || (proj.flips == 0 && flat[i].flips > 0) {
                    flat[i] = proj;
                }
                settled[i] = true;
                continue;
            }
            for (t, c) in sub.of.iter().enumerate() {
                let c = *c as usize;
                let tri = ts[t].map(|v| {
                    if seen[c][v as usize] == u32::MAX {
                        seen[c][v as usize] = pieces[c].0.len() as u32;
                        pieces[c].0.push(verts[v as usize]);
                    }
                    seen[c][v as usize]
                });
                pieces[c].1.push(tri);
            }
            parts[i] = pieces.remove(0);
            extra.extend(pieces);
            again.push(i);
        }
        let redo = flatten_all(&again.iter().map(|i| parts[*i].clone()).collect::<Vec<_>>());
        for (k, f) in again.iter().zip(redo) {
            flat[*k] = f;
        }
        flat.extend(flatten_all(&extra));
        settled.resize(parts.len() + extra.len(), false);
        parts.extend(extra);
    }
    for i in 0..parts.len() {
        if flat[i].sprawl > 40.0 {
            let p: Vec<V3> = parts[i].0.iter().map(|v| pos[*v as usize]).collect();
            flat[i] = lscm::flatten_by_projection(&p, &parts[i].1);
        }
    }
    let mut singles: Vec<(Vec<u32>, Vec<[u32; 3]>)> = Vec::new();
    let mut redo: Vec<usize> = Vec::new();
    for i in 0..parts.len() {
        if flat[i].flips == 0 || parts[i].1.len() < 2 {
            continue;
        }
        let (verts, ts) = &parts[i];
        let area = |t: &[u32; 3]| {
            let (a, b, c) = (flat[i].uv[t[0] as usize], flat[i].uv[t[1] as usize], flat[i].uv[t[2] as usize]);
            (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
        };
        let (keep, out): (Vec<[u32; 3]>, Vec<[u32; 3]>) = ts.iter().partition(|t| area(t) > 0.0);
        for t in &out {
            singles.push((t.map(|v| verts[v as usize]).to_vec(), vec![[0, 1, 2]]));
        }
        let mut map = vec![u32::MAX; verts.len()];
        let (mut nv, mut nt) = (Vec::new(), Vec::with_capacity(keep.len()));
        for t in &keep {
            nt.push(t.map(|v| {
                if map[v as usize] == u32::MAX {
                    map[v as usize] = nv.len() as u32;
                    nv.push(verts[v as usize]);
                }
                map[v as usize]
            }));
        }
        parts[i] = (nv, nt);
        redo.push(i);
    }
    if !redo.is_empty() {
        let again = flatten_all(&redo.iter().map(|i| parts[*i].clone()).collect::<Vec<_>>());
        for (k, f) in redo.iter().zip(again) {
            flat[*k] = f;
        }
        flat.extend(flatten_all(&singles));
        parts.extend(singles);
    }
    let live: Vec<usize> = (0..parts.len()).filter(|i| !parts[*i].1.is_empty()).collect();
    let parts: Vec<(Vec<u32>, Vec<[u32; 3]>)> = live.iter().map(|i| parts[*i].clone()).collect();
    let mut flat_live = Vec::with_capacity(live.len());
    let mut flat_all: Vec<Option<lscm::Flat>> = flat.into_iter().map(Some).collect();
    for i in &live {
        flat_live.extend(flat_all[*i].take());
    }
    let flat = flat_live;
    let input: Vec<(&[[f32; 2]], &[[u32; 3]])> = flat.iter().zip(&parts).map(|(f, p)| (f.uv.as_slice(), p.1.as_slice())).collect();
    let packed = pack::pack(&input, o.size, o.pad);
    let mut m = Mesh::new();
    let mat = m.mat(o.mat);
    let res = o.size as f32;
    let mut by_tri: std::collections::HashMap<[u32; 3], Vec<u32>> = std::collections::HashMap::new();
    for (i, t) in tris.iter().enumerate().rev() {
        let mut k = *t;
        k.sort_unstable();
        by_tri.entry(k).or_default().push(i as u32);
    }
    let mut corner_uv = vec![[[0f32; 2]; 3]; tris.len()];
    for ((verts, ts), (f, pl)) in parts.iter().zip(flat.iter().zip(&packed.place)) {
        let base = m.nv() as u32;
        for (k, v) in verts.iter().enumerate() {
            let (x, y) = (f.uv[k][0], f.uv[k][1]);
            let uv = [((x * pl[0] - y * pl[1]) * pl[4] + pl[2]) / res, ((x * pl[1] + y * pl[0]) * pl[4] + pl[3]) / res];
            m.push(pos[*v as usize], Y, uv, [255; 4]);
        }
        for t in ts {
            m.push_tri(base + t[0], base + t[1], base + t[2], mat);
            let g = t.map(|v| verts[v as usize]);
            let mut k = g;
            k.sort_unstable();
            if let Some(src) = by_tri.get_mut(&k).and_then(|l| l.pop()) {
                for c in 0..3 {
                    let j = (0..3).find(|j| g[*j] == tris[src as usize][c]).unwrap_or(c);
                    corner_uv[src as usize][c] = m.uv[(base + t[j]) as usize];
                }
            }
        }
    }
    normals::auto(&mut m, o.crease_deg);
    let stretch = flat.iter().fold((f32::INFINITY, 0f32), |(lo, hi), f| (lo.min(f.stretch.0), hi.max(f.stretch.1)));
    Unwrapped { mesh: m, charts: parts.len(), small: parts.iter().filter(|p| p.1.len() < 30).count(), conformal: flat.iter().filter(|f| f.conformal).count(), fill: packed.fill, density: packed.density, stretch, flips: flat.iter().map(|f| f.flips).sum(), corner_uv }
}

pub fn positions(m: &Mesh, by_mat: bool) -> (Vec<V3>, Vec<[u32; 3]>, Vec<u32>) {
    let w = topo::weld(&m.pos, 0.0);
    let mut ids: BTreeMap<(u32, u16), u32> = BTreeMap::new();
    let mut pos = Vec::new();
    let (mut tris, mut orig) = (Vec::new(), Vec::new());
    for t in 0..m.nt() {
        let mat = if by_mat { m.tri_mat[t] } else { 0 };
        let tri = m.tri(t).map(|v| {
            let key = (w.class[v], mat);
            *ids.entry(key).or_insert_with(|| {
                pos.push(m.pos[v]);
                (pos.len() - 1) as u32
            })
        });
        if tri[0] != tri[1] && tri[1] != tri[2] && tri[0] != tri[2] {
            tris.push(tri);
            orig.push(t as u32);
        }
    }
    (pos, tris, orig)
}

pub fn rebuild(orig: &Mesh, tri_orig: &[u32], corner_uv: &[[V2; 3]], into_uv2: bool) -> Mesh {
    let mut out = orig.clone();
    out.idx.clear();
    out.tri_mat.clear();
    if into_uv2 && out.uv2.is_empty() {
        out.uv2 = vec![[0.0; 2]; out.nv()];
    }
    let nv = orig.nv();
    let mut first: Vec<Option<[u32; 2]>> = vec![None; nv];
    let mut more: HashMap<(u32, [u32; 2]), u32> = HashMap::new();
    for (pt, &ot) in tri_orig.iter().enumerate() {
        let mut ids = [0u32; 3];
        for c in 0..3 {
            let ov = orig.idx[ot as usize * 3 + c];
            let uv = corner_uv[pt][c];
            let bits = uv.map(|x| (x + 0.0).to_bits());
            let id = match first[ov as usize] {
                None => {
                    first[ov as usize] = Some(bits);
                    ov
                }
                Some(b) if b == bits => ov,
                Some(_) => *more.entry((ov, bits)).or_insert_with(|| out.push_copy(ov)),
            };
            if into_uv2 { out.uv2[id as usize] = uv } else { out.uv[id as usize] = uv }
            ids[c] = id;
        }
        out.push_tri(ids[0], ids[1], ids[2], orig.tri_mat[ot as usize]);
    }
    out.compact();
    out
}
