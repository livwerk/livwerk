use crate::bake::Texel;
use engine_core_mesh::Mesh;
use std::collections::HashMap;

pub(crate) fn fill(m: &Mesh, texels: &[(usize, Texel)], col: &[[f32; 3]], wmax: &[f32], cover: f32) -> Vec<[f32; 3]> {
    let mut ids: HashMap<[i64; 3], u32> = HashMap::new();
    let weld: Vec<u32> = m.pos.iter().map(|p| {
        let k = p.map(|x| (x as f64 / 2e-5).round() as i64);
        let n = ids.len() as u32;
        *ids.entry(k).or_insert(n)
    }).collect();
    let nw = ids.len();
    let (mut vcol, mut vw) = (vec![[0f64; 3]; nw], vec![0f64; nw]);
    for (j, (_, c)) in texels.iter().enumerate() {
        if wmax[j] < cover {
            continue;
        }
        let tri = m.tri(c.tri as usize);
        for (k, b) in [1.0 - c.u - c.v, c.u, c.v].into_iter().enumerate() {
            let v = weld[tri[k]] as usize;
            for ch in 0..3 {
                vcol[v][ch] += col[j][ch] as f64 * b as f64;
            }
            vw[v] += b as f64;
        }
    }
    let known: Vec<bool> = vw.iter().map(|w| *w > 1e-6).collect();
    for v in 0..nw {
        if known[v] {
            vcol[v] = vcol[v].map(|x| x / vw[v]);
        }
    }
    let mut edges: Vec<(u32, u32)> = (0..m.nt()).flat_map(|t| {
        let [a, b, c] = m.tri(t).map(|v| weld[v]);
        [(a, b), (b, c), (c, a)]
    }).filter(|(a, b)| a != b).map(|(a, b)| (a.min(b), a.max(b))).collect();
    edges.sort_unstable();
    edges.dedup();
    let mut seen = known.clone();
    for _ in 0..300 {
        let (mut acc, mut cnt) = (vec![[0f64; 3]; nw], vec![0u32; nw]);
        for &(a, b) in &edges {
            for (s, d) in [(a as usize, b as usize), (b as usize, a as usize)] {
                if seen[s] && !known[d] {
                    for ch in 0..3 {
                        acc[d][ch] += vcol[s][ch];
                    }
                    cnt[d] += 1;
                }
            }
        }
        for v in 0..nw {
            if !known[v] && cnt[v] > 0 {
                vcol[v] = acc[v].map(|x| x / cnt[v] as f64);
                seen[v] = true;
            }
        }
    }
    let n_known = known.iter().filter(|k| **k).count();
    let mean = if n_known > 0 { [0, 1, 2].map(|ch| (0..nw).filter(|v| known[*v]).map(|v| vcol[v][ch]).sum::<f64>() / n_known as f64) } else { [128.0; 3] };
    for v in 0..nw {
        if !seen[v] {
            vcol[v] = mean;
        }
    }
    texels.iter().map(|(_, c)| {
        let tri = m.tri(c.tri as usize);
        let w = [1.0 - c.u - c.v, c.u, c.v];
        [0, 1, 2].map(|ch| (0..3).map(|k| vcol[weld[tri[k]] as usize][ch] * w[k] as f64).sum::<f64>() as f32)
    }).collect()
}
