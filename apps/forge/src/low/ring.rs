use super::beat::{self, gcd};
use super::Low;
use super::grid::{Grid, Seg, shut, slices};
use super::spin::Axis;
use crate::stage::Stage;
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use std::collections::HashMap;
use std::f32::consts::TAU;

const HARD: f32 = 32.0;
const BEND: f32 = 48.0;

pub struct Ring {
    pub axis: Axis,
    loops: Vec<Line>,
    pub big: f32,
    pub filled: f32,
    step: f32,
    round: f32,
    fine: f32,
}

struct Line {
    pts: Vec<V2>,
    along: Vec<f32>,
    all: f32,
    beat: Vec<u128>,
}

fn way(p: &[V2], i: usize, k: usize) -> V2 {
    let n = p.len();
    let (a, b) = (p[(i + n - k) % n], p[(i + k) % n]);
    let d = [b[0] - a[0], b[1] - a[1]];
    let l = d[0].hypot(d[1]).max(1e-20);
    [d[1] / l, -d[0] / l]
}

fn settle(l: &mut [V2], cuts: &[Vec<Seg>], step: f32) {
    let cell = step * 4.0;
    let key = |p: V2| ((p[0] / cell).floor() as i32, (p[1] / cell).floor() as i32);
    let mut at: HashMap<(i32, i32), Vec<(u16, [V2; 2])>> = HashMap::new();
    for (k, c) in cuts.iter().enumerate().step_by(3) {
        for (s, _, _) in c {
            let (a, b) = (key([s[0][0].min(s[1][0]), s[0][1].min(s[1][1])]), key([s[0][0].max(s[1][0]), s[0][1].max(s[1][1])]));
            (a.0..=b.0).for_each(|x| (a.1..=b.1).for_each(|y| at.entry((x, y)).or_default().push((k as u16, *s))));
        }
    }
    let old = l.to_vec();
    let made = crate::par::rows(l.len() as u32, &|i| {
        let i = i as usize;
        let (p, n) = (old[i], way(&old, i, 3.min(old.len() / 4)));
        if p[0] < step * 0.75 {
            return [0.0, p[1]];
        }
        let mut best: HashMap<u16, f32> = HashMap::new();
        let c = key(p);
        for (x, y) in (-1..=1).flat_map(|x| (-1..=1).map(move |y| (c.0 + x, c.1 + y))) {
            for (k, [a, b]) in at.get(&(x, y)).into_iter().flatten() {
                let (e, q) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
                let det = n[0] * e[1] - n[1] * e[0];
                if det.abs() < 1e-12 {
                    continue;
                }
                let (t, s) = ((q[1] * e[0] - q[0] * e[1]) / det, (q[1] * n[0] - q[0] * n[1]) / det);
                if (-0.01..=1.01).contains(&s) && t.abs() <= step * 1.6 {
                    let b = best.entry(*k).or_insert(f32::MAX);
                    if t.abs() < b.abs() {
                        *b = t;
                    }
                }
            }
        }
        let mut t: Vec<f32> = best.into_values().collect();
        if t.len() * 12 < cuts.len() / 3 {
            return p;
        }
        t.sort_by(f32::total_cmp);
        let t = t[t.len() / 2];
        [(p[0] + n[0] * t).max(0.0), p[1] + n[1] * t]
    });
    l.copy_from_slice(&made);
}

pub fn thinned(l: &[V2], e: f32) -> Vec<usize> {
    fn cut(l: &[V2], a: usize, b: usize, e: f32, on: &mut [bool]) {
        let n = l.len();
        let (p, q) = (l[a % n], l[b % n]);
        let d = [q[0] - p[0], q[1] - p[1]];
        let long = (d[0] * d[0] + d[1] * d[1]).max(1e-20);
        let far = (a + 1..b).map(|i| {
            let o = [l[i % n][0] - p[0], l[i % n][1] - p[1]];
            let t = ((o[0] * d[0] + o[1] * d[1]) / long).clamp(0.0, 1.0);
            ((o[0] - d[0] * t).hypot(o[1] - d[1] * t), i)
        }).max_by(|x, y| x.0.total_cmp(&y.0));
        if let Some((_, i)) = far.filter(|f| f.0 > e) {
            on[i % n] = true;
            cut(l, a, i, e, on);
            cut(l, i, b, e, on);
        }
    }
    let n = l.len();
    let mut on = vec![false; n];
    let far = |i: usize| (0..n).max_by(|a, b| { let f = |k: &usize| (l[*k][0] - l[i][0]).hypot(l[*k][1] - l[i][1]); f(a).total_cmp(&f(b)) }).unwrap_or(0);
    let (a, b) = { let a = far(0); (a, far(a)) };
    let (a, b) = (a.min(b), a.max(b));
    (on[a], on[b]) = (true, true);
    cut(l, a, b, e, &mut on);
    cut(l, b, a + n, e, &mut on);
    (0..n).filter(|i| on[*i]).collect()
}

