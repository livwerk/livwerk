use engine_core_base::fm;
use engine_core_mesh::v::*;
use std::collections::HashMap;

pub const KEEP: f32 = -2.0;

pub fn thin(feat: &mut Vec<(u32, u32, bool, f32)>, pos: &[V3], tris: &[[u32; 3]], spur: f32) {
    let idx: HashMap<(u32, u32), usize> = feat.iter().enumerate().map(|(i, f)| ((f.0, f.1), i)).collect();
    let mut alive = vec![true; feat.len()];
    let key = |a: u32, b: u32| (a.min(b), a.max(b));
    for t in tris {
        let es: Vec<usize> = (0..3).filter_map(|k| idx.get(&key(t[k], t[(k + 1) % 3])).copied()).filter(|i| alive[*i]).collect();
        if es.len() == 3 {
            let weak = es.iter().copied().filter(|i| feat[*i].3 > KEEP).max_by(|x, y| feat[*x].3.total_cmp(&feat[*y].3).then(y.cmp(x)));
            if let Some(i) = weak {
                alive[i] = false;
            }
        }
    }
    let n = pos.len();
    let mut nb: Vec<Vec<(u32, usize)>> = vec![Vec::new(); n];
    for (i, f) in feat.iter().enumerate().filter(|(i, _)| alive[*i]) {
        nb[f.0 as usize].push((f.1, i));
        nb[f.1 as usize].push((f.0, i));
    }
    for _ in 0..8 {
        let mut cut = false;
        for v in 0..n {
            if nb[v].len() != 1 {
                continue;
            }
            let (mut prev, (mut cur, e0)) = (v as u32, nb[v][0]);
            let (mut path, mut l) = (vec![e0], dist(pos[v], pos[cur as usize]));
            while nb[cur as usize].len() == 2 && l < spur {
                let nx = if nb[cur as usize][0].0 == prev { nb[cur as usize][1] } else { nb[cur as usize][0] };
                if nx.0 == v as u32 {
                    break;
                }
                l += dist(pos[cur as usize], pos[nx.0 as usize]);
                path.push(nx.1);
                (prev, cur) = (cur, nx.0);
            }
            if nb[cur as usize].len() >= 3 && l < spur && path.iter().all(|i| feat[*i].3 > KEEP) {
                for &i in &path {
                    alive[i] = false;
                    let (a, b) = (feat[i].0 as usize, feat[i].1 as usize);
                    nb[a].retain(|x| x.1 != i);
                    nb[b].retain(|x| x.1 != i);
                }
                cut = true;
            }
        }
        if !cut {
            break;
        }
    }
    let mut k = 0;
    feat.retain(|_| {
        k += 1;
        alive[k - 1]
    });
}

