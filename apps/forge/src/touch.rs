use crate::bite::{bite, graze};
use crate::digest::{In, Pack, Sink};
use crate::gap::{gap, within};
use crate::solid::{Memo, Put};
use engine_core_mesh::v::*;

#[derive(Clone, Debug, Default)]
pub struct Meet {
    pub at: V3,
    pub deep: f32,
    pub thick: f32,
    pub axis: u32,
    pub side: f32,
    pub through: bool,
    pub cut: [f32; 2],
    pub bury: [f32; 2],
    pub part: [f32; 2],
    pub flush: f32,
    pub spots: Vec<V3>,
    pub face: V3,
    pub rest: Vec<V3>,
}

impl Pack for Meet {
    fn put(&self, s: &mut impl Sink) {
        (self.at, (self.deep, (self.thick, self.axis))).put(s);
        (self.side, self.through).put(s);
        (self.cut, (self.bury, self.part)).put(s);
        (self.flush, (self.spots.clone(), (self.face, self.rest.clone()))).put(s);
    }
    fn get(r: &mut In) -> Option<Meet> {
        let (at, (deep, (thick, axis))) = Pack::get(r)?;
        let (side, through) = Pack::get(r)?;
        let (cut, (bury, part)) = Pack::get(r)?;
        let (flush, (spots, (face, rest))) = Pack::get(r)?;
        Some(Meet { at, deep, thick, axis, side, through, cut, bury, part, flush, spots, face, rest })
    }
}

impl Meet {
    pub fn moved(&self, x: &Xf) -> Meet {
        let mut m = self.clone();
        let mut n = [0.0; 3];
        n[self.axis as usize] = self.side;
        n = x.dir(n);
        m.axis = (0..3).max_by(|a, b| n[*a].abs().total_cmp(&n[*b].abs())).unwrap_or(1) as u32;
        m.side = n[m.axis as usize].signum();
        m.deep *= len(x.x);
        m.thick *= len(x.x);
        (m.at, m.face) = (x.point(self.at), norm_or(x.dir(self.face), Y));
        m.spots.iter_mut().for_each(|p| *p = x.point(*p));
        m.rest.iter_mut().for_each(|p| *p = x.point(*p));
        m
    }
    pub fn turned(&self) -> Meet {
        let two = |a: [f32; 2]| [a[1], a[0]];
        Meet { side: -self.side, cut: two(self.cut), bury: two(self.bury), part: two(self.part), ..self.clone() }
    }
}

pub struct Run {
    pub s: f32,
    pub e: f32,
    cs: bool,
    ce: bool,
}

type Marks = Vec<(f32, bool, V3)>;

pub fn runs(p: &Put, o: V3, u: usize, wide: f32) -> (Vec<Run>, Marks) {
    let mut d = [0.0; 3];
    d[u] = 1.0;
    let (mut marks, mut out, mut inside, mut t) = (Vec::new(), Vec::new(), None::<(f32, bool)>, 0.0f32);
    let mut known = false;
    for _ in 0..64 {
        let Some((h, n)) = p.hit(o, d, t, f32::INFINITY) else { break };
        let leaves = dot(n, d) * p.s.vol.signum() > 0.0;
        if p.s.closed {
            if !known && leaves {
                inside = Some((0.0, true));
            }
            known = true;
            if h > wide {
                break;
            }
            match (leaves, inside) {
                (true, Some((s, cs))) => {
                    out.push(Run { s, e: h, cs, ce: false });
                    inside = None;
                }
                (false, None) => inside = Some((h, false)),
                _ => {}
            }
        } else if h > wide {
            break;
        }
        marks.push((h, leaves, mul(n, p.s.vol.signum())));
        t = h + (h * 2e-6).max(1e-6);
    }
    if let Some((s, cs)) = inside {
        out.push(Run { s, e: wide, cs, ce: true });
    }
    (out, marks)
}

#[derive(Clone, Copy, Default)]
struct Way {
    len: f32,
    up: f32,
    down: f32,
    over: u32,
    a: u32,
    b: u32,
    above: u32,
    below: u32,
    sum: f32,
}

const K: usize = 6;
const SPOTS: usize = 5;
const DIRS: [[f32; 2]; 8] = [[1.0, 0.0], [0.7, 0.7], [0.0, 1.0], [-0.7, 0.7], [-1.0, 0.0], [-0.7, -0.7], [0.0, -1.0], [0.7, -0.7]];

