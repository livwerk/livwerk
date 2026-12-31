use engine_core_base::fm;
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, normals};

pub struct Opts {
    pub r: f32,
    pub pitch: f32,
    pub length: f32,
    pub depth: f32,
    pub segs: u32,
    pub res: u32,
    pub left: bool,
}

fn profile(u: f64) -> f64 {
    let u = u - fm::floor(u);
    if u < 0.0625 || u >= 0.9375 {
        1.0
    } else if u < 0.375 {
        1.0 - (u - 0.0625) / 0.3125
    } else if u < 0.625 {
        0.0
    } else {
        (u - 0.625) / 0.3125
    }
}

pub fn thread(mat: &str, o: &Opts) -> Mesh {
    let mut m = Mesh::new();
    let mid = m.mat(mat);
    let (segs, res) = (o.segs.max(8) as usize, o.res.max(4) as usize);
    let rows = ((o.length / o.pitch).max(0.0) as f64 * res as f64).ceil().max(1.0) as usize + 1;
    let (p, len, r, dep) = (o.pitch as f64, o.length as f64, o.r as f64, o.depth as f64);
    let hand = if o.left { -1.0 } else { 1.0 };
    let tau = 2.0 * fm::PI;
    let ring = |y: f64, i: usize| -> V3 {
        let th = tau * i as f64 / segs as f64;
        let rad = r - dep * (1.0 - profile(y / p - hand * th / tau));
        [(-rad * fm::sin(th)) as f32, y as f32, (rad * fm::cos(th)) as f32]
    };
    let mut grid: Vec<Vec<u32>> = Vec::with_capacity(rows);
    for j in 0..rows {
        let y = len * j as f64 / (rows - 1) as f64;
        grid.push((0..=segs).map(|i| m.push(ring(y, i % segs), [0.0, 1.0, 0.0], [i as f32 / segs as f32, y as f32], [255; 4])).collect());
    }
    for j in 0..rows - 1 {
        for i in 0..segs {
            let (a, b, c, d) = (grid[j][i], grid[j][i + 1], grid[j + 1][i + 1], grid[j + 1][i]);
            m.push_tri(a, b, c, mid);
            m.push_tri(a, c, d, mid);
        }
    }
    for (j, y, top) in [(0usize, 0.0f32, false), (rows - 1, o.length, true)] {
        let c = m.push([0.0, y, 0.0], [0.0, if top { 1.0 } else { -1.0 }, 0.0], [0.5, 0.5], [255; 4]);
        let ids: Vec<u32> = (0..segs).map(|i| {
            let p = m.pos[grid[j][i] as usize];
            m.push(p, [0.0, 1.0, 0.0], [0.5 + p[0] / (2.0 * o.r), 0.5 + p[2] / (2.0 * o.r)], [255; 4])
        }).collect();
        for i in 0..segs {
            let (a, b) = (ids[i], ids[(i + 1) % segs]);
            if top { m.push_tri(c, a, b, mid) } else { m.push_tri(c, b, a, mid) }
        }
    }
    let vol: f32 = (0..m.nt()).map(|t| {
        let [a, b, c] = m.tri_pos(t);
        dot(a, cross(b, c))
    }).sum();
    if vol < 0.0 {
        for t in 0..m.nt() {
            m.idx.swap(t * 3 + 1, t * 3 + 2);
        }
    }
    normals::auto(&mut m, 50.0);
    m
}
