use crate::cloth_net::Net;
use crate::ray::Bvh;
use engine_core_mesh::v::*;

const MOST: usize = 24;
const NONE: u32 = u32::MAX;

pub struct Near {
    head: Vec<u32>,
    next: Vec<u32>,
    list: Vec<u32>,
    count: Vec<u8>,
    sheet: Vec<u16>,
    rim: Vec<u8>,
    clan: Vec<u16>,
    push: Vec<V3>,
}

pub struct Field {
    lo: V3,
    cell: f32,
    n: [usize; 3],
    d: Vec<f32>,
    pub grip: f32,
    pub path: Vec<(f32, V3)>,
    pub soft: f32,
    pub brush: f32,
}

fn slot(c: [i32; 3], mask: u32) -> usize {
    (((c[0] as u32).wrapping_mul(73_856_093) ^ (c[1] as u32).wrapping_mul(19_349_663) ^ (c[2] as u32).wrapping_mul(83_492_791)) & mask) as usize
}

impl Near {
    pub fn new(net: &Net, rim: Vec<u8>, clan: &[u16]) -> Near {
        let n = net.n();
        let mut sheet = vec![0u16; n];
        for (k, s) in net.sheets.iter().enumerate() {
            sheet[s.from..s.from + s.n()].fill(k as u16);
        }
        let bins = (n * 4).next_power_of_two();
        Near { head: vec![NONE; bins], next: vec![NONE; n], list: vec![NONE; n * MOST], count: vec![0; n], sheet, rim, clan: clan.to_vec(), push: vec![[0.0; 3]; n] }
    }

    pub fn find(&mut self, net: &Net, team: usize) {
        let reach = net.sheets.iter().map(|s| s.thick).fold(0f32, f32::max) * 1.6;
        let (inv, mask) = (1.0 / reach, self.head.len() as u32 - 1);
        let cell = |p: V3| p.map(|c| (c * inv).floor() as i32);
        self.head.fill(NONE);
        for i in 0..net.n() {
            let h = slot(cell(net.point(i)), mask);
            self.next[i] = self.head[h];
            self.head[h] = i as u32;
        }
        let part = net.n().div_ceil(team.max(1));
        let (head, next, sheet, rim, clan) = (&self.head, &self.next, &self.sheet, &self.rim, &self.clan);
        crate::team::scope(|t| {
            for (b, (list, count)) in self.list.chunks_mut(part * MOST).zip(self.count.chunks_mut(part)).enumerate() {
                t.spawn(move || {
                    for (k, n) in count.iter_mut().enumerate() {
                        let i = b * part + k;
                        let (p, me) = (net.point(i), sheet[i] as usize);
                        let (s, c, out) = (&net.sheets[me], cell(p), &mut list[k * MOST..(k + 1) * MOST]);
                        let (ji, ii) = ((i - s.from) / s.w, (i - s.from) % s.w);
                        let (ru, rv) = ((s.thick * 1.7 / s.du) as usize + 1, (s.thick * 1.7 / s.dv) as usize + 1);
                        let mut m = 0;
                        for q in 0..27 {
                            let mut at = head[slot([c[0] + q % 3 - 1, c[1] + q / 3 % 3 - 1, c[2] + q / 9 - 1], mask)];
                            while at != NONE {
                                let j = at as usize;
                                at = next[j];
                                if j == i || m >= MOST || dist(net.point(j), p) > reach {
                                    continue;
                                }
                                let o = sheet[j] as usize;
                                if o == me && s.patch.is_some() {
                                    let (f, g) = (net.flat[i], net.flat[j]);
                                    let near = 1.7 * s.thick + s.du;
                                    if (f[0] - g[0]).powi(2) + (f[1] - g[1]).powi(2) < near * near {
                                        continue;
                                    }
                                } else if o == me {
                                    let (jj, ij) = ((j - s.from) / s.w, (j - s.from) % s.w);
                                    if jj.abs_diff(ji) <= rv && ij.abs_diff(ii) <= ru {
                                        continue;
                                    }
                                } else if clan[o] == clan[me] && rim[i] < 5 && rim[j] < 5 {
                                    let q = &net.sheets[o];
                                    let (jj, ij) = ((j - q.from) / q.w, (j - q.from) % q.w);
                                    if (q.w, q.h) != (s.w, s.h) || jj.abs_diff(ji) <= 3 && ij.abs_diff(ii) <= 3 {
                                        continue;
                                    }
                                }
                                if !out[..m].contains(&(j as u32)) {
                                    out[m] = j as u32;
                                    m += 1;
                                }
                            }
                        }
                        *n = m as u8;
                    }
                });
            }
        });
    }