fn hull(l: &[V3]) -> Vec<V3> {
    let mut out: Vec<V3> = Vec::new();
    for d in DIRS {
        if let Some(p) = l.iter().max_by(|a, b| (a[0] * d[0] + a[2] * d[1]).total_cmp(&(b[0] * d[0] + b[2] * d[1])))
            && !out.contains(p)
        {
            out.push(*p);
        }
    }
    out
}

fn scan(a: &Put, b: &Put, lo: V3, hi: V3, tol: f32, flush: f32) -> (Meet, bool) {
    let mut ways = [Way::default(); 3];
    let mut m = Meet::default();
    let (mut mid, mut n_mid, mut rest, mut soft, mut volume) = ([0f32; 3], 0f32, Vec::new(), Vec::new(), 0f32);
    let mut most = 0;
    for u in 0..3 {
        let (v, w) = ((u + 1) % 3, (u + 2) % 3);
        let cell = (hi[v] - lo[v]) * (hi[w] - lo[w]) / (K * K) as f32;
        let wide = hi[u] - lo[u];
        let way = &mut ways[u];
        let mut same: (Vec<V3>, f32) = (Vec::new(), 0.0);
        for q in 0..K * K {
            let mut o = lo;
            o[v] = lo[v] + (hi[v] - lo[v]) * ((q % K) as f32 + 0.5 + 0.017 * ((q * 7 % 11) as f32 - 5.0)) / K as f32;
            o[w] = lo[w] + (hi[w] - lo[w]) * ((q / K) as f32 + 0.5 + 0.019 * ((q * 5 % 13) as f32 - 6.0)) / K as f32;
            let ((ra, ma), (rb, mb)) = (runs(a, o, u, wide), runs(b, o, u, wide));
            way.a += (!ra.is_empty() || !a.s.closed && !ma.is_empty()) as u32;
            way.b += (!rb.is_empty() || !b.s.closed && !mb.is_empty()) as u32;
            let mut put = |t: f32, len: f32, up: f32, down: f32, way: &mut Way| {
                way.len = way.len.max(len);
                way.up = way.up.max(up);
                way.down = way.down.max(down);
                way.over += 1;
                way.sum += len;
                let mut p = o;
                p[u] += t;
                (mid, n_mid) = (madd(mid, p, len), n_mid + len);
                if u == 1 {
                    rest.push(p);
                }
            };
            let far = f32::INFINITY;
            for x in &ra {
                for y in &rb {
                    let (s, e) = (x.s.max(y.s), x.e.min(y.e));
                    let sure = || {
                        let mut p = o;
                        p[u] += (s + e) * 0.5;
                        [a, b].iter().all(|q| !q.s.closed || q.within(p))
                    };
                    if e - s > tol * 0.3 && (e - s <= tol || sure()) {
                        put((s + e) * 0.5, e - s, if x.cs || y.ce { far } else { y.e - x.s }, if x.ce || y.cs { far } else { x.e - y.s }, way);
                    }
                    let mut p = o;
                    if !x.cs && !y.ce && (x.s - y.e).abs() <= tol {
                        way.above += 1;
                        p[u] += y.e;
                    } else if !x.ce && !y.cs && (x.e - y.s).abs() <= tol {
                        way.below += 1;
                        p[u] += y.s;
                    } else {
                        continue;
                    }
                    if u == 1 {
                        soft.push(p);
                    }
                }
            }
            for (open, runs, sign) in [(if a.s.closed { &[][..] } else { &ma[..] }, &rb, 1.0f32), (if b.s.closed { &[][..] } else { &mb[..] }, &ra, -1.0)] {
                for (t, ..) in open {
                    for r in runs {
                        let (up, down) = (if r.ce { far } else { r.e - t }, if r.cs { far } else { t - r.s });
                        if *t > r.s + tol && *t < r.e - tol {
                            let (up, down) = if sign > 0.0 { (up, down) } else { (down, up) };
                            put(*t, up.min(down).min(r.e - r.s), up, down, way);
                        } else if up.abs() <= tol || down.abs() <= tol {
                            if (up.abs() <= tol) == (sign > 0.0) { way.above += 1 } else { way.below += 1 }
                            if u == 1 {
                                let mut p = o;
                                p[u] += t;
                                soft.push(p);
                            }
                        }
                    }
                }
            }
            for (t, f, n) in &ma {
                for (s, g, k) in &mb {
                    if f == g && (t - s).abs() <= flush && dot(*n, *k) > 0.999 {
                        let mut p = o;
                        p[u] += t;
                        same.0.push(p);
                        same.1 += if *f { 1.0 } else { -1.0 };
                    }
                }
            }
        }
        let area = same.0.len() as f32 * cell;
        if same.0.len() >= 3 && area > m.flush {
            (m.flush, m.face) = (area, [0.0; 3]);
            m.face[u] = if same.1 < 0.0 { -1.0 } else { 1.0 };
            m.spots = (0..SPOTS).map(|i| same.0[i * (same.0.len() - 1) / (SPOTS - 1)]).collect();
            m.spots.dedup();
        }
        if way.over > most {
            (most, volume) = (way.over, way.sum * cell);
        }
    }
    let ext = [sub(a.hi, a.lo), sub(b.hi, b.lo)];
    let mut best = (f32::INFINITY, 1usize, 1.0f32);
    for (u, w) in ways.iter().enumerate().filter(|x| x.1.over > 0) {
        for (d, s) in [(w.up, 1.0), (w.down, -1.0)] {
            if d < best.0 {
                best = (d, u, s);
            }
        }
    }
    let found = ways.iter().any(|w| w.over > 0);
    if found {
        if best.0.is_infinite() {
            m.through = true;
            let (u, w) = ways.iter().enumerate().filter(|x| x.1.over > 0).min_by(|x, y| x.1.len.total_cmp(&y.1.len)).unwrap_or((1, &ways[1]));
            best = (w.len, u, 1.0);
        }
        (m.deep, m.axis, m.side) = (best.0, best.1 as u32, best.2);
        m.at = mul(mid, 1.0 / n_mid.max(1e-12));
        let (u, v, w) = (best.1, (best.1 + 1) % 3, (best.1 + 2) % 3);
        let here = (hi[v] - lo[v]) * (hi[w] - lo[w]);
        let way = ways[u];
        for (k, n) in [(0, way.a), (1, way.b)] {
            m.cut[k] = (way.over as f32 / n.max(1) as f32 * (here / (ext[k][v] * ext[k][w]).max(1e-12)).min(1.0)).min(1.0);
            m.bury[k] = best.0 / ext[k][u].max(1e-9);
            m.part[k] = (volume / [a, b][k].s.vol.abs().max(1e-15) / [a, b][k].k.powi(3)).min(1.0);
        }
    } else if let Some((u, w)) = ways.iter().enumerate().filter(|x| x.1.above + x.1.below > 0).max_by_key(|x| x.1.above.max(x.1.below)) {
        (m.axis, m.side) = (u as u32, if w.above >= w.below { 1.0 } else { -1.0 });
    } else {
        m.axis = 3;
    }
    if m.axis == 1 {
        rest.append(&mut soft);
        m.rest = hull(&rest);
    }
    (m, found)
}

