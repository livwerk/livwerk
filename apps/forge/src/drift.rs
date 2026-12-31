use crate::drift_form::patch;
use crate::mass::Body;
use crate::solid::Memo;
use engine_core_base::fm;
use engine_core_mesh::Mesh;
use engine_core_mesh::noise::hash3;
use engine_core_mesh::v::*;
use std::sync::Arc;

pub static FALLEN: Memo<Arc<Mesh>> = Memo::new();

pub fn trim() {
    FALLEN.trim(2);
}

pub struct Want {
    pub depth: f32,
    pub cell: f32,
    pub bank: f32,
    pub lip: f32,
    pub lumps: f32,
    pub steep: f32,
    pub least: f32,
    pub cover: f32,
    pub patch: f32,
    pub melt: f32,
    pub seed: i32,
}

pub type Lot = Vec<(Arc<Body>, Xf)>;

#[derive(Clone, Copy)]
pub(crate) struct Seat {
    pub y: f32,
    pub up: f32,
    pub id: u32,
}

#[derive(Clone, Copy)]
pub(crate) struct Rim {
    pub at: [f32; 2],
    pub y: f32,
    pub wall: bool,
}

type Held = Vec<(Arc<Body>, Xf, f32)>;

pub(crate) struct Land {
    all: Held,
    near: Held,
    pub press: Held,
    lo: V3,
    hi: V3,
    pub c: f32,
    pub nx: usize,
    pub nz: usize,
    pub seats: Vec<Seat>,
}

pub(crate) fn noise(x: f32, z: f32, s: i32) -> f32 {
    let (i, j) = (fm::floorf(x), fm::floorf(z));
    let f = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (u, v) = (f(x - i), f(z - j));
    let h = |a: i32, b: i32| (hash3(i as i32 + a, j as i32 + b, s, 0x5e0) >> 8) as f32 / 16_777_216.0;
    let (p, q) = (h(0, 0) + (h(1, 0) - h(0, 0)) * u, h(0, 1) + (h(1, 1) - h(0, 1)) * u);
    p + (q - p) * v
}

pub(crate) fn swell(x: f32, z: f32, d: f32, s: i32) -> f32 {
    0.6 * noise(x / (d * 5.0), z / (d * 5.0), s) + 0.28 * noise(x / (d * 2.1), z / (d * 2.1), s + 7) + 0.12 * noise(x / d, z / d, s + 13)
}

impl Land {
    pub fn probe(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        let top = self.hi[1] + 0.5;
        let seek = |l: &Held| l.iter().filter_map(|(b, back, k)| {
            let down = norm(back.dir([0.0, -1.0, 0.0]));
            b.cast(back.point([x, top, z]), down, f32::INFINITY).map(|(t, n, _)| (top - t * k, dot(norm_or(n, Y), mul(down, -1.0))))
        }).max_by(|a, b| a.0.total_cmp(&b.0));
        let own = seek(&self.all);
        match seek(&self.near) {
            Some(w) if own.is_none_or(|o| w.0 > o.0) => Some((w.0, -1.0)),
            _ => own,
        }
    }

    pub fn squash(&self, x: f32, z: f32) -> f32 {
        let low = self.lo[1] - 0.5;
        self.press.iter().filter_map(|(b, back, k)| b.cast(back.point([x, low, z]), norm(back.dir(Y)), f32::INFINITY).map(|h| low + h.0 * k)).fold(f32::INFINITY, f32::min)
    }

    pub fn at(&self, i: usize, j: usize) -> [f32; 2] {
        [self.lo[0] + i as f32 * self.c, self.lo[2] + j as f32 * self.c]
    }

    fn joined(&self, a: Seat, b: Seat, w: &Want) -> bool {
        a.up > w.steep && b.up > w.steep && (a.y - b.y).abs() < self.c * 1.9 + w.depth * 0.22
    }
}

