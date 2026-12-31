use crate::mass::Body;
use crate::tnoise::sm;
use engine_core_base::fm;
use engine_core_mesh::normals::corner_angles;
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, Xf, noise, topo};
use std::sync::Arc;

pub struct Want {
    pub depth: f32,
    pub cover: f32,
    pub patch: f32,
    pub steep: f32,
    pub seed: u32,
    pub cell: f32,
}

fn smooth(m: &Mesh) -> Vec<V3> {
    let mut out = vec![[0.0; 3]; m.nv()];
    for t in 0..m.nt() {
        let (p, v) = (m.tri_pos(t), m.tri(t));
        let (n, a) = (norm_or(cross(sub(p[1], p[0]), sub(p[2], p[0])), [0.0; 3]), corner_angles(p));
        (0..3).for_each(|k| out[v[k]] = madd(out[v[k]], n, a[k]));
    }
    out.into_iter().map(|n| norm_or(n, Y)).collect()
}

fn mellow(m: &Mesh, from: &[V3], times: usize, held: bool) -> Vec<V3> {
    let mut edges: Vec<(u32, u32)> = (0..m.nt()).flat_map(|t| { let v = m.tri(t).map(|x| x as u32); [0, 1, 2].map(|k| (v[k].min(v[(k + 1) % 3]), v[k].max(v[(k + 1) % 3]))) }).collect();
    edges.sort_unstable();
    let mut rim = vec![false; m.nv()];
    let mut seen: Vec<(u32, u32)> = Vec::with_capacity(edges.len() / 2);
    for g in edges.chunk_by(|a, b| a == b) {
        if g.len() == 1 && held {
            (rim[g[0].0 as usize], rim[g[0].1 as usize]) = (true, true);
        }
        seen.push(g[0]);
    }
    let mut p = from.to_vec();
    for _ in 0..times {
        let mut sum = vec![([0.0; 3], 0.0f32); p.len()];
        for (a, b) in &seen {
            let (a, b) = (*a as usize, *b as usize);
            sum[a] = (add(sum[a].0, p[b]), sum[a].1 + 1.0);
            sum[b] = (add(sum[b].0, p[a]), sum[b].1 + 1.0);
        }
        for (i, (s, k)) in sum.into_iter().enumerate().filter(|(i, s)| s.1 > 0.0 && !rim[*i]) {
            p[i] = lerp(p[i], mul(s, 1.0 / k), 0.5);
        }
    }
    p
}

fn inward(m: &Mesh, rings: u32) -> Vec<f32> {
    let mut edges: Vec<(u32, u32)> = (0..m.nt()).flat_map(|t| { let v = m.tri(t).map(|x| x as u32); [0, 1, 2].map(|k| (v[k].min(v[(k + 1) % 3]), v[k].max(v[(k + 1) % 3]))) }).collect();
    edges.sort_unstable();
    let mut deep = vec![rings; m.nv()];
    edges.chunk_by(|a, b| a == b).filter(|g| g.len() == 1).for_each(|g| (deep[g[0].0 as usize], deep[g[0].1 as usize]) = (0, 0));
    edges.dedup();
    for r in 0..rings {
        for (a, b) in &edges {
            let (a, b) = (*a as usize, *b as usize);
            if deep[a].min(deep[b]) == r {
                (deep[a], deep[b]) = (deep[a].min(r + 1), deep[b].min(r + 1));
            }
        }
    }
    deep.into_iter().map(|d| d as f32 / rings as f32).collect()
}

fn crumbs(m: &Mesh, least: f32) -> Vec<bool> {
    let mut up: Vec<u32> = (0..m.nv() as u32).collect();
    fn top(up: &mut [u32], mut v: u32) -> u32 {
        while up[v as usize] != v {
            up[v as usize] = up[up[v as usize] as usize];
            v = up[v as usize];
        }
        v
    }
    for t in 0..m.nt() {
        let v = m.tri(t).map(|x| x as u32);
        for k in 1..3 {
            let (a, b) = (top(&mut up, v[0]), top(&mut up, v[k]));
            up[a.max(b) as usize] = a.min(b);
        }
    }
    let mut size = vec![0f32; m.nv()];
    let own: Vec<u32> = (0..m.nt()).map(|t| { let (p, r) = (m.tri_pos(t), top(&mut up, m.tri(t)[0] as u32)); size[r as usize] += len(cross(sub(p[1], p[0]), sub(p[2], p[0]))) * 0.5; r }).collect();
    own.into_iter().map(|r| size[r as usize] > least).collect()
}

