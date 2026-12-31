use crate::args;
use crate::ray::Bvh;
use crate::stage::{Stage, Tex};
use crate::tnoise::sm;
use engine_api::{ApiError, Value, json};
use engine_core_base::fm;
use engine_core_mesh::noise::{Rng, perlin};
use engine_core_mesh::v::*;
use std::sync::Arc;

const PAD: usize = 3;
const COARSE: usize = 6;

struct Wall {
    ob: usize,
    n: V3,
    u: V3,
    off: f32,
    lo: V2,
    hi: V2,
    tris: Vec<(u32, [V2; 3])>,
}

struct Look<'a> {
    wall: &'a Wall,
    cell: f32,
    size: [usize; 2],
    bvh: &'a Bvh,
}

impl Look<'_> {
    fn point(&self, x: f32, y: f32) -> V3 {
        let (h, v) = (self.wall.lo[0] + (x - PAD as f32) * self.cell, self.wall.lo[1] + (y - PAD as f32) * self.cell);
        add(add(mul(self.wall.u, h), mul(Y, v)), mul(self.wall.n, self.wall.off))
    }

    fn open(&self, p: V3) -> f32 {
        let (mut got, mut all) = (0.0, 0.0);
        for i in 0..5 {
            for j in 0..5 {
                let (out, side) = (0.12 + 0.3 * i as f32, (j as f32 - 2.0) * 0.4);
                let d = norm(add(add(Y, mul(self.wall.n, out)), mul(self.wall.u, side)));
                let k = dot(d, self.wall.n);
                all += k;
                got += if self.bvh.hit(p, d, 0.0, 40.0).is_none() { k } else { 0.0 };
            }
        }
        got / all
    }

    fn ledge(&self, x: f32, y: f32) -> f32 {
        let (p, up) = (self.point(x, y), |o: V3, far: f32| self.bvh.hit(o, Y, 1e-4, far));
        if up(madd(p, self.wall.n, 0.6), 0.3).is_some() {
            return 0.0;
        }
        let mut o = madd(p, self.wall.n, 0.05);
        for _ in 0..6 {
            let Some(h) = up(o, 0.6) else { break };
            o = madd(o, Y, h.t + 1e-3);
        }
        self.open(madd(o, Y, 0.02))
    }

    fn mask(&self) -> Vec<bool> {
        let [w, h] = self.size;
        let mut on = vec![false; w * h];
        for (_, t) in &self.wall.tris {
            let q = t.map(|p| [0, 1].map(|k| (p[k] - self.wall.lo[k]) / self.cell + PAD as f32));
            let area = (q[1][0] - q[0][0]) * (q[2][1] - q[0][1]) - (q[1][1] - q[0][1]) * (q[2][0] - q[0][0]);
            if area.abs() < 1e-9 {
                continue;
            }
            let span = |k: usize, most: usize| { let l = q.map(|p| p[k]); (l[0].min(l[1]).min(l[2]).max(0.0) as usize, (l[0].max(l[1]).max(l[2]).ceil() as usize).min(most)) };
            let ((x0, x1), (y0, y1)) = (span(0, w), span(1, h));
            for y in y0..y1 {
                for x in x0..x1 {
                    let p = [x as f32 + 0.5, y as f32 + 0.5];
                    let e = |a: V2, b: V2| ((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])) / area;
                    if e(q[0], q[1]) > -1e-4 && e(q[1], q[2]) > -1e-4 && e(q[2], q[0]) > -1e-4 {
                        on[y * w + x] = true;
                    }
                }
            }
        }
        on
    }

    fn run(&self, seed: u32, ground: f32, years: f32) -> Vec<[f32; 3]> {
        let [w, h] = self.size;
        let on = self.mask();
        let (cw, ch) = (w.div_ceil(COARSE) + 1, h.div_ceil(COARSE) + 1);
        let sky = |off: f32, up: f32| crate::par::rows(ch as u32, &|y| (0..cw).map(|x| self.open(add(madd(self.point((x * COARSE) as f32, (y as usize * COARSE) as f32), self.wall.n, off), mul(Y, up)))).collect::<Vec<_>>());
        let near = sky(0.012, 0.0);
        let read = |m: &[Vec<f32>], x: usize, y: usize| {
            let (fx, fy) = (x as f32 / COARSE as f32, y as f32 / COARSE as f32);
            let (i, j) = (fx as usize, fy as usize);
            let (tx, ty) = (fx - i as f32, fy - j as f32);
            let g = |i: usize, j: usize| m[j.min(ch - 1)][i.min(cw - 1)];
            (g(i, j) * (1.0 - tx) + g(i + 1, j) * tx) * (1.0 - ty) + (g(i, j + 1) * (1.0 - tx) + g(i + 1, j + 1) * tx) * ty
        };
        let shut = crate::par::rows(h as u32, &|y| (0..w).map(|x| on[y as usize * w + x] && self.bvh.hit(madd(self.point(x as f32 + 0.5, y as f32 + 0.5), self.wall.n, 0.02), Y, 0.0, self.cell * 1.6).is_some()).collect::<Vec<_>>());
        let mut r = Rng::new(seed as u64 ^ 0x4a17);
        let mut wet = vec![[0f32; 2]; w * h];
        let long = |m: f32| m / self.cell;
        let noise = |x: usize, f: f32, k: u32| perlin([(x as f32 * self.cell + self.wall.lo[0]) * f, self.wall.off * 3.7, k as f32], seed + k);
        let mut sources: Vec<(usize, usize, f32, bool)> = Vec::new();
        for y in 1..h {
            for x in 0..w {
                if !on[(y - 1) * w + x] || shut[y as usize - 1][x] {
                    continue;
                }
                let under = shut[y][x];
                if !under && on[y * w + x] {
                    continue;
                }
                let spread = (long(0.1) as usize).max(1);
                let end = under && (!shut[y][x.saturating_sub(spread)] || !shut[y][(x + spread).min(w - 1)]);
                let gather = (0.3 + 1.3 * noise(x, 2.3, 3) + 1.3 * noise(x, 8.0, 1) + 0.8 * noise(x, 27.0, 2)).max(0.0).powi(2) * 1.3;
                let caught = if under { self.ledge(x as f32 + 0.5, y as f32 + 0.5) } else { read(&near, x, y - 1) * 0.7 };
                let k = caught * gather * if end { 3.2 } else { 1.0 };
                if k > 0.01 {
                    sources.push((x, y - 1, k, false));
                }
            }
        }
        for _ in 0..((w * h) as f32 * self.cell * self.cell * 0.1 + r.f32()) as usize {
            let (x, y) = ((r.f32() * w as f32) as usize % w, (r.f32() * h as f32) as usize % h);
            if on[y * w + x] {
                sources.push((x, y, 1.6, true));
            }
        }
        for (x0, y0, k, lime) in sources {
            let many = k * 9.0 * years;
            for _ in 0..(many + r.f32()) as usize {
                let reach = long((0.15 + 1.9 * k.min(2.0) * r.f32().powi(2)) * if lime { 0.35 } else { 1.0 });
                let (mut x, mut y, load) = (x0 as f32 + r.f32(), y0, 0.35 + 0.65 * r.f32());
                let from = y0 as f32;
                loop {
                    let i = (x as usize).min(w - 1);
                    let at = y * w + i;
                    if !on[at] {
                        break;
                    }
                    let gone = (from - y as f32) / reach.max(1.0);
                    if gone >= 1.0 {
                        break;
                    }
                    wet[at][lime as usize] += load * (1.0 - gone).sqrt();
                    if y == 0 {
                        break;
                    }
                    y -= 1;
                    let side = |k: i64| { let j = i as i64 + k; if j < 0 || j >= w as i64 { 0.0 } else { wet[y * w + j as usize][lime as usize].min(6.0) } };
                    let (a, b) = (side(-1), side(1));
                    x = (x + 0.45 * (b - a) / (a + b + side(0) + 1.5) + 0.22 * (r.f32() - 0.5)).clamp(0.0, w as f32 - 0.01);
                }
            }
        }
        let wide: Vec<f32> = (0..w * h).map(|i| { let (x, y) = (i % w, i / w); let (a, b) = (x.saturating_sub(3), (x + 4).min(w)); (a..b).map(|j| wet[y * w + j][0].min(30.0)).sum::<f32>() / (b - a) as f32 }).collect();
        (0..w * h).map(|i| {
            let (x, y) = (i % w, i / w);
            let p = self.point(x as f32, y as f32);
            let q = [dot(p, self.wall.u), p[1], self.wall.off * 3.1];
            let cloud = 0.6 * perlin(mul(q, 0.7), seed + 5) + 0.4 * perlin(mul(q, 2.6), seed + 6);
            let e = read(&near, x, y);
            let up = p[1] - ground + 0.16 * perlin(mul(q, 3.5), seed + 7) + 0.07 * perlin(mul(q, 15.0), seed + 8);
            let mud = (0.3 * sm(0.5, 0.0, up) + 0.4 * sm(0.16, 0.0, up)) * (0.2 + 0.8 * sm(0.05, 0.4, e));
            let soot = 1.0 - fm::expf(-(wet[i][0] * 0.055 + wide[i] * 0.07));
            let film = e * years * (0.13 + 0.2 * cloud).max(0.0);
            [(soot * 0.9 + film * (1.0 - soot)).clamp(0.0, 1.0), mud.clamp(0.0, 1.0), (1.0 - fm::expf(-wet[i][1] * 0.07)).clamp(0.0, 1.0)]
        }).collect()
    }
}

