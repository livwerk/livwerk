use crate::grid::Grid;
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, topo};
use std::collections::HashMap;

const FAR: f32 = 1e9;

thread_local! {
    static SOFT: std::cell::RefCell<(u64, HashMap<[i32; 3], f32>)> = std::cell::RefCell::new((0, HashMap::new()));
}

pub struct Rims {
    segs: Vec<[V3; 2]>,
    grid: Grid,
    id: u64,
}

static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

impl Rims {
    pub fn new(m: &Mesh, reach: f32, hollow: bool) -> Rims {
        let w = topo::weld(&m.pos, 0.0);
        let mut faces: HashMap<(u32, u32), Vec<(usize, V3)>> = HashMap::new();
        for t in 0..m.nt() {
            let v = m.tri(t).map(|v| w.class[v]);
            let p = m.tri_pos(t);
            let n = cross(sub(p[1], p[0]), sub(p[2], p[0]));
            if len(n) < 1e-14 {
                continue;
            }
            for k in 0..3 {
                let (a, b) = (v[k], v[(k + 1) % 3]);
                faces.entry((a.min(b), a.max(b))).or_default().push((t, p[(k + 2) % 3]));
            }
        }
        let mut at = vec![[0.0; 3]; w.n];
        m.pos.iter().zip(&w.class).for_each(|(p, c)| at[*c as usize] = *p);
        let face = steady(m, &w.class, &faces);
        let mut out = Rims { segs: Vec::new(), grid: Grid::new(reach), id: NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed) };
        for ((a, b), l) in faces {
            let [(s, p), (t, q)] = l[..] else { continue };
            let (n, o) = (face[s], face[t]);
            let turn = dot(n, o).clamp(-1.0, 1.0).acos();
            let (from, to) = (at[a as usize], at[b as usize]);
            if turn < 0.14 || (dot(sub(q, from), n) < 0.0) == hollow {
                continue;
            }
            let long = len(sub(to, from)).max(1e-9);
            let high = |x: V3| len(cross(sub(x, from), sub(to, from))) / long;
            if turn < 0.7 && high(p).min(high(q)) / turn > reach * 1.6 {
                continue;
            }
            out.grid.line(from, to, out.segs.len() as u32);
            out.segs.push([from, to]);
        }
        out
    }

    pub fn soft(&self, p: V3) -> f32 {
        const CELL: f32 = 0.04;
        let k = p.map(|x| (x / CELL).floor() as i32);
        SOFT.with(|s| {
            let mut s = s.borrow_mut();
            let me = self.id;
            if s.0 != me || s.1.len() > 200_000 {
                *s = (me, HashMap::new());
            }
            *s.1.entry(k).or_insert_with(|| self.near(k.map(|x| (x as f32 + 0.5) * CELL)))
        })
    }

    pub fn near(&self, p: V3) -> f32 {
        self.grid.near(p).fold(FAR, |best, s| {
            let [a, b] = self.segs[s as usize];
            let ab = sub(b, a);
            let t = (dot(sub(p, a), ab) / dot(ab, ab).max(1e-18)).clamp(0.0, 1.0);
            best.min(dist(p, madd(a, ab, t)))
        })
    }
}

fn steady(m: &Mesh, class: &[u32], faces: &HashMap<(u32, u32), Vec<(usize, V3)>>) -> Vec<V3> {
    let mut out: Vec<V3> = (0..m.nt()).map(|t| { let p = m.tri_pos(t); norm_or(cross(sub(p[1], p[0]), sub(p[2], p[0])), Y) }).collect();
    let mut thin: Vec<(f32, usize, (u32, u32))> = (0..m.nt()).filter_map(|t| {
        let (p, v) = (m.tri_pos(t), m.tri(t).map(|v| class[v]));
        let (long, k) = (0..3).map(|k| (dist(p[k], p[(k + 1) % 3]), k)).max_by(|a, b| a.0.total_cmp(&b.0))?;
        let high = len(cross(sub(p[1], p[0]), sub(p[2], p[0]))) / (long * long).max(1e-18);
        (high < 0.02).then_some((high, t, (v[k].min(v[(k + 1) % 3]), v[k].max(v[(k + 1) % 3]))))
    }).collect();
    thin.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    for (_, t, e) in thin {
        if let Some((o, _)) = faces.get(&e).and_then(|l| l.iter().find(|x| x.0 != t)) {
            out[t] = out[*o];
        }
    }
    out
}