pub fn write(m: &Mesh) -> Vec<u8> {
    let mut out = [m.nv() as u32, m.nt() as u32].iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>();
    out.extend(m.pos.iter().zip(&m.nrm).zip(m.uv.iter().zip(&m.col)).flat_map(|((p, n), (t, c))| p.iter().chain(n).chain(t).flat_map(|x| x.to_le_bytes()).chain(*c).collect::<Vec<u8>>()));
    out.extend(m.idx.iter().flat_map(|i| i.to_le_bytes()));
    out.extend(m.tri_mat.iter().map(|k| *k as u8));
    out
}

pub fn read(b: &[u8]) -> Option<Mesh> {
    let [n, tris] = [0, 4].map(|k| b.get(k..k + 4).and_then(|x| x.try_into().ok()).map_or(0, |x| u32::from_le_bytes(x) as usize));
    let f = |i: usize| b.get(8 + i * 4..12 + i * 4).map(|x| f32::from_le_bytes([x[0], x[1], x[2], x[3]]));
    let mut m = Mesh::new();
    m.mat("default");
    for i in 0..n {
        let v = [0, 1, 2, 3, 4, 5, 6, 7].map(|k| f(i * 9 + k).unwrap_or(0.0));
        let c = b.get(40 + i * 36..44 + i * 36)?;
        m.push([v[0], v[1], v[2]], [v[3], v[4], v[5]], [v[6], v[7]], [c[0], c[1], c[2], c[3]]);
    }
    let kind = b.get(8 + n * 36 + tris * 12..)?;
    for (t, own) in b.get(8 + n * 36..8 + n * 36 + tris * 12)?.chunks_exact(12).zip(kind) {
        let k = |i: usize| u32::from_le_bytes([t[i * 4], t[i * 4 + 1], t[i * 4 + 2], t[i * 4 + 3]]);
        m.push_tri(k(0), k(1), k(2), *own as u16);
    }
    Some(m)
}

pub(crate) struct Patch {
    pub pos: Vec<V3>,
    pub tris: Vec<[u32; 3]>,
}

pub fn lay(on: &Lot, near: &Lot, press: &Lot, w: &Want) -> Mesh {
    let (mut lo, mut hi) = on.iter().flat_map(|(b, x)| crate::feel::moved(b, x)).fold(([f32::MAX; 3], [f32::MIN; 3]), |(a, b), p| (vmin(a, p.lo), vmax(b, p.hi)));
    near.iter().for_each(|(b, x)| hi[1] = hi[1].max(crate::feel::moved(b, x).iter().fold(hi[1], |a, p| a.max(p.hi[1]))));
    let held = |l: &Lot| l.iter().filter_map(|(b, x)| Some((b.clone(), x.inverse()?, len(x.x)))).collect::<Held>();
    let out = w.lip + w.cell * 2.0;
    (lo[0], lo[2], hi[0], hi[2]) = (lo[0] - out, lo[2] - out, hi[0] + out, hi[2] + out);
    let mut c = w.cell;
    while ((hi[0] - lo[0]) / c) * ((hi[2] - lo[2]) / c) > if w.melt > 0.0 { 1.4e7 } else { 4.0e6 } {
        c *= 1.25;
    }
    let (nx, nz) = (((hi[0] - lo[0]) / c) as usize + 2, ((hi[2] - lo[2]) / c) as usize + 2);
    let mut land = Land { all: held(on), near: held(near), press: held(press), lo, hi, c, nx, nz, seats: Vec::new() };
    land.seats = crate::par::rows(nz as u32, &|j| (0..nx).map(|i| {
        let p = land.at(i, j as usize);
        land.probe(p[0], p[1]).map_or(Seat { y: f32::NEG_INFINITY, up: 0.0, id: 0 }, |(y, up)| Seat { y, up, id: 0 })
    }).collect::<Vec<_>>()).into_iter().flatten().collect();
    crate::voice::lap("雪:看顶面");
    if w.melt > 0.0 {
        return crate::thaw::lay(&land, w);
    }
    bridge(&mut land, w);
    let many = label(&mut land, w);
    let mut boxes = vec![([usize::MAX; 2], [0usize; 2], 0usize); many as usize + 1];
    for j in 0..nz {
        for i in 0..nx {
            let q = &mut boxes[land.seats[j * nx + i].id as usize];
            (q.0, q.1, q.2) = ([q.0[0].min(i), q.0[1].min(j)], [q.1[0].max(i), q.1[1].max(j)], q.2 + 1);
        }
    }
    let keep: Vec<u32> = (1..=many).filter(|k| boxes[*k as usize].2 as f32 * c * c > w.least).collect();
    let l = crate::par::rows(keep.len() as u32, &|k| patch(&land, w, keep[k as usize], &boxes[keep[k as usize] as usize]));
    let mut m = Mesh::new();
    let mat = m.mat("default");
    for p in l {
        let from = m.nv() as u32;
        for q in p.pos {
            m.push(q, Y, [q[0], q[2]], [255; 4]);
        }
        for t in p.tris {
            m.push_tri(from + t[0], from + t[1], from + t[2], mat);
        }
    }
    if m.nt() == 0 {
        return m;
    }
    let (mut pos, mut tris) = crate::unwrap::to_positions(&m, 0.0);
    crate::voice::lap("雪:铺好");
    crate::decim_wide::thin(&mut pos, &mut tris, (w.depth * 0.018).max(c * 0.05));
    crate::voice::lap("雪:减面");
    crate::unwrap::from_positions(&pos, &tris, "default", 180.0)
}

