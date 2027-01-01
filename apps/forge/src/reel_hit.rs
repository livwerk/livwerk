use crate::audit::cm;
use crate::reel_cast::Cast;
use crate::solid::{Put, Solid, solids};
use crate::stage::Stage;
use crate::touch::meet;
use engine_core_mesh::v::*;
use std::collections::BTreeMap;
use std::sync::Arc;

fn shapes(st: &Stage, id: &str) -> Vec<(Arc<Solid>, Xf)> {
    let o = &st.objs[id];
    let parts = solids(&o.mesh, &[]);
    o.places().iter().take(200).flat_map(|x| parts.iter().flatten().map(|s| (s.clone(), *x))).take(300).collect()
}

fn deep(a: &[Put], b: &[Put]) -> f32 {
    a.iter().flat_map(|x| b.iter().filter(|y| !x.apart(y, 0.0)).map(move |y| meet(x, y, 0.0).map_or(0.0, |m| m.deep))).fold(0f32, f32::max)
}

pub fn clashes(st: &Stage, c: &Cast, times: &[f32]) -> Vec<String> {
    let all: Vec<Vec<(Arc<Solid>, Xf)>> = c.ids.iter().map(|i| if st.furs.contains_key(i) { Vec::new() } else { shapes(st, i) }).collect();
    let nodes = |i: usize, x: &Xf| -> Vec<Put> { all[i].iter().map(|(s, p)| Put::new(s, x.mul(*p))).collect() };
    let rest: Vec<Vec<Put>> = (0..c.ids.len()).map(|i| nodes(i, &Xf::ID)).collect();
    let size = |l: &[Put]| { let (a, b) = l.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(a, b), n| (vmin(a, n.lo), vmax(b, n.hi))); dist(a, b) };
    let ties = crate::space::Ties::new(st);
    let mut worst: BTreeMap<(usize, usize), (f32, f32)> = BTreeMap::new();
    for t in times {
        let at = c.at(*t);
        let gone = |i: usize| at[i].det().abs() < 1e-6;
        let moved: Vec<usize> = (0..at.len()).filter(|i| at[*i] != Xf::ID && !gone(*i) && !c.physical(*i)).collect();
        let now: BTreeMap<usize, Vec<Put>> = moved.iter().map(|i| (*i, nodes(*i, &at[*i]))).collect();
        let mut pairs = Vec::new();
        for i in &moved {
            for j in 0..at.len() {
                if at[j] != at[*i] && !gone(j) && !(now.contains_key(&j) && j < *i) {
                    pairs.push((*i, j));
                }
            }
        }
        let hits = crate::par::rows(pairs.len() as u32, &|k| {
            let (i, j) = pairs[k as usize];
            let other = now.get(&j).unwrap_or(&rest[j]);
            let small = size(&now[&i]).min(size(other));
            let d = deep(&now[&i], other);
            {
                let tied = ties.objs(&c.ids[i], &c.ids[j]);
                let (k, more) = if tied { (2.0, 0.12) } else { (1.4, 0.02) };
                (d > small * 0.04 + 0.001 && d > deep(&rest[i], &rest[j]) * k + small * more).then_some((i, j, d))
            }
        });
        for (i, j, d) in hits.into_iter().flatten() {
            let w = worst.entry((i, j)).or_insert((0.0, *t));
            if d > w.0 {
                *w = (d, *t);
            }
        }
    }
    let mut l: Vec<_> = worst.into_iter().collect();
    l.sort_by(|a, b| b.1.0.total_cmp(&a.1.0));
    l.into_iter().take(8).map(|((i, j), (d, t))| format!("第 {t:.1} 秒 {} 插进 {} 里 {}", c.ids[i], c.ids[j], cm(d))).collect()
}
