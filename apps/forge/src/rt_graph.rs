use engine_core_mesh::normals::corner_angles;
use engine_core_mesh::v::*;

pub struct Level {
    pub p: Vec<V3>,
    pub n: Vec<V3>,
    pub a: Vec<f32>,
    pub start: Vec<u32>,
    pub nb: Vec<(u32, f32)>,
    pub phases: Vec<Vec<u32>>,
    pub kids: Vec<[u32; 2]>,
}

impl Level {
    pub fn len(&self) -> usize {
        self.p.len()
    }
    #[inline]
    pub fn adj(&self, i: usize) -> &[(u32, f32)] {
        &self.nb[self.start[i] as usize..self.start[i + 1] as usize]
    }
}

fn csr(n: usize, mut pairs: Vec<(u32, u32, f32)>) -> (Vec<u32>, Vec<(u32, f32)>) {
    pairs.sort_unstable_by(|x, y| x.0.cmp(&y.0).then(x.1.cmp(&y.1)));
    let mut start = vec![0u32; n + 1];
    let mut nb: Vec<(u32, f32)> = Vec::with_capacity(pairs.len());
    let mut k = 0;
    for i in 0..n {
        start[i] = nb.len() as u32;
        while k < pairs.len() && pairs[k].0 as usize == i {
            let (j, mut w) = (pairs[k].1, pairs[k].2);
            k += 1;
            while k < pairs.len() && pairs[k].0 as usize == i && pairs[k].1 == j {
                w += pairs[k].2;
                k += 1;
            }
            nb.push((j, w));
        }
    }
    start[n] = nb.len() as u32;
    (start, nb)
}

fn color(start: &[u32], nb: &[(u32, f32)]) -> Vec<Vec<u32>> {
    let n = start.len() - 1;
    let mut col = vec![u32::MAX; n];
    let mut phases: Vec<Vec<u32>> = Vec::new();
    let mut taken: Vec<u32> = Vec::new();
    for i in 0..n {
        taken.clear();
        for &(j, _) in &nb[start[i] as usize..start[i + 1] as usize] {
            if col[j as usize] != u32::MAX {
                taken.push(col[j as usize]);
            }
        }
        let c = (0..).find(|c| !taken.contains(c)).unwrap();
        col[i] = c;
        if phases.len() <= c as usize {
            phases.push(Vec::new());
        }
        phases[c as usize].push(i as u32);
    }
    phases
}

pub fn finest(pos: &[V3], tris: &[[u32; 3]]) -> Level {
    let n = pos.len();
    let (mut nrm, mut area) = (vec![[0f32; 3]; n], vec![0f32; n]);
    let mut pairs: Vec<(u32, u32, f32)> = Vec::with_capacity(tris.len() * 6);
    for t in tris {
        let p = t.map(|v| pos[v as usize]);
        let fnrm = cross(sub(p[1], p[0]), sub(p[2], p[0]));
        let ar = len(fnrm) * 0.5;
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            if a != b {
                pairs.push((a, b, 1.0));
                pairs.push((b, a, 1.0));
            }
        }
        if ar <= 0.0 {
            continue;
        }
        let fu = mul(fnrm, 0.5 / ar);
        let ang = corner_angles(p);
        for k in 0..3 {
            let v = t[k] as usize;
            nrm[v] = madd(nrm[v], fu, ang[k]);
            area[v] += ar / 3.0;
        }
    }
    pairs.sort_unstable_by(|x, y| x.0.cmp(&y.0).then(x.1.cmp(&y.1)));
    pairs.dedup_by(|x, y| x.0 == y.0 && x.1 == y.1);
    let (start, nb) = csr(n, pairs);
    let phases = color(&start, &nb);
    Level { p: pos.to_vec(), n: nrm.iter().map(|v| norm_or(*v, Y)).collect(), a: area, start, nb, phases, kids: Vec::new() }
}

pub fn coarsen(f: &Level) -> Level {
    let n = f.len();
    let mut cand: Vec<(f32, u32, u32)> = Vec::new();
    for i in 0..n {
        for &(j, _) in f.adj(i) {
            if (j as usize) > i {
                let (ai, aj) = (f.a[i].max(1e-30), f.a[j as usize].max(1e-30));
                let ratio = if ai > aj { ai / aj } else { aj / ai };
                cand.push((dot(f.n[i], f.n[j as usize]) * ratio, i as u32, j));
            }
        }
    }
    cand.sort_unstable_by(|x, y| y.0.total_cmp(&x.0).then(x.1.cmp(&y.1)).then(x.2.cmp(&y.2)));
    let mut parent = vec![u32::MAX; n];
    let mut kids: Vec<[u32; 2]> = Vec::with_capacity(n / 2 + 1);
    for (_, i, j) in cand {
        if parent[i as usize] == u32::MAX && parent[j as usize] == u32::MAX {
            parent[i as usize] = kids.len() as u32;
            parent[j as usize] = kids.len() as u32;
            kids.push([i, j]);
        }
    }
    for i in 0..n {
        if parent[i] == u32::MAX {
            parent[i] = kids.len() as u32;
            kids.push([i as u32, u32::MAX]);
        }
    }
    let m = kids.len();
    let (mut p, mut nn, mut a) = (Vec::with_capacity(m), Vec::with_capacity(m), Vec::with_capacity(m));
    for k in &kids {
        let (mut sp, mut sn, mut sa) = ([0f32; 3], [0f32; 3], 0f32);
        for &c in k.iter().filter(|c| **c != u32::MAX) {
            let w = f.a[c as usize].max(1e-30);
            sp = madd(sp, f.p[c as usize], w);
            sn = madd(sn, f.n[c as usize], w);
            sa += w;
        }
        p.push(mul(sp, 1.0 / sa));
        nn.push(norm_or(sn, f.n[k[0] as usize]));
        a.push(sa);
    }
    let mut pairs: Vec<(u32, u32, f32)> = Vec::with_capacity(f.nb.len());
    for i in 0..n {
        for &(j, w) in f.adj(i) {
            let (a, b) = (parent[i], parent[j as usize]);
            if a != b {
                pairs.push((a, b, w));
            }
        }
    }
    let (start, nb) = csr(m, pairs);
    let phases = color(&start, &nb);
    Level { p, n: nn, a, start, nb, phases, kids }
}

pub fn hierarchy_from(first: Level) -> Vec<Level> {
    let mut levels = vec![first];
    while levels.len() < 40 {
        let last = levels.last().unwrap();
        if last.len() <= 8 {
            break;
        }
        let c = coarsen(last);
        if c.len() as f32 > last.len() as f32 * 0.9 {
            break;
        }
        levels.push(c);
    }
    levels
}
