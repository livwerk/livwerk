use crate::suv::{self, WQ0};
use crate::suv_work::{Work, d3, uv_area};
use crate::low::steps::weigh;
use crate::ray::Bvh;
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, normals, topo};
use std::collections::{BTreeMap, BinaryHeap};

pub struct Opts {
    pub target: usize,
    pub max_error: f32,
    pub uv_weight: f32,
    pub seam_weight: f32,
    pub only: Option<Vec<bool>>,
}

pub struct Stats {
    pub before: usize,
    pub tris: usize,
    pub error: f32,
    pub collapses: usize,
    pub stopped_early: bool,
    pub seam_edges: usize,
    pub wedges: (usize, usize),
}

fn edge_plane(w: &mut Work, a: u32, b: u32, t: u32, k: f64) {
    let (pa, pb, f) = (d3(w.pos[a as usize]), d3(w.pos[b as usize]), d3(w.orig[t as usize]));
    let e = [pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]];
    let n = [e[1] * f[2] - e[2] * f[1], e[2] * f[0] - e[0] * f[2], e[0] * f[1] - e[1] * f[0]];
    let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if l > 0.0 {
        let n = [n[0] / l, n[1] / l, n[2] / l];
        let q = suv::plane(n, -(n[0] * pa[0] + n[1] * pa[1] + n[2] * pa[2]), l * l * k);
        for v in [a, b] {
            w.bq[v as usize] = suv::qadd(&w.bq[v as usize], &q);
            w.weight[v as usize] += l * l * k;
        }
    }
}