pub(crate) fn sweep(src: &[f32], nx: usize, nz: usize, r: usize, most: bool) -> Vec<f32> {
    let best = |a: f32, b: f32| if (a > b) == most { a } else { b };
    let wide = crate::par::rows(nz as u32, &|j| {
        let row = &src[j as usize * nx..(j as usize + 1) * nx];
        (0..nx).map(|i| row[i.saturating_sub(r)..(i + r + 1).min(nx)].iter().copied().fold(row[i], best)).collect::<Vec<f32>>()
    }).concat();
    crate::par::rows(nz as u32, &|j| {
        let j = j as usize;
        (0..nx).map(|i| (j.saturating_sub(r)..(j + r + 1).min(nz)).map(|q| wide[q * nx + i]).fold(wide[j * nx + i], best)).collect::<Vec<f32>>()
    }).concat()
}

fn bridge(l: &mut Land, w: &Want) {
    let r = fm::roundf(w.depth * 0.6 / l.c) as usize;
    if r == 0 {
        return;
    }
    let own: Vec<f32> = l.seats.iter().map(|s| if s.up < 0.0 { f32::NEG_INFINITY } else { s.y }).collect();
    let shut = sweep(&sweep(&own, l.nx, l.nz, r, true), l.nx, l.nz, r, false);
    for (s, y) in l.seats.iter_mut().zip(shut) {
        if s.up >= 0.0 && y.is_finite() && y > s.y + w.depth * 0.04 {
            *s = Seat { y: y - 0.25 * (y - s.y).min(w.depth), up: s.up.max(0.95), id: 0 };
        }
    }
}

fn label(l: &mut Land, w: &Want) -> u32 {
    let (nx, nz) = (l.nx, l.nz);
    let mut next = 0;
    let mut todo = Vec::new();
    for s in 0..nx * nz {
        if l.seats[s].id != 0 || l.seats[s].up <= w.steep {
            continue;
        }
        next += 1;
        l.seats[s].id = next;
        todo.push(s);
        while let Some(k) = todo.pop() {
            let (i, j) = (k % nx, k / nx);
            for (di, dj) in [(1i64, 0i64), (-1, 0), (0, 1), (0, -1)] {
                let (a, b) = (i as i64 + di, j as i64 + dj);
                if a < 0 || b < 0 || a >= nx as i64 || b >= nz as i64 {
                    continue;
                }
                let q = b as usize * nx + a as usize;
                if l.seats[q].id == 0 && l.joined(l.seats[k], l.seats[q], w) {
                    l.seats[q].id = next;
                    todo.push(q);
                }
            }
        }
    }
    next
}