pub fn tol(a: &Put, b: &Put) -> f32 {
    (a.size().min(b.size()) * 0.003).clamp(0.0004, 0.004)
}

static KEPT: Memo<Option<Meet>> = Memo::new();

pub fn trim() {
    KEPT.trim(2);
}

pub fn kept() -> Vec<(u128, Option<Meet>)> {
    KEPT.now()
}

pub fn learn(l: Vec<(u128, Option<Meet>)>) {
    l.into_iter().for_each(|(k, m)| KEPT.learn(k, m));
}

fn far(a: &Put, b: &Put) -> bool {
    let whole = |x: &Put, y: &Put| y.s.closed && (0..3).all(|k| x.lo[k] >= y.lo[k] && x.hi[k] <= y.hi[k]);
    !whole(a, b) && !whole(b, a) && gap(a, b, tol(a, b)).is_none()
}

pub fn many(a: &Put, b: &Put, flush: f32) -> Option<Meet> {
    if far(a, b) { None } else { meet(a, b, flush) }
}

pub fn brush(a: &Put, b: &Put) -> Option<Meet> {
    let tol = tol(a, b);
    within(a, b, tol, tol).map(|g| Meet { at: mul(add(g.a, g.b), 0.5), thick: f32::INFINITY, ..Default::default() })
}