pub fn simplify(m: &Mesh, o: &Opts, crease: f32) -> (Mesh, Stats) {
    let wl = topo::weld(&m.pos, 0.0);
    let nc = wl.n;
    let two = |v: usize| m.uv2.get(v).copied().unwrap_or([0.0; 2]);
    let mut wid: BTreeMap<(u32, [u32; 4], u16), u32> = BTreeMap::new();
    let mut wuv: Vec<[f32; 2]> = Vec::new();
    let mut wcol: Vec<[f32; 7]> = Vec::new();
    let (mut tris, mut twed, mut tmat, mut tsel, mut was) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for t in 0..m.nt() {
        let tri = m.tri(t);
        let c = tri.map(|v| wl.class[v]);
        if c[0] == c[1] || c[1] == c[2] || c[0] == c[2] {
            continue;
        }
        let mat = m.tri_mat[t];
        let wd = tri.map(|v| {
            let n = wid.len() as u32;
            let x = *wid.entry((wl.class[v], [m.uv[v][0], m.uv[v][1], two(v)[0], two(v)[1]].map(|x| (x + 0.0).to_bits()), mat)).or_insert_with(|| {
                wuv.push(m.uv[v]);
                wcol.push([0.0; 7]);
                n
            });
            (0..7).for_each(|k| wcol[x as usize][k] += match k { 0..4 => m.col[v][k] as f32, 4 => 1.0, _ => two(v)[k - 5] });
            x
        });
        tris.push(c);
        twed.push(wd);
        was.push(tri);
        tmat.push(mat);
        tsel.push(o.only.as_ref().is_none_or(|s| s[t]));
    }
    drop(wid);
    let (nt, nw) = (tris.len(), wuv.len());
    let sheets = (!m.uv2.is_empty()).then(|| {
        let own: Vec<u32> = (0..nw as u32).collect();
        topo::components(&twed.iter().flatten().copied().collect::<Vec<_>>(), &own, nw)
    });
    let pos: Vec<V3> = wl.rep.iter().map(|r| m.pos[*r as usize]).collect();
    let (mut a3, mut a2) = (0f64, 0f64);
    for t in 0..nt {
        let p = tris[t].map(|v: u32| pos[v as usize]);
        a3 += len(cross(sub(p[1], p[0]), sub(p[2], p[0]))) as f64 * 0.5;
        let s = twed[t].map(|x: u32| [wuv[x as usize][0] as f64, wuv[x as usize][1] as f64]);
        a2 += uv_area(s[0], s[1], s[2]).abs() * 0.5;
    }
    let kuv = if a2 > 1e-20 { (a3 / a2).sqrt() * o.uv_weight.max(0.0) as f64 } else { 0.0 };
    let orig: Vec<V3> = tris.iter().map(|t| norm(cross(sub(pos[t[1] as usize], pos[t[0] as usize]), sub(pos[t[2] as usize], pos[t[0] as usize])))).collect();
    let uv: Vec<[f64; 2]> = wuv.iter().map(|x| [x[0] as f64 * kuv, x[1] as f64 * kuv]).collect();
    let uvsign: Vec<i8> = twed.iter().map(|x| {
        let s = uv_area(uv[x[0] as usize], uv[x[1] as usize], uv[x[2] as usize]);
        if s > 0.0 { 1 } else if s < 0.0 { -1 } else { 0 }
    }).collect();
    let mut w = Work { pos, tris, twed, alive: vec![true; nt], vtris: vec![Vec::new(); nc], locked: vec![false; nc], stamp: vec![0; nc], orig, uvsign, uv, wq: vec![WQ0; nw], bq: vec![[0.0; 10]; nc], weight: vec![0.0; nc] };
    let mut edges: Vec<(u32, u32, u32)> = Vec::with_capacity(nt * 3);
    for t in 0..nt {
        let (tri, wd) = (w.tris[t], w.twed[t]);
        if let Some((q, a)) = suv::face(tri.map(|v| d3(w.pos[v as usize])), wd.map(|x| w.uv[x as usize])) {
            for k in 0..3 {
                w.wq[wd[k] as usize] = suv::wadd(&w.wq[wd[k] as usize], &q);
                w.weight[tri[k] as usize] += a;
            }
        }
        for k in 0..3 {
            let (a, b) = (tri[k], tri[(k + 1) % 3]);
            edges.push((a.min(b), a.max(b), t as u32));
            w.vtris[tri[k] as usize].push(t as u32);
            if !tsel[t] {
                w.locked[tri[k] as usize] = true;
            }
        }
    }
    edges.sort_unstable();
    let wedge_at = |w: &Work, t: u32, v: u32| w.twed[t as usize][w.tris[t as usize].iter().position(|x| *x == v).unwrap_or(0)];
    let mut seams = 0;
    let mut i = 0;
    while i < edges.len() {
        let mut j = i + 1;
        while j < edges.len() && edges[j].0 == edges[i].0 && edges[j].1 == edges[i].1 {
            j += 1;
        }
        let (a, b, t) = edges[i];
        if j - i == 1 {
            edge_plane(&mut w, a, b, t, 10.0);
        } else if j - i == 2 {
            let t2 = edges[i + 1].2;
            if wedge_at(&w, t, a) != wedge_at(&w, t2, a) || wedge_at(&w, t, b) != wedge_at(&w, t2, b) {
                seams += 1;
                edge_plane(&mut w, a, b, t, o.seam_weight.max(0.0) as f64);
                edge_plane(&mut w, a, b, t2, o.seam_weight.max(0.0) as f64);
            }
        } else {
            w.locked[a as usize] = true;
            w.locked[b as usize] = true;
        }
        i = j;
    }
    wcol.iter_mut().for_each(|c| [0, 1, 2, 3, 5, 6].into_iter().for_each(|k| c[k] /= c[4].max(1.0)));
    let mut heap = BinaryHeap::new();
    i = 0;
    while i < edges.len() {
        let (a, b, _) = edges[i];
        if let Some(c) = w.candidate(a, b) {
            heap.push(c);
        }
        while i < edges.len() && edges[i].0 == a && edges[i].1 == b {
            i += 1;
        }
    }
    drop(edges);
    let fixed = tsel.iter().filter(|x| !**x).count();
    let mut live = nt - fixed;
    let mut stats = Stats { before: live, tris: live, error: 0.0, collapses: 0, stopped_early: false, seam_edges: seams, wedges: (nw, 0) };
    while live > o.target {
        let Some(c) = heap.pop() else { break };
        let (a, b) = (c.a, c.b);
        if c.stamp != (w.stamp[a as usize], w.stamp[b as usize]) {
            continue;
        }
        let err = (c.cost / (w.weight[a as usize] + w.weight[b as usize]).max(1e-30)).sqrt() as f32;
        if o.max_error > 0.0 && err > o.max_error {
            break;
        }
        let Some(plan) = w.plan(a, b) else { continue };
        if !w.safe(a, b, c.to, &plan) {
            continue;
        }
        let near = [a, b].map(|v| dist(c.to, w.pos[v as usize]));
        for g in &plan.groups {
            if g.1 != u32::MAX {
                let k = if near[0] + near[1] > 0.0 { near[0] / (near[0] + near[1]) } else { 0.5 };
                wcol[g.0 as usize] = [0, 1, 2, 3, 4, 5, 6].map(|i| wcol[g.0 as usize][i] * (1.0 - k) + wcol[g.1 as usize][i] * k);
            }
            w.wq[g.0 as usize] = g.2;
            if let Some(s) = suv::best_uv(&g.2, d3(c.to)) {
                w.uv[g.0 as usize] = s;
            }
        }
        for v in [a, b] {
            let ts: Vec<u32> = w.live(v).collect();
            for t in ts {
                for k in 0..3 {
                    if let Some(g) = plan.groups.iter().find(|g| g.1 == w.twed[t as usize][k]) {
                        w.twed[t as usize][k] = g.0;
                    }
                }
            }
        }
        let keep = if w.locked[b as usize] { b } else { a };
        let gone = if keep == a { b } else { a };
        w.pos[keep as usize] = c.to;
        w.bq[keep as usize] = suv::qadd(&w.bq[a as usize], &w.bq[b as usize]);
        w.weight[keep as usize] = w.weight[a as usize] + w.weight[b as usize];
        let moved = core::mem::take(&mut w.vtris[gone as usize]);
        for t in moved {
            if !w.alive[t as usize] {
                continue;
            }
            if w.tris[t as usize].contains(&keep) {
                w.alive[t as usize] = false;
                live -= 1;
            } else {
                for x in &mut w.tris[t as usize] {
                    if *x == gone {
                        *x = keep;
                    }
                }
                w.vtris[keep as usize].push(t);
            }
        }
        let alive = &w.alive;
        w.vtris[keep as usize].retain(|t| alive[*t as usize]);
        w.stamp[keep as usize] += 1;
        w.stamp[gone as usize] += 1;
        stats.collapses += 1;
        stats.error = stats.error.max(err);
        for n in w.neighbors(keep) {
            let alive = &w.alive;
            w.vtris[n as usize].retain(|t| alive[*t as usize]);
            if let Some(c) = w.candidate(keep.min(n), keep.max(n)) {
                heap.push(c);
            }
        }
    }
    drop(heap);
    let mut out = Mesh::new();
    out.mats = m.mats.clone();
    let mut map = vec![u32::MAX; nw];
    let mut second = Vec::new();
    let mut spots: Vec<(V3, u32)> = Vec::new();
    let unscale = if kuv > 0.0 { 1.0 / kuv } else { 0.0 };
    for t in 0..nt {
        if !w.alive[t] {
            continue;
        }
        let (tri, wd) = (w.tris[t], w.twed[t]);
        let mut ix = [0u32; 3];
        for k in 0..3 {
            let x = wd[k] as usize;
            if map[x] == u32::MAX {
                let uv = if kuv > 0.0 { [(w.uv[x][0] * unscale) as f32, (w.uv[x][1] * unscale) as f32] } else { wuv[x] };
                map[x] = out.push(w.pos[tri[k] as usize], Y, uv, [0, 1, 2, 3].map(|i| (wcol[x][i] + 0.5).clamp(0.0, 255.0) as u8));
                second.push([wcol[x][5], wcol[x][6]]);
                spots.push((w.pos[tri[k] as usize], sheets.as_ref().map_or(0, |s| s.0[t])));
            }
            ix[k] = map[x];
        }
        out.push_tri(ix[0], ix[1], ix[2], tmat[t]);
    }
    stats.tris = live;
    stats.stopped_early = live > o.target;
    stats.wedges.1 = out.nv();
    if let Some((of, n)) = sheets {
        if n < 800 {
            let mut parts: Vec<Vec<[usize; 3]>> = vec![Vec::new(); n];
            was.iter().zip(&of).for_each(|(t, c)| parts[*c as usize].push(*t));
            let trees: Vec<Bvh> = crate::par::rows(n as u32, &|c| Bvh::build(&parts[c as usize].iter().map(|t| t.map(|v| m.pos[v])).collect::<Vec<_>>()));
            for (u, (p, c)) in second.iter_mut().zip(&spots) {
                let Some((t, q, _)) = trees[*c as usize].nearest(*p, f32::MAX) else { continue };
                let v = parts[*c as usize][t as usize];
                let k = weigh(q, v.map(|i| m.pos[i]));
                *u = [0, 1].map(|a| (0..3).map(|i| m.uv2[v[i]][a] * k[i]).sum());
            }
        }
        out.uv2 = second;
    }
    normals::auto(&mut out, crease);
    (out, stats)
}
