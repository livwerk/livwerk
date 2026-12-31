use crate::cloth::Cut;
use crate::cloth_net::Sheet;
use crate::cloth_patch::Patch;
use crate::cloth_shirr::{Skin, gather};
use engine_core_mesh::chan::{Attr, Morph};
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, noise};

pub struct Shot {
    pub name: String,
    pub pos: Vec<V3>,
}

struct Grid {
    h: usize,
    w: usize,
    p: Vec<V3>,
}

impl Grid {
    fn of(s: &Sheet, pos: &[V3]) -> Grid {
        let mut g = Grid { h: s.h, w: s.w, p: pos[s.from..s.from + s.n()].to_vec() };
        (0..2).for_each(|_| g.soften());
        g
    }

    fn soften(&mut self) {
        let (h, w) = (self.h, self.w);
        let old = self.p.clone();
        for o in 0..h * w {
            if o % w > 0 && o % w + 1 < w {
                self.p[o] = add(mul(old[o], 0.5), mul(add(old[o - 1], old[o + 1]), 0.25));
            }
        }
        let old = self.p.clone();
        for o in w..(h - 1) * w {
            self.p[o] = add(mul(old[o], 0.5), mul(add(old[o - w], old[o + w]), 0.25));
        }
    }

    fn normals(&self) -> Grid {
        let (h, w) = (self.h, self.w);
        let at = |j: usize, i: usize| self.p[j * w + i];
        Grid { h, w, p: (0..h * w).map(|o| {
            let (j, i) = (o / w, o % w);
            let u = sub(at(j, (i + 1).min(w - 1)), at(j, i.saturating_sub(1)));
            let v = sub(at((j + 1).min(h - 1), i), at(j.saturating_sub(1), i));
            norm_or(cross(v, u), Z)
        }).collect() }
    }

    fn sample(&self, j: f32, i: f32) -> V3 {
        let (a, b) = ((j as usize).min(self.h - 2), (i as usize).min(self.w - 2));
        let (t, s) = (j - a as f32, i - b as f32);
        let q = |j: usize| lerp(self.p[j * self.w + b], self.p[j * self.w + b + 1], s);
        lerp(q(a), q(a + 1), t)
    }

    fn line(&self, k: usize, across: bool) -> Vec<V3> {
        if across { (0..self.h).map(|j| self.p[j * self.w + k]).collect() } else { self.p[k * self.w..(k + 1) * self.w].to_vec() }
    }
}

struct Thin {
    order: Vec<usize>,
    price: Vec<f64>,
}

fn thin(grids: &[Grid], across: bool) -> Thin {
    let n = if across { grids[0].w } else { grids[0].h };
    let lines: Vec<Vec<V3>> = (0..n).map(|k| grids.iter().flat_map(|g| g.line(k, across)).collect()).collect();
    let (mut prev, mut next): (Vec<usize>, Vec<usize>) = ((0..n).map(|i| i.max(1) - 1).collect(), (0..n).map(|i| i + 1).collect());
    let cost = |i: usize, prev: &[usize], next: &[usize]| -> f64 {
        let (l, r) = (prev[i], next[i]);
        let sum: f64 = (l + 1..r).map(|k| {
            let t = (k - l) as f32 / (r - l) as f32;
            lines[k].iter().zip(lines[l].iter().zip(&lines[r])).map(|(q, (a, b))| { let d = sub(*q, lerp(*a, *b, t)); dot(d, d) as f64 }).sum::<f64>()
        }).sum();
        sum / (lines[0].len() * n) as f64
    };
    let mut live: Vec<f64> = (0..n).map(|i| if i == 0 || i + 1 == n { f64::INFINITY } else { cost(i, &prev, &next) }).collect();
    let (mut order, mut price) = (Vec::new(), Vec::new());
    for _ in 0..n.saturating_sub(2) {
        let Some(i) = (0..n).min_by(|a, b| live[*a].total_cmp(&live[*b])) else { break };
        order.push(i);
        price.push(live[i]);
        live[i] = f64::INFINITY;
        let (l, r) = (prev[i], next[i]);
        (next[l], prev[r]) = (r, l);
        for k in [l, r] {
            if k > 0 && k + 1 < n {
                live[k] = cost(k, &prev, &next);
            }
        }
    }
    Thin { order, price }
}

fn choose(grids: &[Grid], tris: usize) -> (Vec<f32>, Vec<f32>) {
    let (cols, rows) = (thin(grids, true), thin(grids, false));
    let (mut c, mut r) = (0, 0);
    let (w, h) = (grids[0].w, grids[0].h);
    while 2 * (w - c - 1) * (h - r - 1) > tris {
        let a = cols.price.get(c).map(|p| p / (h - r) as f64);
        let b = rows.price.get(r).map(|p| p / (w - c) as f64);
        match (a, b) {
            (Some(a), Some(b)) if a <= b => c += 1,
            (Some(_), None) => c += 1,
            (_, Some(_)) => r += 1,
            _ => break,
        }
    }
    let left = |n: usize, gone: &[usize]| -> Vec<f32> { let mut keep = vec![true; n]; gone.iter().for_each(|g| keep[*g] = false); (0..n).filter(|i| keep[*i]).map(|i| i as f32).collect() };
    (left(h, &rows.order[..r]), left(w, &cols.order[..c]))
}

fn stitched(list: &mut Vec<f32>, line: f32, half: f32) {
    list.retain(|x| (x - line).abs() > 0.5);
    list.extend([line - half, line, line + half]);
    list.sort_by(f32::total_cmp);
}