impl Ring {
    pub fn of(m: &Mesh, axis: Axis, tol: f32, fill: f32, fine: f32) -> Result<Ring, String> {
        let cuts = slices(m, &axis);
        let g = Grid::new(&cuts, tol * 0.2, tol * 2.0, &shut(m)).ok_or("everything lies on the axis")?;
        let share: Vec<f32> = crate::par::rows(g.h as u32, &|y| (0..g.w).map(|x| g.share(y as usize * g.w + x)).collect::<Vec<_>>()).concat();
        let on: Vec<bool> = share.iter().map(|s| *s >= 0.5).collect();
        let solid = on.iter().filter(|x| **x).count();
        if solid < 12 {
            return Err("the section is too thin or too empty".into());
        }
        let (wide, thin) = (g.near(&on, true, tol), g.near(&on, false, tol));
        let out = (0..on.len()).filter(|i| !on[*i] && share[*i] > 0.03 && !wide[*i]).count();
        if out as f32 > solid as f32 * 0.006 + 2.0 {
            return Err(format!("something sticks out of the circle ({:.0}% of the section)", out as f32 / solid as f32 * 100.0));
        }
        let holes: Vec<usize> = (0..on.len()).filter(|i| on[*i] && share[*i] < 0.98 && !thin[*i]).collect();
        let big = holes.iter().filter(|i| g.gap(**i) > fill).count();
        if big as f32 > solid as f32 * 0.01 + 2.0 {
            return Err(format!("a gap or hole wider than {:.0} mm", fill * 1000.0));
        }
        let mut loops = g.loops(&on);
        for l in &mut loops {
            settle(l, &cuts, g.step);
        }
        let area = |l: &[V2]| (0..l.len()).map(|i| { let (a, b) = (l[i], l[(i + 1) % l.len()]); a[0] * b[1] - a[1] * b[0] }).sum::<f32>().abs() * 0.5;
        loops.retain(|l| area(l) > g.step * g.step * 10.0);
        let lines: Vec<Line> = loops.into_iter().map(|pts| {
            let mut along = vec![0f32];
            (1..=pts.len()).for_each(|i| { let (a, b) = (pts[i - 1], pts[i % pts.len()]); along.push(along[i - 1] + (a[0] - b[0]).hypot(a[1] - b[1])) });
            let all = along.pop().unwrap_or(0.0);
            Line { beat: vec![0; pts.len()], pts, along, all }
        }).collect();
        if lines.is_empty() {
            return Err("the section is too thin or too empty".into());
        }
        let big = lines.iter().flat_map(|l| &l.pts).fold(0f32, |m, p| m.max(p[0]));
        Ok(Ring { axis, loops: lines, big, filled: holes.len() as f32 / solid as f32, step: g.step, round: tol * 0.35, fine })
    }

    pub fn count(&self) -> usize {
        self.loops.len()
    }

    pub fn sides(&self, e: f32) -> usize {
        let least = ((std::f32::consts::PI / (1.0 - (e.min(self.round) / self.big).min(0.6)).acos()).ceil() as usize).next_multiple_of(4).clamp(8, 160);
        let mut hits = [0usize; 73];
        self.loops.iter().flat_map(|l| &l.beat).for_each(|b| hits[beat::most(*b) as usize] += 1);
        let own: Vec<usize> = (2..73).filter(|b| hits[*b] * 12 > hits[2..].iter().sum()).collect();
        let k = own.iter().rev().fold(4, |m, b| { let k = m / gcd(m as u32, *b as u32) as usize * b; if least.next_multiple_of(k) * 5 <= least.max(24) * 6 { k } else { m } });
        least.next_multiple_of(k)
    }