    pub fn part(&mut self, net: &mut Net, team: usize) {
        let n = net.n();
        let part = n.div_ceil(team.max(1));
        let (view, list, count, sheet) = (&*net, &self.list, &self.count, &self.sheet);
        crate::team::scope(|t| {
            for (b, push) in self.push.chunks_mut(part).enumerate() {
                t.spawn(move || {
                    for (k, out) in push.iter_mut().enumerate() {
                        let i = b * part + k;
                        *out = if count[i] == 0 || view.w[i] <= 0.0 { [0.0; 3] } else { shove(view, i, &list[i * MOST..i * MOST + count[i] as usize], sheet) };
                    }
                });
            }
        });
        for e in 0..3 {
            net.p[e].iter_mut().zip(&self.push).for_each(|(p, d)| *p += d[e]);
        }
    }
}

fn shove(net: &Net, i: usize, list: &[u32], sheet: &[u16]) -> V3 {
    let (p, was, s) = (net.point(i), [net.was[0][i], net.was[1][i], net.was[2][i]], &net.sheets[sheet[i] as usize]);
    let (mut sum, mut n) = ([0f32; 3], 0);
    for j in list {
        let j = *j as usize;
        let (q, o) = (net.point(j), &net.sheets[sheet[j] as usize]);
        let (d, gap) = (sub(p, q), 0.5 * (s.thick + o.thick));
        let l2 = dot(d, d);
        if l2 >= gap * gap {
            continue;
        }
        let l = l2.sqrt() + 1e-9;
        let share = net.w[i] / (net.w[i] + net.w[j]);
        let slip = sub(sub(p, was), sub(q, [net.was[0][j], net.was[1][j], net.was[2][j]]));
        let side = madd(slip, d, -dot(slip, d) / (l * l));
        let hold = (0.5 * (s.grip + o.grip) * (gap - l) / (len(side) + 1e-9)).min(1.0) * share;
        sum = madd(madd(sum, d, (gap - l) / l * share), side, -hold);
        n += 1;
    }
    if n == 0 { [0.0; 3] } else { mul(sum, if n > 1 { 1.4 } else { 1.0 } / n as f32) }
}

