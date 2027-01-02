use crate::rt_graph::{self, Level};
use engine_core_base::fm;
use engine_core_mesh::v::*;

pub fn normals(l: &Level, radius: f32, sharp: f32) -> Vec<V3> {
    let n = l.len();
    if radius <= 0.0 || n == 0 {
        return l.n.clone();
    }
    let area: f32 = l.a.iter().sum();
    let spacing = fm::sqrtf(area / n as f32).max(1e-9);
    let steps = ((radius / spacing) * (radius / spacing)).ceil().clamp(1.0, 400.0) as usize;
    let cut = if sharp > 0.0 { fm::cosf(sharp.to_radians()) } else { -2.0 };
    let mut cur = l.n.clone();
    for _ in 0..steps {
        let next: Vec<V3> = (0..n)
            .map(|i| {
                let mut s = mul(cur[i], l.a[i]);
                for &(j, _) in l.adj(i) {
                    let j = j as usize;
                    if dot(l.n[i], l.n[j]) >= cut {
                        s = madd(s, cur[j], l.a[j]);
                    }
                }
                norm_or(s, cur[i])
            })
            .collect();
        cur = next;
    }
    cur
}

pub fn levels(pos: &[V3], tris: &[[u32; 3]], radius: f32, sharp: f32) -> Vec<Level> {
    let mut first = rt_graph::finest(pos, tris);
    if radius > 0.0 {
        first.n = normals(&first, radius, sharp);
    }
    rt_graph::hierarchy_from(first)
}