    pub fn feel(&mut self, st: &Stage, m: &Mesh, tol: f32) {
        let lines: Vec<&[V2]> = self.loops.iter().map(|l| l.pts.as_slice()).collect();
        let made = beat::beats(st, m, &self.axis, &lines, tol, self.step);
        self.loops.iter_mut().zip(made).for_each(|(l, b)| l.beat = b);
    }

    pub fn build(&self, e: f32, longest: f32) -> Low {
        let n = self.sides(e);
        let mut out = Low::default();
        out.mesh.mat("");
        self.loops.iter().for_each(|l| self.hoop(l, n, e * 0.7, longest, &mut out));
        out
    }

    fn hoop(&self, l: &Line, n: usize, e: f32, longest: f32, out: &mut Low) {
        let m = l.pts.len();
        let area = (0..m).map(|i| { let (a, b) = (l.pts[i], l.pts[(i + 1) % m]); a[0] * b[1] - a[1] * b[0] }).sum::<f32>().abs() * 0.5;
        let keep = thinned(&l.pts, e.min(area / l.all * 0.7).max(self.step * 0.12));
        if keep.len() < 3 {
            return;
        }
        let win = ((e * 1.5).max(self.step * 2.5).max(self.fine) / (l.all / m as f32)).ceil() as usize;
        let lean = |i: usize, back: bool| -> V2 {
            let (a, b) = if back { (l.pts[(i + m - win.min(m / 4)) % m], l.pts[i]) } else { (l.pts[i], l.pts[(i + win.min(m / 4)) % m]) };
            let d = [b[0] - a[0], b[1] - a[1]];
            let q = d[0].hypot(d[1]).max(1e-20);
            [d[1] / q, -d[0] / q]
        };
        let turn = |a: V2, b: V2| (a[0] * b[1] - a[1] * b[0]).atan2(a[0] * b[0] + a[1] * b[1]).to_degrees();
        let c = keep.len();
        let ends: Vec<(V2, V2, bool)> = keep.iter().map(|i| { let (a, b) = (lean(*i, true), lean(*i, false)); (a, b, turn(a, b).abs() > HARD) }).collect();
        let edge = |k: usize| { let (a, b) = (l.pts[keep[k % c]], l.pts[keep[(k + 1) % c]]); let d = [b[0] - a[0], b[1] - a[1]]; let q = d[0].hypot(d[1]).max(1e-20); [d[1] / q, -d[0] / q] };
        let mean = |a: V2, b: V2| { let s = [a[0] + b[0], a[1] + b[1]]; let q = s[0].hypot(s[1]).max(1e-20); [s[0] / q, s[1] / q] };
        let from = (0..c).find(|k| ends[*k].2).unwrap_or(0);
        let lean_at = |k: usize| { let (a, b, _) = ends[k % c]; mean(a, b) };
        let mut band: Vec<usize> = vec![from];
        let mut spin = 0.0;
        for k in from..from + c {
            band.push(k + 1);
            let last = k + 1 == from + c;
            spin += if last { 0.0 } else { turn(lean_at(k), lean_at(k + 1)) };
            if last || ends[(k + 1) % c].2 || spin.abs() > BEND {
                let rows: Vec<(V2, V2, V2, f32)> = band.iter().enumerate().map(|(j, k)| {
                    let (i, (a, b, hard)) = (keep[k % c], ends[k % c]);
                    let soft = mean(a, b);
                    let own = if !hard { soft } else if j == 0 { mean(b, edge(*k)) } else { mean(a, edge(k + c - 1)) };
                    (l.pts[i], own, soft, l.along[i] + if *k >= c { l.all } else { 0.0 })
                }).collect();
                let (i, j) = (keep[band[0] % c], keep[band[band.len() - 1] % c]);
                let beat = (0..=(j + m - i) % m).map(|q| l.beat[(i + q) % m]).fold(beat::ANY, |a, b| a & b);
                self.strip(&rows, n, longest, beat::most(beat), out);
                band = vec![k + 1];
                spin = 0.0;
            }
        }
    }

