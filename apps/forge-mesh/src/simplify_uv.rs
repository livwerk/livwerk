use crate::suv::{self, WQ0};
use crate::suv_work::{Chart, uv_area};
use crate::ray::Bvh;
use engine_core_mesh::v::*;
use engine_core_mesh::collapse::{Net, d3, qadd};
use engine_core_mesh::{Mesh, normals, topo};
use std::collections::BTreeMap;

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
    let uv: Vec<[f64; 2]> = wuv.iter().map(|x| [x[0] as f64 * kuv, x[1] as f64 * kuv]).collect();
    let uvsign: Vec<i8> = twed.iter().map(|x| {
        let s = uv_area(uv[x[0] as usize], uv[x[1] as usize], uv[x[2] as usize]);
        if s > 0.0 { 1 } else if s < 0.0 { -1 } else { 0 }
    }).collect();
    let mut w = Net::new(pos, tris, vec![false; nc]);
    let mut c = Chart { twed, uvsign, uv, col: wcol, wq: vec![WQ0; nw], bq: vec![[0.0; 10]; nc] };
    for t in 0..nt {
        let (tri, wd) = (w.tris[t], c.twed[t]);
        if let Some((q, a)) = suv::face(tri.map(|v| d3(w.pos[v as usize])), wd.map(|x| c.uv[x as usize])) {
            for k in 0..3 {
                c.wq[wd[k] as usize] = suv::wadd(&c.wq[wd[k] as usize], &q);
                w.weight[tri[k] as usize] += a;
            }
        }
        if !tsel[t] {
            tri.iter().for_each(|v| w.locked[*v as usize] = true);
        }
    }
    let wedge_at = |w: &Net, c: &Chart, t: u32, v: u32| c.twed[t as usize][w.tris[t as usize].iter().position(|x| *x == v).unwrap_or(0)];
    let plane = |w: &mut Net, c: &mut Chart, (a, b, t): (u32, u32, u32), k: f64| if let Some(q) = w.rim(a, b, t, k) {
        [a, b].iter().for_each(|v| c.bq[*v as usize] = qadd(&c.bq[*v as usize], &q));
    };
    let (mut seams, mut i) = (0, 0);
    while i < w.edges.len() {
        let e = w.edges[i];
        let (a, b, t) = e;
        let n = w.edges[i..].iter().take_while(|e| (e.0, e.1) == (a, b)).count();
        if n == 1 {
            plane(&mut w, &mut c, e, 10.0);
        } else if n == 2 {
            let f = w.edges[i + 1];
            if wedge_at(&w, &c, t, a) != wedge_at(&w, &c, f.2, a) || wedge_at(&w, &c, t, b) != wedge_at(&w, &c, f.2, b) {
                seams += 1;
                [e, f].iter().for_each(|e| plane(&mut w, &mut c, *e, o.seam_weight.max(0.0) as f64));
            }
        } else {
            (w.locked[a as usize], w.locked[b as usize]) = (true, true);
        }
        i += n;
    }
    c.col.iter_mut().for_each(|c| [0, 1, 2, 3, 5, 6].into_iter().for_each(|k| c[k] /= c[4].max(1.0)));
    let before = nt - tsel.iter().filter(|x| !**x).count();
    let done = w.collapse(&mut c, before, o.target, o.max_error);
    let mut stats = Stats { before, tris: done.live, error: done.error, collapses: done.collapses, stopped_early: done.live > o.target, seam_edges: seams, wedges: (nw, 0) };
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
        let (tri, wd) = (w.tris[t], c.twed[t]);
        let mut ix = [0u32; 3];
        for k in 0..3 {
            let x = wd[k] as usize;
            if map[x] == u32::MAX {
                let uv = if kuv > 0.0 { [(c.uv[x][0] * unscale) as f32, (c.uv[x][1] * unscale) as f32] } else { wuv[x] };
                map[x] = out.push(w.pos[tri[k] as usize], Y, uv, [0, 1, 2, 3].map(|i| (c.col[x][i] + 0.5).clamp(0.0, 255.0) as u8));
                second.push([c.col[x][5], c.col[x][6]]);
                spots.push((w.pos[tri[k] as usize], sheets.as_ref().map_or(0, |s| s.0[t])));
            }
            ix[k] = map[x];
        }
        out.push_tri(ix[0], ix[1], ix[2], tmat[t]);
    }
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

pub fn weigh(p: V3, t: [V3; 3]) -> [f32; 3] {
    let (a, b, c) = (sub(t[1], t[0]), sub(t[2], t[0]), sub(p, t[0]));
    let (d0, d1, d2, d3, d4) = (dot(a, a), dot(a, b), dot(b, b), dot(c, a), dot(c, b));
    let det = (d0 * d2 - d1 * d1).max(1e-30);
    let (u, v) = (((d2 * d3 - d1 * d4) / det).clamp(0.0, 1.0), ((d0 * d4 - d1 * d3) / det).clamp(0.0, 1.0));
    [(1.0 - u - v).max(0.0), u, v]
}
