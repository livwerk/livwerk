use crate::ray::Bvh;
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use std::collections::HashMap;

fn find(uf: &mut [u32], mut a: u32) -> u32 {
    while uf[a as usize] != a {
        uf[a as usize] = uf[uf[a as usize] as usize];
        a = uf[a as usize];
    }
    a
}

pub fn has_uv(m: &Mesh) -> bool {
    m.uv.iter().any(|u| u[0] != 0.0 || u[1] != 0.0)
}

pub fn carry_uv(from: &Mesh, out: &Mesh) -> Mesh {
    let mut uf: Vec<u32> = (0..from.nv() as u32).collect();
    for t in 0..from.nt() {
        let [a, b, c] = from.tri(t);
        for (x, y) in [(a, b), (b, c)] {
            let (rx, ry) = (find(&mut uf, x as u32), find(&mut uf, y as u32));
            if rx != ry {
                uf[rx.max(ry) as usize] = rx.min(ry);
            }
        }
    }
    let chart: Vec<u32> = (0..from.nt()).map(|t| find(&mut uf, from.tri(t)[0] as u32)).collect();
    let soup: Vec<[V3; 3]> = (0..from.nt()).map(|t| from.tri_pos(t)).collect();
    let all = Bvh::build(&soup);
    let (lo, hi) = from.bounds();
    let reach = len(sub(hi, lo)) * 2.0 + 1.0;
    let mut members: HashMap<u32, Vec<u32>> = HashMap::new();
    for (t, c) in chart.iter().enumerate() {
        members.entry(*c).or_default().push(t as u32);
    }
    let mut trees: HashMap<u32, (Bvh, Vec<u32>)> = HashMap::new();
    let uv_at = |t: usize, p: V3| -> V2 {
        let w = crate::carry::bary(&soup[t], p);
        let tri = from.tri(t);
        [0, 1].map(|k| (0..3).map(|i| from.uv[tri[i]][k] * w[i]).sum::<f32>())
    };
    let mut res = Mesh { mats: out.mats.clone(), ..Mesh::default() };
    res.append(out, Xf::ID);
    res.idx.clear();
    res.tri_mat.clear();
    let mut owner: Vec<u32> = vec![u32::MAX; out.nv()];
    let mut copies: HashMap<(u32, u32), u32> = HashMap::new();
    let mut t = 0;
    while t < out.nt() {
        let [a, b, c] = out.tri(t);
        let quad = t + 1 < out.nt() && { let [a2, c2, d] = out.tri(t + 1); a2 == a && c2 == c && d != b };
        let corners: Vec<usize> = if quad { vec![a, b, c, out.tri(t + 1)[2]] } else { vec![a, b, c] };
        let center = mul(corners.iter().fold([0f32; 3], |s, v| add(s, out.pos[*v])), 1.0 / corners.len() as f32);
        let Some((ct, _, _)) = all.nearest(center, reach) else {
            t += if quad { 2 } else { 1 };
            continue;
        };
        let ch = chart[ct as usize];
        let (tree, list) = trees.entry(ch).or_insert_with(|| {
            let list = members[&ch].clone();
            let s: Vec<[V3; 3]> = list.iter().map(|t| soup[*t as usize]).collect();
            (Bvh::build(&s), list)
        });
        let ids: Vec<u32> = corners
            .iter()
            .map(|&v| {
                let (lt, q, _) = tree.nearest(out.pos[v], reach).unwrap();
                let uv = uv_at(list[lt as usize] as usize, q);
                if owner[v] == u32::MAX || owner[v] == ch {
                    owner[v] = ch;
                    res.uv[v] = uv;
                    v as u32
                } else {
                    *copies.entry((v as u32, ch)).or_insert_with(|| {
                        let id = res.push_copy(v as u32);
                        res.uv[id as usize] = uv;
                        id
                    })
                }
            })
            .collect();
        let mat = out.tri_mat[t];
        res.push_tri(ids[0], ids[1], ids[2], mat);
        if quad {
            res.push_tri(ids[0], ids[2], ids[3], mat);
            t += 2;
        } else {
            t += 1;
        }
    }
    res
}