    fn strip(&self, rows: &[(V2, V2, V2, f32)], n: usize, longest: f32, beat: u32, out: &mut Low) {
        let (a, b) = (rows[0], rows[rows.len() - 1]);
        if rows.iter().all(|r| r.0[0] <= self.step) {
            return;
        }
        let long = (b.3 - a.3).max(1e-9);
        let mid = (a.0[0] + b.0[0]) * 0.5;
        let fall = (b.0[0] - a.0[0]) / long;
        let cone = fall.abs().min(1.0);
        let flat = cone < 0.25;
        let most = rows.iter().map(|r| r.0[0]).fold(0f32, f32::max);
        let least = rows.iter().map(|r| r.0[0]).fold(f32::MAX, f32::min);
        let whole = cone > 0.98 && most * 2.0 <= longest && (least < most * 0.35 || most * TAU < longest * 0.2);
        let fits = |k: usize| most * TAU / k as f32 <= longest && (flat || cone * TAU / k as f32 <= 2.2) || k == 1 && whole;
        let apart = |k: usize| if beat == 0 { 1 } else { k / gcd(k as u32, beat) as usize };
        let few = (1..=n / 2).filter(|k| n % k == 0 && fits(*k)).map(|k| (apart(k), k)).filter(|(_, k)| *k <= 4 || most * TAU / *k as f32 >= (long * 0.7).max(longest * 0.04)).min_by(|a, b| {
            let size = |x: &(usize, usize)| {
                let half = cone * std::f32::consts::PI / x.1 as f32;
                let (w, h) = if flat { (most * TAU / x.1 as f32, long) } else { (most / cone * 2.0 * half.min(1.57).sin(), long + mid / cone * (1.0 - half.min(3.14).cos()) * 0.6) };
                x.0 as f32 * (h + longest * 0.02) * (w + longest * 0.02)
            };
            size(a).total_cmp(&size(b)).then(a.1.cmp(&b.1))
        });
        let (own, cuts) = few.unwrap_or_else(|| { let k = (n / 16.min(n)..=n).find(|k| n % k == 0 && fits(*k)).unwrap_or(n); (apart(k), k) });
        let per = n / cuts;
        let (tag, first) = (out.next_tag(), out.charts);
        let swell = 2.0 / (1.0 + (std::f32::consts::PI / n as f32).cos());
        for c in 0..cuts {
            let chart = if c < own { out.next_chart() } else { out.twin(first + (c % own) as u32, self.axis.turn((c - c % own) as f32 * TAU / cuts as f32)) };
            let base = out.mesh.nv() as u32;
            for (p, own, soft, s) in rows {
                for i in 0..=per {
                    let f = (c * per + i) as f32 / n as f32 * TAU;
                    let d = self.axis.out(f);
                    let own = add(mul(d, own[0]), mul(self.axis.dir, own[1]));
                    let soft = add(mul(d, soft[0]), mul(self.axis.dir, soft[1]));
                    let g = (i as f32 / per as f32 - 0.5) * TAU / cuts as f32;
                    let uv = if flat { [g * mid, s - a.3] } else {
                        let r = mid / cone + (s - (a.3 + b.3) * 0.5) * fall.signum();
                        [r * (g * cone).sin(), r * (g * cone).cos()]
                    };
                    out.push(self.axis.put(p[0] * swell, p[1], f), norm(own), norm(soft), uv);
                }
            }
            for k in 0..rows.len() - 1 {
                for i in 0..per {
                    let at = |k: usize, i: usize| base + (k * (per + 1) + i) as u32;
                    let q = [at(k, i), at(k, i + 1), at(k + 1, i + 1), at(k + 1, i)];
                    if rows[k + 1].0[0] > 0.0 {
                        out.face([q[0], q[2], q[3]], chart, tag + k as u32);
                    }
                    if rows[k].0[0] > 0.0 {
                        out.face([q[0], q[1], q[2]], chart, tag + k as u32);
                    }
                }
            }
        }
        out.tags = tag + rows.len() as u32;
    }
}
