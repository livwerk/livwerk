use std::collections::{HashMap, HashSet};

pub type P = [f64; 3];

pub fn add(a: P, b: P, k: f64) -> P {
    [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
}
pub fn sub(a: P, b: P) -> P {
    add(a, b, -1.0)
}
pub fn mul(a: P, k: f64) -> P {
    [a[0] * k, a[1] * k, a[2] * k]
}
pub fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: P, b: P) -> P {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn len(a: P) -> f64 {
    dot(a, a).sqrt()
}
pub fn unit_or(a: P, or: P) -> P {
    let l = len(a);
    if l > 1e-9 { mul(a, 1.0 / l) } else { or }
}
pub fn unit(a: P) -> P {
    unit_or(a, [0.0, 1.0, 0.0])
}
pub fn mix(a: P, b: P, t: f64) -> P {
    add(a, sub(b, a), t)
}
pub fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub struct Dice(u32);

impl Dice {
    pub fn new(seed: u32) -> Dice {
        Dice(seed.wrapping_mul(2_654_435_761))
    }
    pub fn roll(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let mut t = (self.0 ^ (self.0 >> 15)).wrapping_mul(1 | self.0);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        (t ^ (t >> 14)) as f64 / 4_294_967_296.0
    }
    pub fn both(&mut self) -> f64 {
        self.roll() * 2.0 - 1.0
    }
    pub fn cube(&mut self) -> P {
        [self.both(), self.both(), self.both()]
    }
    pub fn pick(&mut self, n: usize) -> usize {
        ((self.roll() * n as f64) as usize).min(n.saturating_sub(1))
    }
}

pub fn noise(p: P, seed: u32) -> f64 {
    let (c, f) = (p.map(f64::floor), p.map(|v| { let t = v - v.floor(); t * t * (3.0 - 2.0 * t) }));
    let at = |a: i64, b: i64, d: i64| {
        let k = |v: f64, o: i64, m: u32| ((v as i64 + o) as u32).wrapping_mul(m);
        let h = k(c[0], a, 374_761_393).wrapping_add(k(c[1], b, 668_265_263)).wrapping_add(k(c[2], d, 2_147_483_647 ^ 0x5bd1_e995)).wrapping_add(seed.wrapping_mul(1_274_126_177));
        let h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
        (h ^ (h >> 16)) as f64 / 4_294_967_296.0
    };
    let m = |a: f64, b: f64, t: f64| a + (b - a) * t;
    let face = |d: i64| m(m(at(0, 0, d), at(1, 0, d), f[0]), m(at(0, 1, d), at(1, 1, d), f[0]), f[1]);
    m(face(0), face(1), f[2]) * 2.0 - 1.0
}

pub fn curve(pts: &[P], per: usize) -> Vec<P> {
    let mut out = Vec::new();
    for i in 0..pts.len().saturating_sub(1) {
        let (a, b, c, d) = (pts[i.saturating_sub(1)], pts[i], pts[i + 1], pts[(i + 2).min(pts.len() - 1)]);
        for k in 0..per {
            let t = k as f64 / per as f64;
            let (t2, t3) = (t * t, t * t * t);
            out.push([0, 1, 2].map(|q| 0.5 * (2.0 * b[q] + (c[q] - a[q]) * t + (2.0 * a[q] - 5.0 * b[q] + 4.0 * c[q] - d[q]) * t2 + (3.0 * b[q] - a[q] - 3.0 * c[q] + d[q]) * t3)));
        }
    }
    out.extend(pts.last());
    out
}

fn resample(path: &[P], step: f64) -> Vec<P> {
    let mut out = vec![path[0]];
    for w in path.windows(2) {
        let n = (len(sub(w[1], w[0])) / step + 0.5).floor().max(1.0);
        out.extend((1..=n as usize).map(|k| mix(w[0], w[1], k as f64 / n)));
    }
    out
}

pub struct Puff {
    pub at: P,
    pub size: P,
    pub many: f64,
    pub hollow: f64,
    pub lean: [f64; 2],
}

pub struct Gaps {
    pub cell: P,
    pub keep: f64,
    pub salt: u32,
    pub under: f64,
    pub lines: Vec<(P, P, f64)>,
}

impl Gaps {
    pub fn open(&self, p: P, seed: u32) -> bool {
        noise([0, 1, 2].map(|k| p[k] / self.cell[k]), seed + self.salt) > self.keep && self.lines.iter().all(|(at, way, wide)| { let d = sub(p, *at); len(sub(d, mul(*way, dot(d, *way)))) > *wide })
    }
}

pub struct Grow {
    pub seed: u32,
    pub stems: Vec<Vec<P>>,
    pub crown: Vec<Puff>,
    pub points: f64,
    pub step: f64,
    pub reach: f64,
    pub kill: f64,
    pub pull: P,
    pub wander: f64,
    pub base: f64,
    pub tip: f64,
    pub power: f64,
    pub sag: f64,
    pub rough: f64,
    pub taper: f64,
    pub open: f64,
    pub full: f64,
    pub apart: u32,
    pub light: Option<crate::tree_light::Light>,
}

#[derive(Clone)]
pub struct Node {
    pub p: P,
    pub up: Option<usize>,
    pub dir: P,
    pub kids: Vec<usize>,
    pub r: f64,
    pub sway: P,
    pub off: bool,
}

struct Near {
    cell: f64,
    map: HashMap<[i64; 3], Vec<usize>>,
}

impl Near {
    fn key(&self, p: P) -> [i64; 3] {
        p.map(|v| (v / self.cell).floor() as i64)
    }
    fn put(&mut self, p: P, i: usize) {
        self.map.entry(self.key(p)).or_default().push(i);
    }
    fn find(&self, p: P, nodes: &[Node]) -> Option<(usize, f64)> {
        let (k, mut best, mut far) = (self.key(p), None, self.cell * self.cell);
        for n in 0..27 {
            for i in self.map.get(&[k[0] + n / 9 - 1, k[1] + n / 3 % 3 - 1, k[2] + n % 3 - 1]).into_iter().flatten() {
                let d = sub(p, nodes[*i].p);
                if dot(d, d) < far {
                    (best, far) = (Some(*i), dot(d, d));
                }
            }
        }
        best.map(|i| (i, far.sqrt()))
    }
}

fn put(nodes: &mut Vec<Node>, grid: &mut Near, p: P, up: Option<usize>, dir: P) -> usize {
    nodes.push(Node { p, up, dir, kids: Vec::new(), r: 0.0, sway: [0.0; 3], off: false });
    let i = nodes.len() - 1;
    if let Some(u) = up {
        nodes[u].kids.push(i);
    }
    grid.put(p, i);
    i
}

pub fn grow(o: &Grow) -> Vec<Node> {
    let (mut r, mut nodes, mut grid) = (Dice::new(o.seed), Vec::<Node>::new(), Near { cell: o.reach, map: HashMap::new() });
    for s in &o.stems {
        let mut was = nodes.iter().enumerate().map(|(i, n)| (i, len(sub(n.p, s[0])))).reduce(|a, b| if b.1 < a.1 { b } else { a }).map(|x| x.0);
        let l = resample(s, o.step);
        for i in was.map_or(0, |_| 1)..l.len() {
            was = Some(put(&mut nodes, &mut grid, l[i], was, unit(sub(l[(i + 1).min(l.len() - 1)], l[i.saturating_sub(1)]))));
        }
    }
    let all: f64 = o.crown.iter().map(|b| b.many).sum();
    let mut left = Vec::new();
    for b in &o.crown {
        for _ in 0..(o.points * b.many / all + 0.5).floor() as usize {
            let (d, q) = (unit(r.cube()), b.hollow + (1.0 - b.hollow) * r.roll().powf(0.6));
            let v = [0, 1, 2].map(|k| d[k] * b.size[k] * q);
            left.push([b.at[0] + v[0], b.at[1] + v[1] + b.lean[0] * v[0] + b.lean[1] * v[2], b.at[2] + v[2]]);
        }
    }
    let far = |f: fn(f64, f64) -> f64, s: f64| [0, 1, 2].map(|k| o.crown.iter().map(|b| b.at[k] + s * b.size[k]).chain(o.stems.iter().flatten().map(|p| p[k])).fold(if s > 0.0 { f64::MIN } else { f64::MAX }, f));
    let mut shade = o.light.as_ref().map(|l| (l, crate::tree_light::Shade::new(l.cell, o.step, far(f64::min, -1.0), far(f64::max, 1.0))));
    for _ in 0..160 {
        let (mut order, mut pulls) = (Vec::new(), HashMap::<usize, P>::new());
        left.retain(|p| match grid.find(*p, &nodes) {
            Some((_, d)) if d < o.kill => false,
            Some((i, _)) => {
                let v = unit(sub(*p, nodes[i].p));
                pulls.entry(i).and_modify(|w| *w = add(*w, v, 1.0)).or_insert_with(|| { order.push(i); v });
                true
            }
            None => true,
        });
        if order.is_empty() {
            break;
        }
        for i in order {
            let n = nodes[i].clone();
            let mut ahead = unit(add(add(add(unit(pulls[&i]), n.dir, 0.55), o.pull, 1.0), r.cube(), o.wander));
            if let Some((l, s)) = &shade {
                if s.light(n.p) < l.need * r.roll() {
                    continue;
                }
                ahead = unit(add(ahead, s.toward(n.p), l.turn));
            }
            let along = dot(ahead, n.dir);
            let d = if along < o.open { unit(add(ahead, n.dir, o.open + 0.05 - along)) } else { ahead };
            let p = add(n.p, d, o.step);
            if o.apart > 0 && !n.kids.is_empty() {
                let (mut a, mut b, mut busy) = (i, i, n.kids.len() > 1);
                for _ in 0..o.apart {
                    if busy {
                        break;
                    }
                    (a, b) = (nodes[a].up.unwrap_or(a), nodes[b].kids.first().copied().unwrap_or(b));
                    busy = nodes[a].kids.len() > 1 || nodes[b].kids.len() > 1;
                }
                if busy {
                    continue;
                }
            }
            if n.kids.len() < 3 && n.kids.iter().all(|k| len(sub(nodes[*k].p, p)) >= o.step * 0.45) {
                put(&mut nodes, &mut grid, p, Some(i), d);
                if let Some((_, s)) = &mut shade {
                    s.cast(p);
                }
            }
        }
    }
    shape(o, &mut nodes);
    if let Some((l, s)) = &shade {
        crate::tree_light::thin(&mut nodes, s, l.need, o.base * 0.3, &mut || r.roll());
    }
    nodes
}

fn shape(o: &Grow, nodes: &mut [Node]) {
    for i in (0..nodes.len()).rev() {
        let sum: f64 = nodes[i].kids.iter().map(|k| nodes[*k].r.powf(o.power)).sum();
        nodes[i].r = if nodes[i].kids.is_empty() { o.tip } else { (sum * (1.0 + o.taper * o.step)).powf(1.0 / o.power) };
    }
    let top = nodes[0].r;
    nodes.iter_mut().for_each(|n| n.r = o.tip + (o.base - o.tip) * ((n.r - o.tip) / (top - o.tip).max(1e-6)).max(0.0).powf(o.full));
    for _ in 0..3 {
        let was: Vec<P> = nodes.iter().map(|n| n.p).collect();
        for i in 0..nodes.len() {
            let Some(up) = nodes[i].up else { continue };
            if let Some(k) = nodes[i].kids.iter().copied().reduce(|a, b| if nodes[a].r > nodes[b].r { a } else { b }) {
                nodes[i].p = mix(was[i], mix(was[up], was[k], 0.5), 0.5);
            }
        }
    }
    let (mut drop, mut run, mut key) = (vec![0f32; nodes.len()], vec![0f32; nodes.len()], Dice::new(o.seed + 55));
    for i in 0..nodes.len() {
        if let Some(up) = nodes[i].up {
            let d = sub(nodes[i].p, nodes[up].p);
            drop[i] = (drop[up] as f64 + o.sag * d[0].hypot(d[2]) * (0.02 / nodes[i].r).min(1.0)) as f32;
        }
    }
    for (n, drop) in nodes.iter_mut().zip(&drop) {
        let (a, q) = (o.rough * smooth(0.0, 0.5, n.p[1]) * (n.r / 0.03).min(1.0), mul(n.p, 1.7));
        n.p = [n.p[0] + a * 3.0 * noise(q, o.seed), n.p[1] - *drop as f64, n.p[2] + a * 3.0 * noise(q, o.seed + 9)];
    }
    for i in 0..nodes.len() {
        let on = nodes[i].up.filter(|_| nodes[i].r < o.base * 0.42);
        run[i] = on.map_or(0.0, |u| (run[u] as f64 + len(sub(nodes[i].p, nodes[u].p))) as f32);
        nodes[i].sway[2] = on.filter(|u| run[*u] > 0.0).map(|u| nodes[u].sway[2]).unwrap_or_else(|| key.roll());
    }
    let long = run.iter().fold(1e-3f64, |a, b| a.max(*b as f64));
    nodes.iter_mut().zip(&run).for_each(|(n, r)| n.sway[0] = (*r as f64 / long).powf(1.5));
}

pub fn prune(nodes: &mut [Node], ok: &dyn Fn(P) -> bool, under: f64) {
    for i in (1..nodes.len()).rev() {
        let kids: Vec<usize> = nodes[i].kids.iter().copied().filter(|k| !nodes[*k].off).collect();
        nodes[i].off = kids.is_empty() && nodes[i].r < under && !ok(nodes[i].p);
        nodes[i].kids = kids;
    }
}

pub fn chains(nodes: &[Node]) -> Vec<(Vec<usize>, bool)> {
    let mut open: Vec<(usize, Option<usize>)> = (0..nodes.len()).filter(|i| nodes[*i].up.is_none()).map(|i| (i, None)).collect();
    let mut out = Vec::new();
    while let Some((from, on)) = open.pop() {
        let (mut l, mut i) = (on.into_iter().chain([from]).collect::<Vec<_>>(), from);
        while !nodes[i].kids.is_empty() {
            let mut kids = nodes[i].kids.clone();
            kids.sort_by(|a, b| nodes[*b].r.total_cmp(&nodes[*a].r));
            open.extend(kids[1..].iter().map(|m| (*m, Some(i))));
            i = kids[0];
            l.push(i);
        }
        out.push((l, on.is_some()));
    }
    out
}

#[derive(Clone)]
pub struct Site {
    pub at: P,
    pub dir: P,
    pub sway: P,
    pub i: usize,
}

pub fn sites(nodes: &[Node], many: usize, seed: u32, under: f64, spread: f64, up: f64, ok: &dyn Fn(P) -> bool) -> Vec<Site> {
    let (mut last, mut more) = (Vec::new(), Vec::new());
    for (i, n) in nodes.iter().enumerate() {
        let Some(u) = n.up.filter(|_| n.r <= under && !n.off && ok(n.p)) else { continue };
        let s = Site { at: n.p, dir: unit(sub(n.p, nodes[u].p)), sway: n.sway, i };
        if n.kids.is_empty() { last.push(s) } else { more.push(s) }
    }
    let mut r = Dice::new(seed + 31);
    if many <= last.len() {
        let mut all: Vec<(f64, Site)> = last.into_iter().map(|e| (r.roll(), e)).collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        return all.into_iter().take(many).map(|e| e.1).collect();
    }
    let turn = |r: &mut Dice, e: &Site, w: f64| { let d = [r.both(), r.roll() * 1.4 - 0.5, r.both()]; Site { dir: unit(add(add(e.dir, d, w), [0.0, up, 0.0], 1.0)), ..e.clone() } };
    let mut out: Vec<Site> = last.iter().map(|e| turn(&mut r, e, 0.25)).collect();
    if more.is_empty() {
        more.clone_from(&last);
    }
    for i in 0..if last.is_empty() { 0 } else { many - last.len() } {
        let from = if i % 3 > 0 { &last } else { &more };
        let k = r.pick(from.len());
        out.push(turn(&mut r, &from[k], spread));
    }
    out
}

pub fn hold(nodes: &[Node], sites: &[Site], thin: f64) -> HashSet<usize> {
    let mut keep = HashSet::new();
    for s in sites {
        let mut i = s.i;
        while let Some(up) = nodes[i].up.filter(|_| nodes[i].r < thin) {
            if !keep.insert(i) {
                break;
            }
            i = up;
        }
    }
    keep
}