fn ground(b: &Body, x: &Xf, steep: f32) -> Mesh {
    let tris: Vec<[V3; 3]> = b.puts.iter().flat_map(|p| { let whole = x.mul(p.x); p.s.tris.iter().map(move |t| t.map(|q| whole.point(q))).collect::<Vec<_>>() }).collect();
    let flat: Vec<V3> = tris.iter().flatten().copied().collect();
    let w = topo::weld(&flat, 1e-6);
    let mut m = Mesh { mats: vec!["default".into()], ..Mesh::default() };
    let mut at = vec![u32::MAX; w.n];
    for (t, p) in tris.iter().enumerate() {
        if norm_or(cross(sub(p[1], p[0]), sub(p[2], p[0])), [0.0, -1.0, 0.0])[1] < steep - 0.6 {
            continue;
        }
        let v = [0, 1, 2].map(|k| { let c = w.class[t * 3 + k] as usize; if at[c] == u32::MAX { at[c] = m.push(p[k], Y, [0.0; 2], [255; 4]) } at[c] });
        if v[0] != v[1] && v[1] != v[2] && v[0] != v[2] {
            m.push_tri(v[0], v[1], v[2], 0);
        }
    }
    m
}

pub fn lay(on: &[(Arc<Body>, Xf)], w: &Want) -> Mesh {
    let mut out = Mesh { mats: vec!["default".into()], ..Mesh::default() };
    for (b, x) in on {
        let mut m = ground(b, x, w.steep);
        crate::cmd_shade::refine(&mut m, w.patch * 0.12, 400_000);
        let see = |m: &Mesh, n: &[V3]| crate::par::rows(m.nv().div_ceil(256) as u32, &|j| (j as usize * 256..(j as usize * 256 + 256).min(m.nv())).map(|i| 0.5 + 0.7 * noise::fbm(mul(m.pos[i], 1.0 / w.patch), 5, 2.0, 0.55, w.seed) + 0.3 * n[i][1] - 4.0 * (w.steep - n[i][1]).max(0.0)).collect::<Vec<_>>()).into_iter().flatten().collect::<Vec<f32>>();
        let calm = |m: &Mesh| { let p = mellow(m, &m.pos, 8, false); let n = smooth(&Mesh { pos: p.clone(), ..m.clone() }); (p, n) };
        let n = calm(&m).1;
        let k = see(&m, &n);
        let mut by: Vec<(f32, f32)> = (0..m.nt()).map(|t| { let (p, v) = (m.tri_pos(t), m.tri(t)); ((k[v[0]] + k[v[1]] + k[v[2]]) / 3.0, len(cross(sub(p[1], p[0]), sub(p[2], p[0])))) }).collect();
        by.sort_by(|a, b| b.0.total_cmp(&a.0));
        let all: f32 = by.iter().map(|x| x.1).sum();
        let mut left = all * w.cover.clamp(0.0, 1.0);
        let Some(line) = by.iter().find(|x| { left -= x.1; left <= 0.0 }).or(by.last()).map(|x| x.0) else { continue };
        let keep: Vec<bool> = (0..m.nt()).map(|t| m.tri(t).iter().any(|v| k[*v] > line - 0.03)).collect();
        m.keep_tris(&keep);
        m.compact();
        let whole = crumbs(&m, w.depth * w.depth * 6.0);
        m.keep_tris(&whole);
        m.compact();
        if m.nt() == 0 {
            continue;
        }
        crate::cmd_shade::refine(&mut m, if w.cell > 0.0 { w.cell } else { w.depth * 0.22 }, 900_000);
        let n = smooth(&m);
        let (soft, up) = calm(&m);
        let k = see(&m, &up);
        let deep = inward(&m, 6);
        let done = crate::par::rows(m.nv().div_ceil(256) as u32, &|j| (j as usize * 256..(j as usize * 256 + 256).min(m.nv())).map(|i| {
            let p = m.pos[i];
            let much = sm(line - 0.01, line + 0.07, k[i]) * sm(0.0, 1.0, deep[i]);
            let puff = |s: f32, seed: u32| { let d = noise::cells(mul(p, 1.0 / (w.depth * s)), seed).0; (1.0 - d * d * 1.3).max(0.0) };
            let (big, small) = (puff(2.6, w.seed + 3), puff(0.9, w.seed + 9));
            let fuzz = noise::perlin(mul(p, 2.2 / w.depth), w.seed + 5);
            let h = w.depth * (fm::sqrtf(much) * (0.25 + 0.5 * big + 0.22 * small + 0.1 * fuzz) - 0.2 * (1.0 - deep[i]) - 0.06);
            let tone = (0.34 + 0.4 * big * much + 0.26 * small + 0.12 * fuzz).clamp(0.2, 1.0);
            let to = norm_or(lerp(n[i], up[i], much), Y);
            (madd(lerp(p, soft[i], much), to, h), [tone, (tone * 1.03).min(1.0), tone * 0.9].map(|x| (x * 255.0) as u8))
        }).collect::<Vec<_>>());
        for (i, (p, c)) in done.into_iter().flatten().enumerate() {
            m.pos[i] = p;
            m.col[i] = [c[0], c[1], c[2], 255];
        }
        m.pos = mellow(&m, &m.pos, 2, true);
        m.nrm = smooth(&m);
        out.append(&m, Xf::ID);
    }
    out
}