fn whole(m: &mut Mesh, keys: &mut [Morph], c: &Cut, s: &Sheet, patch: &Patch, shots: &[Shot], base: usize, others: &[usize], left: f32, nap: &[f32], lie: &mut Vec<[f32; 4]>) {
    let own: Vec<Vec<V3>> = shots.iter().map(|x| x.pos[s.from..s.from + s.n()].to_vec()).collect();
    let skin = match &c.shirr {
        Some(g) => gather(patch, g, own),
        None => { let idx: Vec<u32> = patch.tris.iter().flatten().copied().collect(); Skin { uv: patch.uv.clone(), tris: patch.tris.clone(), shots: own.into_iter().map(|p| { let n = crate::morph::smooth_normals(&p, &idx); (p, n) }).collect() } }
    };
    let side = if c.turn { -1.0 } else { 1.0 };
    let (mat, first, (p, n)) = (m.mat(&c.mat), m.nv() as u32, &skin.shots[base]);
    for ((p, n), uv) in p.iter().zip(n).zip(&skin.uv) {
        m.push(*p, mul(*n, side), [left + uv[0], uv[1]], [255; 4]);
    }
    lie.extend((0..p.len()).map(|i| [nap.get(s.from + i).filter(|_| i < s.n()).copied().unwrap_or(0.0) * 0.5 + 0.5, 0.0, 0.0, 0.0]));
    for (key, k) in keys.iter_mut().zip(others) {
        let (q, f) = &skin.shots[*k];
        key.dpos.extend(q.iter().zip(p).map(|(a, b)| sub(*a, *b)));
        key.dnrm.extend(f.iter().zip(n).map(|(a, b)| mul(sub(*a, *b), side)));
    }
    for t in &skin.tris {
        if c.turn { m.push_tri(first + t[0], first + t[2], first + t[1], mat) } else { m.push_tri(first + t[0], first + t[1], first + t[2], mat) }
    }
}

pub fn make(cuts: &[Cut], sheets: &[Sheet], patches: &[Patch], shots: &[Shot], base: usize, nap: &[f32]) -> Mesh {
    let mut lie: Vec<[f32; 4]> = Vec::new();
    let mut m = Mesh::new();
    let others: Vec<usize> = (0..shots.len()).filter(|k| *k != base).collect();
    let mut keys: Vec<Morph> = others.iter().map(|k| Morph { name: shots[*k].name.clone(), dpos: Vec::new(), dnrm: Vec::new(), weight: 0.0 }).collect();
    let mut left = 0f32;
    for (c, s) in cuts.iter().zip(sheets) {
        if let Some(p) = s.patch {
            whole(&mut m, &mut keys, c, s, &patches[p], shots, base, &others, left, nap, &mut lie);
            left += c.size[0] + 0.05;
            continue;
        }
        let grids: Vec<Grid> = shots.iter().map(|x| Grid::of(s, &x.pos)).collect();
        let mut faces: Vec<Grid> = grids.iter().map(Grid::normals).collect();
        if c.turn {
            faces.iter_mut().for_each(|g| g.p.iter_mut().for_each(|n| *n = mul(*n, -1.0)));
        }
        let (mut rows, mut cols) = choose(&grids, c.tris);
        let mut lines: Vec<(bool, f32, f32, f32)> = Vec::new();
        for b in c.bands.iter().filter(|b| b.stitch > 0.0) {
            let upright = matches!(b.side.as_str(), "left" | "right");
            let (n, step) = if upright { (s.w, s.du) } else { (s.h, s.dv) };
            let d = b.wide / step;
            let at = if matches!(b.side.as_str(), "top" | "left") { d } else { (n - 1) as f32 - d };
            let half = 0.0018 / step;
            stitched(if upright { &mut cols } else { &mut rows }, at, half);
            lines.push((upright, at, half, b.stitch));
        }
        let mat = m.mat(&c.mat);
        let first = m.nv() as u32;
        for j in &rows {
            for i in &cols {
                let mut deep = 0f32;
                let mut dark = 1f32;
                for (upright, at, half, most) in &lines {
                    let d = (if *upright { i } else { j } - at).abs() / half;
                    if d < 0.5 {
                        deep = deep.max(*most);
                        dark = dark.min(0.6);
                    }
                }
                let shade = (dark * (1.0 - 0.03 * noise::perlin([i * 0.11, j * 0.05, 0.0], c.mess.seed + 3).abs()) * 255.0) as u8;
                let (p, n) = (grids[base].sample(*j, *i), norm_or(faces[base].sample(*j, *i), Z));
                lie.push([nap[s.from + (j.round() as usize).min(s.h - 1) * s.w + (i.round() as usize).min(s.w - 1)] * 0.5 + 0.5, 0.0, 0.0, 0.0]);
                m.push(madd(p, n, -deep), n, [left + i * s.du, j * s.dv], [shade, shade, shade, 255]);
                for (key, k) in keys.iter_mut().zip(&others) {
                    let (q, f) = (grids[*k].sample(*j, *i), norm_or(faces[*k].sample(*j, *i), Z));
                    key.dpos.push(sub(madd(q, f, -deep), madd(p, n, -deep)));
                    key.dnrm.push(sub(f, n));
                }
            }
        }
        let w = cols.len() as u32;
        for j in 0..rows.len() as u32 - 1 {
            for i in 0..w - 1 {
                let o = first + j * w + i;
                for t in [[o, o + w, o + w + 1], [o, o + w + 1, o + 1]] {
                    if c.turn { m.push_tri(t[0], t[2], t[1], mat) } else { m.push_tri(t[0], t[1], t[2], mat) }
                }
            }
        }
        left += c.size[0] + 0.05;
    }
    m.morphs = keys;
    if nap.iter().any(|x| *x != 0.0) {
        m.attrs.push(Attr { name: "_NAP".into(), dim: 1, dir: false, vals: lie });
    }
    m
}