pub fn crowd(feat: &mut Vec<(u32, u32, bool, f32)>, pos: &[V3], nrm: &[V3], r: f32) -> usize {
    let n = pos.len();
    let mut nb: Vec<Vec<u32>> = vec![Vec::new(); n];
    let mut hard = vec![f32::INFINITY; n];
    let mut open = vec![false; n];
    for f in feat.iter() {
        for (a, b) in [(f.0, f.1), (f.1, f.0)] {
            nb[a as usize].push(b);
            hard[a as usize] = hard[a as usize].min(f.3);
            open[a as usize] |= f.3 <= KEEP;
        }
    }
    let verts: Vec<u32> = (0..n as u32).filter(|v| !nb[*v as usize].is_empty()).collect();
    let mut comp = vec![u32::MAX; n];
    let mut clen: Vec<f32> = Vec::new();
    let mut stack: Vec<u32> = Vec::new();
    for &v in &verts {
        if comp[v as usize] != u32::MAX {
            continue;
        }
        let c = clen.len() as u32;
        let mut l = 0f32;
        comp[v as usize] = c;
        stack.push(v);
        while let Some(u) = stack.pop() {
            for &w in &nb[u as usize] {
                if u < w {
                    l += dist(pos[u as usize], pos[w as usize]);
                }
                if comp[w as usize] == u32::MAX {
                    comp[w as usize] = c;
                    stack.push(w);
                }
            }
        }
        clen.push(l);
    }
    let stronger = |u: usize, v: usize| {
        let (cu, cv) = (clen[comp[u] as usize], clen[comp[v] as usize]);
        cu > cv || (cu == cv && (hard[u] < hard[v] || (hard[u] == hard[v] && u < v)))
    };
    let cell = |p: V3| [0, 1, 2].map(|k| fm::floorf(p[k] / r) as i32);
    let mut grid: HashMap<[i32; 3], Vec<u32>> = HashMap::new();
    for &v in &verts {
        grid.entry(cell(pos[v as usize])).or_default().push(v);
    }
    let (mut stamp, mut bd) = (vec![u32::MAX; n], vec![0f32; n]);
    let mut weak = vec![false; n];
    let mut front: Vec<(f32, u32)> = Vec::new();
    for &v in &verts {
        if open[v as usize] {
            continue;
        }
        stamp[v as usize] = v;
        bd[v as usize] = 0.0;
        front.clear();
        front.push((0.0, v));
        while let Some((d, u)) = front.pop() {
            for &w in &nb[u as usize] {
                let dw = d + dist(pos[u as usize], pos[w as usize]);
                if dw <= 2.0 * r && (stamp[w as usize] != v || dw < bd[w as usize]) {
                    stamp[w as usize] = v;
                    bd[w as usize] = dw;
                    front.push((dw, w));
                }
            }
        }
        let (p, c) = (pos[v as usize], cell(pos[v as usize]));
        'look: for x in c[0] - 1..=c[0] + 1 {
            for y in c[1] - 1..=c[1] + 1 {
                for z in c[2] - 1..=c[2] + 1 {
                    for &u in grid.get(&[x, y, z]).map(|g| g.as_slice()).unwrap_or(&[]) {
                        let near = dist(p, pos[u as usize]) < r && dot(nrm[v as usize], nrm[u as usize]) > 0.5;
                        if stamp[u as usize] != v && near && stronger(u as usize, v as usize) {
                            weak[v as usize] = true;
                            break 'look;
                        }
                    }
                }
            }
        }
    }
    let before = feat.len();
    feat.retain(|f| f.3 <= KEEP || !(weak[f.0 as usize] || weak[f.1 as usize]));
    before - feat.len()
}

pub fn bridges(feat: &[(u32, u32, bool, f32)], pos: &[V3], gap: f32) -> Vec<(u32, u32)> {
    let n = pos.len();
    let mut nb: Vec<Vec<u32>> = vec![Vec::new(); n];
    for f in feat {
        nb[f.0 as usize].push(f.1);
        nb[f.1 as usize].push(f.0);
    }
    let none = vec![false; n];
    let ends: Vec<(u32, V3)> = (0..n)
        .filter(|v| nb[*v].len() == 1)
        .map(|v| {
            let a = crate::rt_feat::along(v as u32, nb[v][0], &nb, pos, gap, &none);
            (v as u32, norm_or(sub(pos[v], a), X))
        })
        .collect();
    let cell = |p: V3| [0, 1, 2].map(|k| fm::floorf(p[k] / gap) as i32);
    let mut grid: HashMap<[i32; 3], Vec<usize>> = HashMap::new();
    for (i, e) in ends.iter().enumerate() {
        grid.entry(cell(pos[e.0 as usize])).or_default().push(i);
    }
    let mut out = Vec::new();
    for (i, &(a, da)) in ends.iter().enumerate() {
        let c = cell(pos[a as usize]);
        for x in c[0] - 1..=c[0] + 1 {
            for y in c[1] - 1..=c[1] + 1 {
                for z in c[2] - 1..=c[2] + 1 {
                    for &j in grid.get(&[x, y, z]).map(|g| g.as_slice()).unwrap_or(&[]) {
                        let (b, db) = ends[j];
                        let w = sub(pos[b as usize], pos[a as usize]);
                        let d = len(w);
                        if j > i && d > 0.0 && d < gap && dot(da, mul(w, 1.0 / d)) > 0.866 && dot(db, mul(w, -1.0 / d)) > 0.866 {
                            out.push((a, b));
                        }
                    }
                }
            }
        }
    }
    out
}
