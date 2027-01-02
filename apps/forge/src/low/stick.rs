use super::lumps::{Lump, Shape, tail};
use super::melt::size;
use super::spin::Dots;
use crate::ray::Bvh;
use engine_core_mesh::{Mesh, topo};
use engine_core_mesh::v::*;

pub fn soup(m: &Mesh) -> Vec<[V3; 3]> {
    (0..m.nt()).map(|t| m.tri_pos(t)).collect()
}

fn bare(dots: Vec<(V3, V3)>, at: &Xf, world: &Bvh, off: f32) -> Vec<V3> {
    dots.into_iter().enumerate().filter(|(i, (p, n))| {
        let from = at.point(madd(*p, *n, off * 0.05));
        (0..12u32).any(|k| {
            let d = super::cast::dome(*n, super::cast::rnd(*i as u32, k * 2), super::cast::rnd(*i as u32, k * 2 + 1));
            !world.blocked(from, at.dir(d), 0.0, 1e3, &mut |_, _, _, _| true)
        })
    }).map(|x| x.1.0).collect()
}

pub fn absorb(list: &mut Vec<Lump>, off: f32) -> Vec<String> {
    let small = off * 1.2;
    let near = off * 1.3;
    let groups = list.iter().map(|l| l.apart).max().unwrap_or(0) + 1;
    let worlds: Vec<Bvh> = crate::par::rows(groups as u32, &|g| Bvh::build(&list.iter().filter(|l| l.apart == g as usize && !matches!(l.shape, Shape::Raw)).flat_map(|l| l.at.iter().flat_map(move |x| soup(&l.hi).into_iter().map(move |t| t.map(|p| x.point(p))))).collect::<Vec<_>>()));
    let trees: Vec<Option<Bvh>> = crate::par::rows(list.len() as u32, &|i| { let l = &list[i as usize]; (l.at.len() == 1 && l.bakes()).then(|| Bvh::build(&soup(&l.hi))) });
    let shown: Vec<Vec<V3>> = crate::par::rows(list.len() as u32, &|i| { let l = &list[i as usize]; bare(Dots::of(&l.hi).some(700), &l.at[0], &worlds[l.apart], off) });
    let into: Vec<Option<usize>> = crate::par::rows(list.len() as u32, &|i| {
        let i = i as usize;
        let l = &list[i];
        if !l.bakes() || l.tris.is_some() || shown[i].is_empty() {
            return None;
        }
        (0..list.len()).filter(|j| *j != i && list[*j].apart == l.apart && trees[*j].is_some() && size(&list[*j].hi) > size(&l.hi) * 0.98 && list[*j].hi.area() > l.hi.area()).find(|j| {
            let (a, b) = list[*j].hi.bounds();
            let t = trees[*j].as_ref().expect("刚查过");
            let ends = [&l.at[0], &l.at[l.at.len() - 1]];
            ends.into_iter().all(|x| {
                let miss = shown[i].iter().map(|p| x.point(*p)).filter(|p| (0..3).any(|k| p[k] < a[k] - near || p[k] > b[k] + near) || t.nearest(*p, near).is_none()).count();
                miss * 50 <= shown[i].len()
            })
        })
    });
    let root = |mut i: usize| { let mut k = 0; while let Some(j) = into[i].filter(|_| k < 20) { i = j; k += 1; } i };
    let to: Vec<Option<usize>> = (0..list.len()).map(|i| into[i].map(|_| root(i)).filter(|j| *j != i)).collect();
    let split: Vec<Option<Vec<(usize, Vec<bool>)>>> = crate::par::rows(list.len() as u32, &|i| {
        let i = i as usize;
        let l = &list[i];
        if to[i].is_some() || l.at.len() > 1 || !l.bakes() || l.tris.is_some() || shown[i].is_empty() {
            return None;
        }
        let w = topo::weld(&l.hi.pos, size(&l.hi) * 1e-6);
        let (of, n) = topo::components(&l.hi.idx, &w.class, w.n);
        if n < 8 {
            return None;
        }
        let mut spots: Vec<Vec<V3>> = vec![Vec::new(); n];
        (0..l.hi.nt()).for_each(|t| { let p = l.hi.tri_pos(t); spots[of[t] as usize].push(mul(add(add(p[0], p[1]), p[2]), 1.0 / 3.0)) });
        let hosts: Vec<usize> = (0..list.len()).filter(|j| *j != i && to[*j].is_none() && list[*j].apart == l.apart && trees[*j].is_some() && list[*j].hi.area() > l.hi.area()).collect();
        let homes: Vec<Option<usize>> = spots.iter().map(|s| {
            let some: Vec<V3> = s.iter().step_by((s.len() / 24).max(1)).copied().collect();
            hosts.iter().copied().map(|j| { let t = trees[j].as_ref().expect("刚查过"); (some.iter().filter(|p| t.nearest(**p, near * 1.6).is_some()).count(), j) }).max_by_key(|x| x.0).filter(|x| x.0 * 10 >= some.len() * 9).map(|x| x.1)
        }).collect();
        if homes.iter().filter(|h| h.is_none()).count() * 20 > n {
            return None;
        }
        let mut used: Vec<usize> = homes.iter().flatten().copied().collect();
        used.sort_unstable();
        used.dedup();
        Some(used.into_iter().map(|j| (j, of.iter().map(|c| homes[*c as usize] == Some(j)).collect())).collect())
    });
    let mut hidden = Vec::new();
    let mut kept: Vec<Option<Lump>> = std::mem::take(list).into_iter().map(Some).collect();
    for i in 0..kept.len() {
        if let Some(parts) = &split[i] {
            let Some(l) = kept[i].take() else { continue };
            for (j, on) in parts {
                let Some(home) = kept[*j].as_mut() else { continue };
                let mut m = l.hi.clone();
                m.keep_tris(on);
                home.skin.append(&m, Xf::ID);
                home.note = [home.note.as_str(), &format!("{} lies on the surface, kept only in the texture", tail(&l.name))].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(";");
                home.rough = home.rough.max(near * 1.6);
            }
            continue;
        }
        let gone = to[i].is_some() || shown[i].is_empty() && kept[i].as_ref().is_none_or(|l| l.glimpse.is_empty()) || kept[i].as_ref().is_some_and(|l| l.bakes() && l.tris.is_none() && size(&l.hi) < small);
        let Some(l) = kept[i].take_if(|_| gone) else { continue };
        let Some(home) = to[i].and_then(|j| kept[j].as_mut()) else {
            hidden.push(tail(&l.name).to_string());
            continue;
        };
        for x in &l.at {
            home.skin.append(&l.hi, *x);
            home.skin.append(&l.skin, *x);
        }
        home.glimpse.extend(l.glimpse);
        home.note = [home.note.as_str(), &format!("{} lies on the surface, kept only in the texture", tail(&l.name))].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(";");
        home.rough = home.rough.max(near);
    }
    *list = kept.into_iter().flatten().collect();
    hidden
}
