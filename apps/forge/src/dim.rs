use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use std::collections::{HashMap, HashSet};

const MANY: usize = 8_000;
const SAME: f32 = 0.03;
const STEP: usize = 4096;

struct Picks {
    cell: f32,
    own: Vec<u32>,
    by: HashMap<[i32; 3], Vec<u32>>,
}

fn spot(p: V3, cell: f32) -> [i32; 3] {
    p.map(|x| (x / cell).floor() as i32)
}

fn picks(m: &Mesh, reach: f32) -> Option<Picks> {
    let cell = reach * 0.06;
    let mut seen: HashSet<([i32; 3], u8)> = HashSet::new();
    let mut out = Picks { cell, own: Vec::new(), by: HashMap::new() };
    for v in (0..m.nv()).filter(|_| m.nv() >= MANY) {
        let at = spot(m.pos[v], cell);
        if seen.insert((at, (0..3).fold(0u8, |s, k| s | ((m.nrm[v][k] > 0.0) as u8) << k))) {
            out.by.entry(at).or_default().push(out.own.len() as u32);
            out.own.push(v as u32);
        }
    }
    (m.nv() >= MANY && out.own.len() * 3 < m.nv()).then_some(out)
}

impl Picks {
    fn blend(&self, m: &Mesh, v: usize, known: &[f32]) -> Option<f32> {
        let (p, n) = (m.pos[v], m.nrm[v]);
        let (at, mut sum, mut all, mut lo, mut hi, mut many) = (spot(p, self.cell), 0f32, 0f32, f32::MAX, f32::MIN, 0);
        for k in 0..27 {
            for i in self.by.get(&[at[0] + k % 3 - 1, at[1] + k / 3 % 3 - 1, at[2] + k / 9 - 1]).into_iter().flatten() {
                let u = self.own[*i as usize] as usize;
                let w = (1.0 - dist(p, m.pos[u]) / (self.cell * 1.6)).max(0.0) * (dot(n, m.nrm[u]) - 0.5).max(0.0);
                if w > 0.0 {
                    let x = known[*i as usize];
                    (sum, all, lo, hi, many) = (sum + x * w, all + w, lo.min(x), hi.max(x), many + 1);
                }
            }
        }
        (many > 1 && hi - lo < SAME).then(|| sum / all)
    }
}

type Exact<'a> = &'a (dyn Fn(usize, &[usize]) -> Vec<f32> + Sync);

fn each(sizes: &[usize], f: Exact) -> Vec<Vec<f32>> {
    let parts: Vec<(usize, usize)> = sizes.iter().enumerate().flat_map(|(k, n)| (0..n.div_ceil(STEP)).map(move |i| (k, i * STEP))).collect();
    let got = crate::par::rows(parts.len() as u32, &|c| { let (k, from) = parts[c as usize]; f(k, &(from..(from + STEP).min(sizes[k])).collect::<Vec<_>>()) });
    let mut out: Vec<Vec<f32>> = sizes.iter().map(|n| Vec::with_capacity(*n)).collect();
    parts.iter().zip(got).for_each(|((k, _), l)| out[*k].extend(l));
    out
}

pub fn dims(l: &[(&Mesh, f32)], exact: Exact) -> Vec<Vec<f32>> {
    let few = crate::par::rows(l.len() as u32, &|k| picks(l[k as usize].0, l[k as usize].1));
    let known = each(&few.iter().zip(l).map(|(p, x)| p.as_ref().map_or(x.0.nv(), |p| p.own.len())).collect::<Vec<_>>(), &|k, i| exact(k, &i.iter().map(|i| few[k].as_ref().map_or(*i, |p| p.own[*i] as usize)).collect::<Vec<_>>()));
    let full = each(&few.iter().zip(l).map(|(p, x)| if p.is_some() { x.0.nv() } else { 0 }).collect::<Vec<_>>(), &|k, l_| {
        let mut out: Vec<Option<f32>> = l_.iter().map(|v| few[k].as_ref().and_then(|p| p.blend(l[k].0, *v, &known[k]))).collect();
        let lost: Vec<usize> = (0..l_.len()).filter(|i| out[*i].is_none()).collect();
        let got = exact(k, &lost.iter().map(|i| l_[*i]).collect::<Vec<_>>());
        lost.iter().zip(got).for_each(|(i, v)| out[*i] = Some(v));
        out.into_iter().map(|v| v.unwrap_or(0.0)).collect()
    });
    known.into_iter().zip(full).zip(&few).map(|((a, b), p)| if p.is_some() { b } else { a }).collect()
}