impl Field {
    pub fn new(tris: &[[V3; 3]], cell: f32, pad: f32, grip: f32) -> Field {
        let (lo, hi) = tris.iter().flatten().fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| (vmin(l, *p), vmax(h, *p)));
        let (lo, hi) = (lo.map(|x| x - pad), hi.map(|x| x + pad));
        let n = [0, 1, 2].map(|e| ((hi[e] - lo[e]) / cell).ceil() as usize + 2);
        let bvh = Bvh::build(tris);
        let far = pad.max(cell * 4.0);
        let mut d = vec![far; n[0] * n[1] * n[2]];
        let team = crew();
        let part = (n[0] * n[1]) * n[2].div_ceil(team);
        let bvh = &bvh;
        crate::team::scope(|t| {
            for (b, out) in d.chunks_mut(part).enumerate() {
                t.spawn(move || {
                    for (k, out) in out.chunks_mut(n[0]).enumerate() {
                        let row = b * part / n[0] + k;
                        let mut deep = false;
                        for (i, o) in out.iter_mut().enumerate() {
                            let p = [lo[0] + i as f32 * cell, lo[1] + (row % n[1]) as f32 * cell, lo[2] + (row / n[1]) as f32 * cell];
                            *o = match bvh.nearest(p, far) {
                                Some((t, q, _)) => {
                                    let tri = tris[t as usize];
                                    deep = dot(sub(p, q), cross(sub(tri[1], tri[0]), sub(tri[2], tri[0]))) < 0.0;
                                    if deep { -dist(p, q) } else { dist(p, q) }
                                }
                                None => if deep { -far } else { far },
                            };
                        }
                    }
                });
            }
        });
        Field { lo, cell, n, d, grip, path: Vec::new(), soft: 0.0, brush: 0.0 }
    }

    pub fn off(&self, t: f32) -> V3 {
        let k = self.path.partition_point(|x| x.0 <= t);
        match (k.checked_sub(1).and_then(|i| self.path.get(i)), self.path.get(k)) {
            (Some(a), Some(b)) => { let g = ((t - a.0) / (b.0 - a.0).max(1e-6)).clamp(0.0, 1.0); lerp(a.1, b.1, g * g * (3.0 - 2.0 * g)) }
            (Some(a), None) | (None, Some(a)) => a.1,
            _ => [0.0; 3],
        }
    }

    pub fn feel(&self, p: V3) -> Option<(f32, V3)> {
        let u = [0, 1, 2].map(|e| (p[e] - self.lo[e]) / self.cell);
        if (0..3).any(|e| u[e] < 0.0 || u[e] >= (self.n[e] - 1) as f32) {
            return None;
        }
        let c = u.map(|x| x as usize);
        let f = [0, 1, 2].map(|e| u[e] - c[e] as f32);
        let (sy, sz) = (self.n[0], self.n[0] * self.n[1]);
        let o = c[2] * sz + c[1] * sy + c[0];
        let g = |x: usize, y: usize, z: usize| self.d[o + x + y * sy + z * sz];
        let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let e = |y: usize, z: usize| mix(g(0, y, z), g(1, y, z), f[0]);
        let (l, h) = (mix(e(0, 0), e(1, 0), f[1]), mix(e(0, 1), e(1, 1), f[1]));
        let dx = |y: usize, z: usize| g(1, y, z) - g(0, y, z);
        let n = [mix(mix(dx(0, 0), dx(1, 0), f[1]), mix(dx(0, 1), dx(1, 1), f[1]), f[2]), mix(e(1, 0) - e(0, 0), e(1, 1) - e(0, 1), f[2]), h - l];
        Some((mix(l, h, f[2]), norm_or(n, Y)))
    }
}

pub fn crew() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get()).clamp(1, 4)
}

pub fn walls(net: &mut Net, fields: &[Field], ground: Option<f32>, t: f32, dt: f32, face: &[Vec<f32>; 3]) -> usize {
    let mut inside = 0;
    let off: Vec<V3> = fields.iter().map(|f| f.off(t)).collect();
    let ride: Vec<V3> = fields.iter().map(|f| sub(f.off(t), f.off(t - dt))).collect();
    for k in 0..net.sheets.len() {
        let (from, n, gap, grip) = { let s = &net.sheets[k]; (s.from, s.n(), s.thick * 0.5, s.grip) };
        for i in (from..from + n).filter(|i| net.w[*i] > 0.0).collect::<Vec<_>>() {
            for c in 0..fields.len() + ground.is_some() as usize {
                let p = net.point(i);
                let hit = match fields.get(c) { Some(f) => f.feel(sub(p, off[c])).map(|(d, q)| (d, q, f.grip)), None => ground.map(|g| (p[1] - g, Y, 1.0)) };
                let Some((d, q, rough)) = hit.filter(|h| h.0 < gap) else { continue };
                let (deep, was) = (gap - d, [net.was[0][i], net.was[1][i], net.was[2][i]]);
                let f = fields.get(c);
                let deep = match f { Some(f) if f.soft > 0.0 => { let firm = f.soft * (1.0 + (deep / 0.03).powi(2)) * net.room[i]; deep * net.w[i] / (net.w[i] + 1.0 / (firm * dt * dt)) } _ => { inside += (d < 0.0) as usize; deep } };
                let step = sub(sub(p, was), ride.get(c).copied().unwrap_or([0.0; 3]));
                if let Some(f) = f.filter(|f| f.brush > 0.0) {
                    let n = norm_or([face[0][i], face[1][i], face[2][i]], Y);
                    let down = net.warp(i);
                    let along = norm_or(madd(down, n, -dot(down, n)), Y);
                    net.nap[i] = (net.nap[i] - f.brush * dot(step, along) * 40.0).clamp(-1.0, 1.0);
                }
                let side = madd(step, q, -dot(step, q));
                let hold = (grip * rough * deep / (len(side) + 1e-9)).min(1.0);
                let out = madd(madd(p, q, deep), side, -hold);
                (0..3).for_each(|e| net.p[e][i] = out[e]);
            }
        }
    }
    inside
}
