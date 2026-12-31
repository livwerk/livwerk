use crate::stage::{Obj, Stage};
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use std::collections::{BTreeMap, HashMap, HashSet};

const TRIES: usize = 400;

struct Shape {
    mesh: Mesh,
    size: f32,
    area: f64,
    shade: f64,
    spots: HashSet<[i32; 3]>,
    by: HashMap<i32, Vec<usize>>,
}

fn edges(m: &Mesh, t: usize) -> [f32; 3] {
    let p = m.tri_pos(t);
    [0, 1, 2].map(|k| dist(p[k], p[(k + 1) % 3]))
}

fn frame(p: [V3; 3]) -> Option<Xf> {
    let (a, b) = (sub(p[1], p[0]), sub(p[2], p[0]));
    let n = cross(a, b);
    (len(a) > 1e-7 && len(n) > dot(a, a) * 0.02).then(|| {
        let (u, w) = (norm(a), norm(n));
        Xf { x: u, y: cross(w, u), z: w, t: p[0] }
    })
}

impl Shape {
    fn of(o: &Obj) -> Shape {
        let mut mesh = o.mesh.clone();
        mesh.transform(o.xf);
        let size = (mesh.area().sqrt() as f32).max(1e-6);
        let cell = size * 1e-3;
        let spots = mesh.pos.iter().map(|p| p.map(|x| (x / cell).round() as i32)).collect();
        let mut by: HashMap<i32, Vec<usize>> = HashMap::new();
        (0..mesh.nt()).for_each(|t| by.entry((edges(&mesh, t).iter().sum::<f32>() / (size * 1e-3)).round() as i32).or_default().push(t));
        let shade = mesh.col.iter().map(|c| c[0] as f64 + c[1] as f64 + c[2] as f64).sum::<f64>() / mesh.nv().max(1) as f64;
        Shape { area: mesh.area(), size, shade, spots, by, mesh }
    }

    fn holds(&self, p: V3) -> bool {
        let at = p.map(|x| x / (self.size * 1e-3));
        let (a, b) = (at.map(|x| (x - 0.2).round() as i32), at.map(|x| (x + 0.2).round() as i32));
        (0..8).any(|c| self.spots.contains(&[0, 1, 2].map(|k| if c >> k & 1 == 0 { a[k] } else { b[k] })))
    }

    fn onto(&self, o: &Shape) -> Option<Xf> {
        let off = |a: f64, b: f64, tol: f64| (a - b).abs() > tol * a.abs().max(b.abs()).max(1e-20);
        if off(self.area, o.area, 1e-3) || (self.shade - o.shade).abs() > 90.0 {
            return None;
        }
        let m = &self.mesh;
        let rare = |t: &usize| o.by.get(&((edges(m, *t).iter().sum::<f32>() / (self.size * 1e-3)).round() as i32)).map_or(0, Vec::len);
        let mut wide: Vec<usize> = (0..m.nt()).collect();
        wide.sort_by(|a, b| len(m.face_normal(*b)).total_cmp(&len(m.face_normal(*a))));
        let t = wide.into_iter().take(40).filter(|t| rare(t) > 0).min_by_key(rare)?;
        let (from, long) = (frame(m.tri_pos(t))?.inverse()?, edges(m, t));
        let key = (long.iter().sum::<f32>() / (self.size * 1e-3)).round() as i32;
        for s in [key, key - 1, key + 1].iter().filter_map(|k| o.by.get(k)).flatten().take(TRIES) {
            let (other, p) = (edges(&o.mesh, *s), o.mesh.tri_pos(*s));
            for turn in 0..3 {
                if (0..3).any(|k| (other[(k + turn) % 3] - long[k]).abs() > self.size * 5e-4) {
                    continue;
                }
                let Some(to) = frame([0, 1, 2].map(|k| p[(k + turn) % 3])) else { continue };
                let x = to.mul(from);
                if m.pos.iter().all(|p| o.holds(x.point(*p))) {
                    return Some(x);
                }
            }
        }
        None
    }
}

pub fn same(st: &mut Stage, ids: &mut Vec<String>) {
    let mut by: BTreeMap<(usize, Vec<(String, usize)>), Vec<String>> = BTreeMap::new();
    for id in ids.iter().filter(|i| st.objs[*i].inst.is_empty() && st.objs[*i].mesh.nt() > 0) {
        let m = &st.objs[id].mesh;
        let mut count: BTreeMap<String, usize> = BTreeMap::new();
        m.tri_mat.iter().for_each(|k| *count.entry(m.mats.get(*k as usize).cloned().unwrap_or_default()).or_default() += 1);
        by.entry((m.nt(), count.into_iter().collect())).or_default().push(id.clone());
    }
    for list in by.into_values().filter(|l| l.len() > 1) {
        let mut left: Vec<(String, Shape)> = crate::par::rows(list.len() as u32, &|i| (list[i as usize].clone(), Shape::of(&st.objs[&list[i as usize]])));
        while left.len() > 1 {
            let (head, first) = left.remove(0);
            let found = crate::par::rows(left.len() as u32, &|i| first.onto(&left[i as usize].1));
            let mut at = vec![Xf::ID];
            let mut keep = Vec::new();
            for ((id, s), x) in left.into_iter().zip(found) {
                match x {
                    Some(x) => {
                        at.push(x);
                        st.objs.remove(&id);
                        ids.retain(|i| *i != id);
                    }
                    None => keep.push((id, s)),
                }
            }
            left = keep;
            if at.len() > 1 {
                if let Some(o) = st.objs.get_mut(&head) {
                    (o.mesh, o.xf, o.inst) = (first.mesh, Xf::ID, at);
                }
            }
        }
    }
}
