use crate::wall::Wall;
use engine_core_base::fm;
use engine_core_mesh::v::*;
use std::collections::BTreeMap;

pub struct Cell {
    pub n: [u32; 8],
    pub size: f32,
}

pub struct Lattice {
    pub h: f32,
    pub rest: Vec<V3>,
    pub fill: Vec<f32>,
    pub cells: Vec<Cell>,
    pub volume: f32,
}

pub type Bind = Vec<(u32, f32)>;

const CORNER: [[i32; 3]; 8] = [[0, 0, 0], [1, 0, 0], [0, 1, 0], [1, 1, 0], [0, 0, 1], [1, 0, 1], [0, 1, 1], [1, 1, 1]];

pub fn corner(k: usize) -> V3 {
    CORNER[k].map(|c| c as f32 * 2.0 - 1.0)
}

fn spline(d: f32) -> f32 {
    let d = d.abs();
    if d < 0.5 { 0.75 - d * d } else if d < 1.5 { 0.5 * (1.5 - d) * (1.5 - d) } else { 0.0 }
}

fn solve4(mut m: [[f32; 5]; 4]) -> Option<[f32; 4]> {
    for i in 0..4 {
        let p = (i..4).max_by(|a, b| m[*a][i].abs().total_cmp(&m[*b][i].abs()))?;
        m.swap(i, p);
        if m[i][i].abs() < 1e-7 {
            return None;
        }
        for r in 0..4 {
            if r != i {
                let k = m[r][i] / m[i][i];
                let own = m[i];
                (i..5).for_each(|c| m[r][c] -= own[c] * k);
            }
        }
    }
    Some([0, 1, 2, 3].map(|i| m[i][4] / m[i][i]))
}

impl Lattice {
    pub fn new(pos: &[V3], tris: &[[u32; 3]], want: usize) -> Lattice {
        let soup: Vec<[V3; 3]> = tris.iter().map(|t| t.map(|k| pos[k as usize])).collect();
        let (lo, hi) = pos.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| (vmin(l, *p), vmax(h, *p)));
        let mid = mul(add(lo, hi), 0.5);
        let volume: f32 = soup.iter().map(|t| dot(sub(t[0], mid), cross(sub(t[1], mid), sub(t[2], mid))) / 6.0).sum::<f32>().abs();
        let size = sub(hi, lo);
        let whole = (size[0] * size[1] * size[2]).max(1e-12);
        let body = volume.max(whole * 0.02);
        let thin = size[0].min(size[1]).min(size[2]);
        let h = fm::powf(body / want as f32, 1.0 / 3.0).min(thin.max(1e-4) / 2.0).max(fm::powf(whole / 60_000.0, 1.0 / 3.0));
        let n = [0, 1, 2].map(|a| (size[a] / h).ceil().max(1.0) as i32);
        let base = [0, 1, 2].map(|a| mid[a] - n[a] as f32 * h * 0.5);
        let skin = Wall::new(soup.clone(), 0.0);
        let mut touched: BTreeMap<[i32; 3], f32> = BTreeMap::new();
        let key = |p: V3| [0, 1, 2].map(|a| (((p[a] - base[a]) / h).floor() as i32).clamp(0, n[a] - 1));
        for t in &soup {
            let long = len(sub(t[1], t[0])).max(len(sub(t[2], t[0]))).max(len(sub(t[2], t[1])));
            let m = ((long / h * 3.0).ceil() as usize).clamp(1, 400);
            for i in 0..=m {
                for j in 0..=m - i {
                    let (u, v) = (i as f32 / m as f32, j as f32 / m as f32);
                    touched.entry(key(add(t[0], add(mul(sub(t[1], t[0]), u), mul(sub(t[2], t[0]), v))))).or_insert(0.0);
                }
            }
        }
        let all: Vec<[i32; 3]> = (0..n[2]).flat_map(|z| (0..n[1]).flat_map(move |y| (0..n[0]).map(move |x| [x, y, z]))).collect();
        let full = engine_core_trace::par::rows(all.len() as u32, 0, &|k| {
            let c = all[k as usize];
            let at = |o: V3| [0, 1, 2].map(|a| base[a] + (c[a] as f32 + o[a]) * h);
            if touched.contains_key(&c) {
                let m = (0..27).filter(|i| skin.inside(at([i % 3, i / 3 % 3, i / 9].map(|x| (x as f32 + 0.5) / 3.0)))).count();
                (m as f32 / 27.0).max(0.12)
            } else {
                skin.inside(at([0.5; 3])) as u32 as f32
            }
        });
        let mut ids: BTreeMap<[i32; 3], u32> = BTreeMap::new();
        let (mut cells, mut rest, mut fill) = (Vec::new(), Vec::new(), Vec::new());
        for (c, f) in all.iter().zip(&full).filter(|x| *x.1 > 0.0) {
            let n = CORNER.map(|o| {
                let k = [c[0] + o[0], c[1] + o[1], c[2] + o[2]];
                *ids.entry(k).or_insert_with(|| {
                    rest.push([0, 1, 2].map(|a| base[a] + k[a] as f32 * h));
                    fill.push(0.0);
                    rest.len() as u32 - 1
                })
            });
            n.iter().for_each(|i| fill[*i as usize] += f / 8.0);
            cells.push(Cell { n, size: *f });
        }
        Lattice { h, rest, fill, cells, volume }
    }

    pub fn bind(&self, points: &[V3]) -> Vec<Bind> {
        let base = self.rest.iter().fold([f32::MAX; 3], |l, p| vmin(l, *p));
        let key = |p: V3| [0, 1, 2].map(|a| ((p[a] - base[a]) / self.h + 0.5).floor() as i32);
        let ids: BTreeMap<[i32; 3], u32> = self.rest.iter().enumerate().map(|(i, p)| (key(*p), i as u32)).collect();
        points.iter().map(|p| {
            let c = key(*p);
            let near: Vec<(u32, f32, V3)> = (0..27).filter_map(|i| {
                let k = ids.get(&[c[0] + i % 3 - 1, c[1] + i / 3 % 3 - 1, c[2] + i / 9 - 1])?;
                let d = mul(sub(self.rest[*k as usize], *p), 1.0 / self.h);
                let w = spline(d[0]) * spline(d[1]) * spline(d[2]);
                (w > 1e-6).then_some((*k, w, d))
            }).collect();
            let mut m = [[0f32; 5]; 4];
            m[0][4] = 1.0;
            for (_, w, d) in &near {
                let q = [1.0, d[0], d[1], d[2]];
                (0..4).for_each(|r| (0..4).for_each(|c| m[r][c] += w * q[r] * q[c]));
            }
            let sum: f32 = near.iter().map(|x| x.1).sum::<f32>().max(1e-9);
            match solve4(m) {
                Some(k) => near.iter().map(|(i, w, d)| (*i, w * (k[0] + k[1] * d[0] + k[2] * d[1] + k[3] * d[2]))).collect(),
                None => near.iter().map(|(i, w, _)| (*i, w / sum)).collect(),
            }
        }).collect()
    }
}