pub fn run(st: &mut Stage, a: &Value) -> Result<Value, ApiError> {
    let (ids, mat, seed) = (args::strs(a, "ids"), args::s(a, "mat", "").to_string(), args::u(a, "seed", 1));
    let (years, ground, most) = (args::f(a, "years", 1.0).max(0.0), args::f(a, "ground", 0.0), args::u(a, "most", 4096) as usize);
    let mut cell = args::f(a, "mm", 12.0).max(2.0) * 0.001;
    let soup: Vec<[V3; 3]> = st.objs.values().flat_map(|o| (0..o.mesh.nt()).map(|t| o.mesh.tri_pos(t).map(|p| o.xf.point(p))).collect::<Vec<_>>()).collect();
    let bvh = Bvh::build(&soup);
    let mut walls: Vec<Wall> = Vec::new();
    for (ob, id) in ids.iter().enumerate() {
        let o = st.obj(id)?;
        let first = walls.len();
        for t in 0..o.mesh.nt() {
            let p = o.mesh.tri_pos(t).map(|q| o.xf.point(q));
            let n = cross(sub(p[1], p[0]), sub(p[2], p[0]));
            if len(n) < 1e-12 || norm(n)[1].abs() > 0.3 {
                continue;
            }
            let n = norm([n[0], 0.0, n[2]]);
            let off = dot(p[0], n);
            let k = walls[first..].iter().position(|w| dot(w.n, n) > 0.999 && (w.off - off).abs() < 0.004).map(|k| k + first).unwrap_or_else(|| {
                walls.push(Wall { ob, n, u: cross(Y, n), off, lo: [f32::MAX; 2], hi: [f32::MIN; 2], tris: Vec::new() });
                walls.len() - 1
            });
            let w = &mut walls[k];
            let q = p.map(|p| [dot(p, w.u), p[1]]);
            q.iter().for_each(|q| (0..2).for_each(|k| (w.lo[k], w.hi[k]) = (w.lo[k].min(q[k]), w.hi[k].max(q[k]))));
            w.tris.push((t as u32, q));
        }
    }
    let size = |w: &Wall, cell: f32| [0, 1].map(|k| ((w.hi[k] - w.lo[k]) / cell).ceil() as usize + PAD * 2);
    let ([w, h], spots) = loop {
        match crate::stock_slab::shelve(&walls.iter().map(|x| size(x, cell)).collect::<Vec<_>>(), most) {
            Some(s) => break s,
            None => cell *= 1.12,
        }
    };
    let mut out = Tex::new(w as u32, h as u32, false);
    out.px.chunks_exact_mut(4).for_each(|p| p[3] = 255);
    let done = crate::par::rows(walls.len() as u32, &|i| { let x = &walls[i as usize]; Look { wall: x, cell, size: size(x, cell), bvh: &bvh }.run(seed + i * 101, ground, years) });
    for ((x, spot), px) in walls.iter().zip(&spots).zip(done) {
        let wide = size(x, cell)[0];
        for (i, c) in px.into_iter().enumerate() {
            let c = c.map(|v| (v * 255.0 + 0.5) as u8);
            out.put((spot[0] + i % wide) as u32, (spot[1] + i / wide) as u32, [c[0], c[1], c[2], 255]);
        }
    }
    for (ob, id) in ids.iter().enumerate() {
        let o = st.obj_mut(id)?;
        let mut corner = vec![[[0.5 / w as f32, 0.5 / h as f32]; 3]; o.mesh.nt()];
        for (x, spot) in walls.iter().zip(&spots).filter(|x| x.0.ob == ob) {
            for (t, q) in &x.tris {
                corner[*t as usize] = q.map(|p| [((p[0] - x.lo[0]) / cell + (PAD + spot[0]) as f32) / w as f32, ((p[1] - x.lo[1]) / cell + (PAD + spot[1]) as f32) / h as f32]);
            }
        }
        let all: Vec<u32> = (0..o.mesh.nt() as u32).collect();
        o.mesh = crate::cmd_uv::rebuild(&o.mesh, &all, &corner, true);
    }
    st.texs.insert(format!("{mat}.rain"), Arc::new(out));
    let mut m = st.mat(&mat);
    m.emit_tex = Some(format!("{mat}.rain"));
    m.params.insert("stock.on".into(), vec![2.0]);
    st.mats.insert(mat, m);
    Ok(json!({"size": [w, h], "mm": cell * 1000.0, "walls": walls.len()}))
}
