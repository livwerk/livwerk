use crate::drift::{Land, Patch, Rim, Seat, Want, noise, swell};
use engine_core_base::fm;
use std::collections::HashMap;

struct Field<'a> {
    l: &'a Land,
    w: &'a Want,
    id: u32,
    rims: HashMap<(i32, i32), Vec<Rim>>,
    soft: HashMap<(usize, usize), f32>,
}

impl Field<'_> {
    fn near(&self, p: [f32; 2], far: f32) -> (Option<(f32, Rim)>, Option<(f32, Rim)>) {
        let g = self.l.c * 2.0;
        let r = fm::ceilf(far / g) as i32;
        let (i, j) = (fm::floorf(p[0] / g) as i32, fm::floorf(p[1] / g) as i32);
        let (mut drop, mut wall): (Option<(f32, Rim)>, Option<(f32, Rim)>) = (None, None);
        for b in j - r..=j + r {
            for a in i - r..=i + r {
                for q in self.rims.get(&(a, b)).into_iter().flatten() {
                    let d = fm::sqrtf((q.at[0] - p[0]).powi(2) + (q.at[1] - p[1]).powi(2));
                    let best = if q.wall { &mut wall } else { &mut drop };
                    if d <= far && best.is_none_or(|x| d < x.0) {
                        *best = Some((d, *q));
                    }
                }
            }
        }
        (drop, wall)
    }

    fn eval(&self, p: [f32; 2], seat: Option<Seat>) -> (f32, f32, f32) {
        let (w, c) = (self.w, self.l.c);
        let (d, lip) = (w.depth, w.lip);
        let round = d * 1.15 + lip;
        let (drop, wall) = self.near(p, round.max(d * 1.6));
        let rough = swell(p[0], p[1], d, w.seed);
        let full = d * (1.0 + w.lumps * (rough - 0.5) * 2.0);
        let bank = wall.map_or(0.0, |(e, _)| w.bank * d * fm::expf(-(e / (d * 1.1)).powi(2)));
        let (g, base, own) = match seat {
            Some(s) => (drop.map_or(round, |x| x.0 + lip), s.y, s.y),
            None => {
                let (a, b) = (drop.map_or(f32::INFINITY, |x| x.0), wall.map_or(f32::INFINITY, |x| x.0));
                if a <= b * 1.2 {
                    let y = drop.map_or(0.0, |x| x.1.y);
                    (lip - a, y, y - d * (0.3 + 0.3 * fm::sqrtf((1.0 - (a / lip).min(1.0).powi(2)).max(0.0))))
                } else {
                    let y = wall.map_or(0.0, |x| x.1.y);
                    (c * 1.6 - b, y, y - d * 0.05)
                }
            }
        };
        let g = if w.cover < 1.0 && seat.is_some() {
            let s = w.patch;
            let n = 0.62 * noise(p[0] / s, p[1] / s, w.seed + 31) + 0.38 * noise(p[0] / s * 3.1, p[1] / s * 3.1, w.seed + 37) + 0.3 * wall.map_or(0.0, |(e, _)| fm::expf(-(e / s * 2.0).powi(2)));
            g.min((n - 0.5 - 0.32 * (1.0 - 2.0 * w.cover)) * s * 1.3)
        } else {
            g
        };
        let u = (g / round).clamp(0.0, 1.0);
        let shape = fm::sqrtf((1.0 - (1.0 - u) * (1.0 - u)).max(0.0));
        let inward = seat.is_none() && own > base - d * 0.1;
        let hold = seat.map_or(1.0, |s| engine_core_trace::dirs::smooth(w.steep, w.steep + 0.28, s.up).max(0.25));
        let top = if inward { base + full * hold + bank } else { base - 0.3 * d + (0.3 * d + full * hold) * shape + bank * u };
        let top = if w.cover < 1.0 { top } else { top.max(if seat.is_some() { base + 0.12 * d * shape } else { f32::MIN }) };
        (g, top, if seat.is_some() { own - d * 0.35 } else { own.min(top) })
    }
}

pub(crate) fn patch(l: &Land, w: &Want, id: u32, area: &([usize; 2], [usize; 2], usize)) -> Patch {
    let (c, nx, nz) = (l.c, l.nx, l.nz);
    let pad = fm::ceilf(w.lip.max(c * 1.6) / c) as usize + 1;
    let (i0, j0) = (area.0[0].saturating_sub(pad), area.0[1].saturating_sub(pad));
    let (i1, j1) = ((area.1[0] + pad).min(nx - 1), (area.1[1] + pad).min(nz - 1));
    let mine = |i: usize, j: usize| l.seats[j * nx + i].id == id;
    let mut f = Field { l, w, id, rims: HashMap::new(), soft: HashMap::new() };
    for j in j0..=j1 {
        for i in i0..=i1 {
            for (a, b) in [(i + 1, j), (i, j + 1)] {
                if a > i1 || b > j1 || mine(i, j) == mine(a, b) {
                    continue;
                }
                let ((si, sj), (oi, oj)) = if mine(i, j) { ((i, j), (a, b)) } else { ((a, b), (i, j)) };
                let (s, o) = (l.seats[sj * nx + si], l.seats[oj * nx + oi]);
                let (p, q) = (l.at(si, sj), l.at(oi, oj));
                let (mut near, mut far, mut y) = (0f32, 1f32, s.y);
                for _ in 0..6 {
                    let t = (near + far) * 0.5;
                    match l.probe(p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t) {
                        Some((h, up)) if up > w.steep && (h - y).abs() < c * 1.9 * (t - near) / 1.0 + w.depth * 0.2 => (near, y) = (t, h),
                        _ => far = t,
                    }
                }
                let at = [p[0] + (q[0] - p[0]) * near, p[1] + (q[1] - p[1]) * near];
                let g = c * 2.0;
                f.rims.entry((fm::floorf(at[0] / g) as i32, fm::floorf(at[1] / g) as i32)).or_default().push(Rim { at, y, wall: o.y > y + w.depth * 0.1 });
            }
        }
    }
    let r = fm::ceilf(w.depth * 0.45 / c).min(5.0) as i64;
    for j in j0..=j1 {
        for i in i0..=i1 {
            if mine(i, j) && r > 0 {
                let (mut s, mut n) = (0f32, 0f32);
                for b in -r..=r {
                    for a in -r..=r {
                        let (x, z) = (i as i64 + a, j as i64 + b);
                        if x >= 0 && z >= 0 && (x as usize) < nx && (z as usize) < nz && mine(x as usize, z as usize) {
                            let (x2, z2) = (i as i64 - a, j as i64 - b);
                            if x2 >= 0 && z2 >= 0 && (x2 as usize) < nx && (z2 as usize) < nz && mine(x2 as usize, z2 as usize) {
                                (s, n) = (s + l.seats[z as usize * nx + x as usize].y, n + 1.0);
                            }
                        }
                    }
                }
                f.soft.insert((i, j), if n > 0.0 { s / n } else { l.seats[j * nx + i].y });
            }
        }
    }
    mesh(&f, (i0, j0, i1, j1))
}