pub fn meet(a: &Put, b: &Put, flush: f32) -> Option<Meet> {
    let mut h = crate::digest::Hash::default();
    for p in [a, b] {
        (0..4).for_each(|i| h.word((p.s.key >> (i * 32)) as u32));
        p.x.put(&mut h);
    }
    h.word(flush.to_bits());
    KEPT.of(h.end(), || fresh(a, b, flush))
}

fn wraps(y: &Put, p: V3) -> bool {
    let o = y.inv.point(p);
    let turns: f64 = y.s.tris.iter().map(|t| {
        let [a, b, c] = t.map(|q| sub(q, o));
        let (x, y, z) = (len(a), len(b), len(c));
        engine_core_base::fm::atan2f(dot(a, cross(b, c)), x * y * z + dot(a, b) * z + dot(b, c) * x + dot(c, a) * y) as f64
    }).sum();
    turns.abs() > core::f64::consts::PI
}

fn fresh(a: &Put, b: &Put, flush: f32) -> Option<Meet> {
    let tol = tol(a, b);
    let Some(g) = gap(a, b, tol) else {
        let whole = |x: &Put, y: &Put| y.s.closed && (0..3).all(|k| x.lo[k] >= y.lo[k] && x.hi[k] <= y.hi[k]) && wraps(y, x.x.point(x.s.tris[0][0]));
        let (x, y) = (whole(a, b), whole(b, a));
        if !x && !y {
            return None;
        }
        let s = if x { a } else { b };
        let part = if x { [1.0, 0.0] } else { [0.0, 1.0] };
        return Some(Meet { at: s.mid(), deep: s.size(), thick: s.size(), axis: 1, side: 1.0, cut: part, bury: part, part, ..Default::default() });
    };
    let (lo, hi) = ([0, 1, 2].map(|k| a.lo[k].max(b.lo[k]) - tol * 2.0), [0, 1, 2].map(|k| a.hi[k].min(b.hi[k]) + tol * 2.0));
    let flush = flush.min(a.size().min(b.size()) * 0.004).max(1e-4);
    let (mut m, mut found) = scan(a, b, lo, hi, tol, flush);
    let again = |m: &mut Meet, found: &mut bool, l: V3, h: V3, tol: f32| {
        if (0..3).all(|k| h[k] > l[k]) {
            let (n, f) = scan(a, b, l, h, tol, flush);
            if f {
                (*m, *found) = (Meet { flush: m.flush, spots: std::mem::take(&mut m.spots), face: m.face, ..n }, true);
            }
        }
    };
    if !found && g.d <= 1e-7 {
        let r = a.size().min(b.size()) * 0.12;
        let (l, h) = ([0, 1, 2].map(|k| lo[k].max(g.a[k] - r)), [0, 1, 2].map(|k| hi[k].min(g.a[k] + r)));
        again(&mut m, &mut found, l, h, tol);
    }
    let hold = if found || g.d <= 1e-7 { bite(a, b) } else { Some((0.0, m.at)) };
    if let Some((thick, at)) = hold.filter(|h| h.0 >= graze(a, b) && (!found || m.through)) {
        let pad = 1e-5 + a.size().max(b.size()) * 1e-6;
        again(&mut m, &mut found, [0, 1, 2].map(|k| a.lo[k].max(b.lo[k]) - pad), [0, 1, 2].map(|k| a.hi[k].min(b.hi[k]) + pad), thick * 0.5);
        if !found {
            (m.at, m.deep, m.axis, m.through, found) = (at, thick, m.axis.min(2), true, true);
        }
    }
    m.thick = hold.map_or(f32::INFINITY, |h| h.0);
    if !found {
        m.at = mul(add(g.a, g.b), 0.5);
        if m.axis > 2 {
            let face = |p: &Put, t: u32| { let [x, y, z] = p.s.tris[t as usize]; norm_or(p.x.dir(cross(sub(y, x), sub(z, x))), Y) };
            let n = if g.d > tol * 0.1 { sub(g.a, g.b) } else if b.size() >= a.size() { face(b, g.tb) } else { mul(face(a, g.ta), -1.0) };
            let u = (0..3).max_by(|x, y| n[*x].abs().total_cmp(&n[*y].abs())).unwrap_or(1);
            (m.axis, m.side) = (u as u32, n[u].signum());
        }
        if m.axis == 1 && m.rest.is_empty() {
            m.rest = vec![m.at];
        }
    }
    Some(m)
}