fn mesh(f: &Field, (i0, j0, i1, j1): (usize, usize, usize, usize)) -> Patch {
    let (l, w) = (f.l, f.w);
    let (cols, rows) = (i1 - i0 + 1, j1 - j0 + 1);
    let mut g = vec![(-1f32, 0f32, 0f32); cols * rows];
    for j in 0..rows {
        for i in 0..cols {
            let s = l.seats[(j + j0) * l.nx + i + i0];
            let p = l.at(i + i0, j + j0);
            let mut v = f.eval(p, (s.id == f.id).then_some(s));
            if s.id == f.id && let Some(y) = f.soft.get(&(i + i0, j + j0)) {
                v.1 += (y - s.y) * 0.85;
                if w.cover >= 1.0 {
                    v.1 = v.1.max(s.y + 0.1 * w.depth);
                }
            }
            if v.0 > 0.0 && !l.press.is_empty() {
                let q = l.squash(p[0], p[1]);
                let least = f.soft.get(&(i + i0, j + j0)).copied().unwrap_or(v.2) + 0.24 * w.depth;
                v.1 = v.1.min(q.max(least));
            }
            g[j * cols + i] = v;
        }
    }
    let mut out = Patch { pos: Vec::new(), tris: Vec::new() };
    let mut node = vec![[u32::MAX; 2]; cols * rows];
    let mut edge: HashMap<(usize, bool), [u32; 2]> = HashMap::new();
    for j in 0..rows - 1 {
        for i in 0..cols - 1 {
            let k = [j * cols + i, j * cols + i + 1, (j + 1) * cols + i + 1, (j + 1) * cols + i];
            let on = k.map(|q| g[q].0 > 0.0);
            if on.iter().all(|x| !x) {
                continue;
            }
            let mut ring: Vec<([u32; 2], bool)> = Vec::new();
            for s in 0..4 {
                let (a, b) = (k[s], k[(s + 1) % 4]);
                if on[s] {
                    if node[a][0] == u32::MAX {
                        let p = l.at(a % cols + i0, a / cols + j0);
                        node[a] = [out.pos.len() as u32, out.pos.len() as u32 + 1];
                        out.pos.extend([[p[0], g[a].1, p[1]], [p[0], g[a].2, p[1]]]);
                    }
                    ring.push((node[a], false));
                }
                if on[s] != on[(s + 1) % 4] {
                    let key = (a.min(b), a.abs_diff(b) == 1);
                    let v = *edge.entry(key).or_insert_with(|| {
                        let (pa, pb) = (l.at(a % cols + i0, a / cols + j0), l.at(b % cols + i0, b / cols + j0));
                        let t = (g[a].0 / (g[a].0 - g[b].0)).clamp(0.0, 1.0);
                        let p = [pa[0] + (pb[0] - pa[0]) * t, pa[1] + (pb[1] - pa[1]) * t];
                        let (sa, sb) = (l.seats[(a / cols + j0) * l.nx + a % cols + i0], l.seats[(b / cols + j0) * l.nx + b % cols + i0]);
                        let (top, low) = if sa.id == f.id && sb.id == f.id {
                            let y = sa.y + (sb.y - sa.y) * t - 0.32 * w.depth;
                            (y, y)
                        } else {
                            let v = f.eval(p, None);
                            (v.1, v.2)
                        };
                        let at = out.pos.len() as u32;
                        if top - low < 0.32 * w.depth {
                            out.pos.push([p[0], (top + low) * 0.5, p[1]]);
                            [at, at]
                        } else {
                            out.pos.extend([[p[0], top, p[1]], [p[0], low, p[1]]]);
                            [at, at + 1]
                        }
                    });
                    ring.push((v, true));
                }
            }
            for q in 1..ring.len() - 1 {
                out.tris.push([ring[0].0[0], ring[q + 1].0[0], ring[q].0[0]]);
                out.tris.push([ring[0].0[1], ring[q].0[1], ring[q + 1].0[1]]);
            }
            for q in 0..ring.len() {
                let (a, b) = (ring[q], ring[(q + 1) % ring.len()]);
                if a.1 && b.1 {
                    out.tris.push([a.0[0], b.0[0], b.0[1]]);
                    out.tris.push([a.0[0], b.0[1], a.0[1]]);
                }
            }
        }
    }
    out.tris.retain(|t| t[0] != t[1] && t[1] != t[2] && t[0] != t[2]);
    out
}
