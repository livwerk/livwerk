use crate::tree::*;
use engine_core_mesh::{Mesh, normals};
use std::collections::{HashMap, HashSet};

pub struct Part {
    pub m: Mesh,
    pub sway: Vec<[f32; 4]>,
}

impl Part {
    pub fn new(mat: &str) -> Part {
        let mut m = Mesh::new();
        m.mat(mat);
        Part { m, sway: Vec::new() }
    }
    fn put(&mut self, p: P, uv: [f64; 2], c: P, w: P) -> u32 {
        let k = c.map(|v| (255.0 * v.min(1.0) + 0.5).floor() as u8);
        self.sway.push([w[0] as f32, w[1] as f32, w[2] as f32, 0.0]);
        self.m.push(p.map(|v| v as f32), [0.0, 1.0, 0.0], uv.map(|v| v as f32), [k[0], k[1], k[2], 255])
    }
    fn tri(&mut self, a: u32, b: u32, c: u32) {
        self.m.push_tri(a, b, c, 0);
    }
    pub fn done(mut self, crease: f32, wind: bool) -> Mesh {
        if wind {
            self.m.attrs.push(engine_core_mesh::chan::Attr { name: "_SWAY".into(), dim: 3, dir: false, vals: self.sway });
        }
        normals::auto(&mut self.m, crease);
        self.m
    }
}

pub struct Layer {
    pub y: [f64; 2],
    pub color: P,
    pub thick: f64,
    pub wave: [f64; 2],
}

pub struct Tint {
    pub base: P,
    pub mottle: f64,
    pub layers: Vec<Layer>,
}

impl Tint {
    fn at(&self, p: P, r: f64) -> P {
        let d = 1.0 - self.mottle + self.mottle * noise([p[0] * 3.0, p[1] * 1.3, p[2] * 3.0], 6);
        self.layers.iter().fold(mul(self.base, d), |c, l| {
            let w = smooth(l.y[0], l.y[1], p[1] + l.wave[0] * noise(mul(p, l.wave[1]), 4)) * if l.thick > 0.0 { (r / l.thick).min(1.0) } else { 1.0 };
            [0, 1, 2].map(|k| c[k] * (1.0 + (l.color[k] - 1.0) * w))
        })
    }
}

pub struct Stub {
    pub high: f64,
    pub dir: P,
    pub r: f64,
    pub long: f64,
}

pub struct Wood {
    pub seed: u32,
    pub fine: f64,
    pub thin: f64,
    pub tile: f64,
    pub flare: f64,
    pub roots: f64,
    pub lobes: f64,
    pub tint: Tint,
    pub claws: Option<(u32, f64, f64)>,
    pub stubs: Vec<Stub>,
}

const SIDES: [(f64, f64); 6] = [(0.16, 14.0), (0.08, 10.0), (0.04, 7.0), (0.018, 5.0), (0.008, 4.0), (0.0, 3.0)];

struct Limb<'a> {
    pts: &'a [P],
    rs: &'a [f64],
    sway: &'a [P],
    trunk: bool,
    blunt: bool,
}

fn sweep(o: &Wood, out: &mut Part, l: Limb) {
    let (pts, rs, seed, last) = (l.pts, l.rs, o.seed as f64, l.pts.len() - 1);
    let big = rs[0].max(rs[2.min(rs.len() - 1)]);
    let n = (SIDES.iter().find(|s| big > s.0).unwrap_or(&SIDES[5]).1 * o.fine + 0.5).floor().max(3.0) as u32;
    let wrap = (6.283 * big / o.tile + 0.5).floor().max(1.0);
    let mut d = unit(sub(pts[1], pts[0]));
    let mut s = unit(cross(d, if d[1].abs() > 0.8 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }));
    let (mut run, mut was) = (0.0, None::<u32>);
    for (i, p) in pts.iter().enumerate() {
        let (now, end) = (unit_or(sub(pts[(i + 1).min(last)], pts[i.saturating_sub(1)]), d), i == last);
        s = unit_or(sub(s, mul(now, dot(s, now))), s);
        let b = cross(now, s);
        run += if i > 0 { len(sub(*p, pts[i - 1])) } else { 0.0 };
        let first = out.m.nv() as u32;
        for k in 0..=n {
            let a = 6.2832 * k as f64 / n as f64;
            let dir = add(mul(s, a.cos()), b, a.sin());
            let mut r = if end && !l.blunt { rs[i] * 0.25 } else { rs[i] };
            if big > 0.03 {
                r *= 1.0 + o.lobes * 1.6 * noise([dir[0] * 1.6 + 3.0, p[1] * 1.1, dir[2] * 1.6], o.seed + 3) + o.lobes * 0.7 * noise([dir[0] * 4.0 + 3.0, p[1] * 3.2, dir[2] * 4.0], o.seed + 5);
            }
            if l.trunk {
                let h = p[1].max(0.0) / rs[0];
                let leg = (a * o.roots + 1.2 * noise([p[1] * 0.7, seed, 2.0], o.seed) + 2.2 * noise([dir[0], dir[2], seed], 4)).cos().max(0.0).powf(1.5);
                r *= 1.0 + o.flare * (-h / 2.1).exp() * (0.3 + 1.5 * leg) + o.flare * 0.12 * leg * (-h / 5.0).exp();
            }
            let q = add(*p, dir, r);
            let q = if l.blunt && end { add(q, now, rs[i] * 1.6 * noise([k as f64 * 1.9, i as f64, seed], 8)) } else { q };
            out.put(q, [k as f64 / n as f64 * wrap, run / o.tile], o.tint.at(q, rs[i]), l.sway[i]);
        }
        for k in 0..was.map_or(0, |_| n) {
            let (a, c) = (was.unwrap_or(0) + k, first + k);
            out.tri(a, a + 1, c + 1);
            out.tri(a, c + 1, c);
        }
        if end {
            let tip = out.put(add(*p, now, if l.blunt { -rs[i] * 0.4 } else { rs[i] }), [0.5, run / o.tile], o.tint.at(*p, rs[i]), l.sway[i]);
            (0..n).for_each(|k| out.tri(first + k, first + k + 1, tip));
        }
        (was, d) = (Some(first), now);
    }
}

pub fn wood(o: &Wood, nodes: &[Node], mat: &str) -> Part {
    let mut out = Part::new(mat);
    for (l, on) in chains(nodes) {
        let keep: Vec<usize> = l.iter().copied().filter(|i| nodes[*i].r >= o.thin).collect();
        let own = nodes[l[2.min(l.len() - 1)]].r;
        let (mut pts, mut rs, mut sway) = (Vec::<P>::new(), Vec::new(), Vec::new());
        for (k, i) in keep.iter().enumerate() {
            let (p, full) = (nodes[*i].p, nodes[*i].r);
            let r = match k { 0 if on => (full * 0.85).min(own * 1.9), 1 if on => full * 1.25, _ => full };
            if k > 0 && k + 1 < keep.len() && pts.len() > 1 {
                let a = pts[pts.len() - 1];
                let (mid, way) = (sub(p, a), unit(sub(nodes[keep[k + 1]].p, a)));
                let (bend, long) = if r > 0.03 { (0.035, 1.6) } else { (0.3, 5.0) };
                if len(sub(mid, mul(way, dot(mid, way)))) < r * bend / o.fine && len(mid) < (r * long).max(0.12) / o.fine {
                    continue;
                }
            }
            pts.push(p);
            rs.push(r);
            sway.push(nodes[*i].sway);
        }
        if keep.len() > 1 && pts.len() > 1 {
            sweep(o, &mut out, Limb { pts: &pts, rs: &rs, sway: &sway, trunk: !on, blunt: false });
        }
    }
    if let Some((many, long, thick)) = o.claws {
        let mut r = Dice::new(o.seed + 91);
        let spin = r.roll() * 6.28;
        for i in 0..many {
            let a = spin + i as f64 * 6.283 / many as f64 + 0.35 * r.both();
            let (l, w) = (long * (0.75 + 0.5 * r.roll()), thick * (0.8 + 0.4 * r.roll()));
            let pts: Vec<P> = [(0.0, 0.24, 0.0), (0.16, 0.2, 0.0), (0.42, 0.07, 0.25), (0.7, 0.015, 0.3), (1.0, -0.12, 0.35), (1.2, -0.42, 0.35)].iter().map(|(t, h, j)| { let b = a + if *j > 0.0 { j * r.both() } else { 0.0 }; [b.sin() * l * t, h * l, b.cos() * l * t] }).collect();
            let c = curve(&pts, if o.fine > 0.7 { 2 } else { 1 });
            let rs: Vec<f64> = (0..c.len()).map(|k| w * (1.0 - 0.86 * (k as f64 / (c.len() - 1) as f64).powf(0.8))).collect();
            sweep(o, &mut out, Limb { pts: &c, rs: &rs, sway: &vec![[0.0; 3]; c.len()], trunk: false, blunt: false });
        }
    }
    for s in &o.stubs {
        let n = nodes.iter().reduce(|a, b| if b.r > a.r * 0.55 && (b.p[1] - s.high).abs() < (a.p[1] - s.high).abs() { b } else { a }).unwrap_or(&nodes[0]);
        let d = unit(s.dir);
        let pts = [n.p, add(n.p, d, n.r * 0.9), add(n.p, d, n.r + s.long * 0.4), add(add(n.p, d, s.long), [0.0, -0.25, 0.0], s.long * 0.3)];
        sweep(o, &mut out, Limb { pts: &pts, rs: &[s.r * 1.9, s.r * 1.6, s.r, s.r * 0.55], sway: &[n.sway; 4], trunk: false, blunt: true });
    }
    out
}

pub struct Twigs {
    pub under: f64,
    pub wide: f64,
    pub most: usize,
    pub shortest: usize,
    pub least: f64,
    pub step: f64,
    pub tint: P,
}

pub fn twigs(o: &Twigs, nodes: &[Node], only: Option<&HashSet<usize>>, mat: &str) -> Part {
    let mut out = Part::new(mat);
    let thin = |i: usize| nodes[i].r < o.under && only.is_none_or(|l| l.contains(&i));
    for (l, _) in chains(nodes) {
        let s: Vec<usize> = (0..l.len()).filter(|k| thin(l[*k]) || l.get(k + 1).is_some_and(|i| thin(*i))).map(|k| l[k]).collect();
        if s.len() < o.shortest.max(2) {
            continue;
        }
        let ends = sub(nodes[s[0]].p, nodes[s[s.len() - 1]].p);
        let n = o.most.min(if o.step > 0.0 { (len(ends) / o.step).ceil() } else { (s.len() as f64 / 4.0).ceil() } as usize).max(1);
        let at: Vec<&Node> = (0..=n).map(|k| &nodes[s[((s.len() - 1) as f64 * k as f64 / n as f64 + 0.5).floor() as usize]]).collect();
        let d = unit(sub(at[n].p, at[0].p));
        let up = if d[1].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
        let side = unit(sub(up, mul(d, dot(up, d))));
        let first = out.m.nv() as u32;
        for (k, q) in at.iter().enumerate() {
            let w = o.wide * o.least.max(q.r.min(o.under * 0.7) * if k == n { 0.5 } else { 1.0 });
            for e in [w, -w] {
                out.put(add(q.p, side, e), [0.0; 2], o.tint, q.sway);
            }
        }
        for k in (0..n as u32).map(|k| first + k * 2) {
            out.tri(k, k + 1, k + 3);
            out.tri(k, k + 3, k + 2);
        }
    }
    out
}

pub struct Cell {
    pub uv: [f64; 4],
    pub size: [f64; 2],
    pub at: P,
    pub right: P,
    pub up: P,
}

pub struct Leaf {
    pub seed: u32,
    pub cells: Vec<Cell>,
    pub scale: [f64; 2],
    pub fold: f64,
    pub droop: f64,
    pub rows: u32,
    pub cross: bool,
    pub lift: P,
    pub dark: [f64; 2],
    pub warm: f64,
    pub dim: f64,
    pub deep: f64,
    pub lump: f64,
}

fn glow(sites: &[Site]) -> Vec<f64> {
    const CELL: f64 = 0.22;
    let key = |p: P| p.map(|v| (v / CELL).floor() as i64);
    let mut map = HashMap::<[i64; 3], f64>::new();
    sites.iter().for_each(|s| *map.entry(key(s.at)).or_default() += 1.0);
    let thick = 1.1 * sites.len() as f64 / map.len().max(1) as f64;
    let ring: Vec<P> = std::iter::once([0.0, 1.0, 0.0]).chain((0..8).map(|i| { let a = i as f64 * 0.785 + 0.3; [0.766 * a.sin(), 0.643, 0.766 * a.cos()] })).collect();
    let lit: Vec<f64> = sites.iter().map(|s| ring.iter().map(|d| (-0.42 * (0..13).map(|k| map.get(&key(add(s.at, *d, (1.2 + k as f64) * CELL))).copied().unwrap_or(0.0)).sum::<f64>() / thick).exp()).sum::<f64>() / ring.len() as f64).collect();
    let mid = lit.iter().sum::<f64>() / lit.len().max(1) as f64;
    lit.iter().map(|v| v.max(0.03) / mid).collect()
}

fn shade(o: &Leaf, s: &Site, lit: f64, r: &mut Dice) -> P {
    let c = 0.62 + 0.38 * smooth(o.dark[0], o.dark[1], s.at[1]) + 0.25 * (r.roll() - 0.5);
    let w = o.warm * (r.roll() - 0.35);
    let mut c = [(c * (1.0 + 0.15 * w)).min(1.0), (c * (1.0 - 0.35 * (-w).max(0.0) + 0.2 * w.max(0.0))).min(1.0), (c * 0.95).min(1.0)];
    if o.lump > 0.0 {
        c = mul(c, ((1.0 + o.lump * noise([s.at[0] * 3.1, s.at[1] * 3.7, s.at[2] * 3.1], 12)) * (1.0 - o.lump / 2.0 + o.lump * r.roll())).min(1.9));
    }
    if o.deep > 0.0 {
        c = mul(c, (lit.powf(o.deep) * (0.8 + 0.4 * r.roll())).min(2.0));
    }
    mul(c, o.dim)
}

pub fn cards(o: &Leaf, sites: &[Site], mat: &str) -> Part {
    let (mut out, mut r) = (Part::new(mat), Dice::new(o.seed + 5));
    let lit = if o.deep > 0.0 { glow(sites) } else { vec![1.0; sites.len()] };
    let wide = if o.fold == 0.0 { 1 } else { 2u32 };
    for (s, lit) in sites.iter().zip(lit) {
        let g = &o.cells[r.pick(o.cells.len())];
        let k = o.scale[0] + (o.scale[1] - o.scale[0]) * r.roll();
        let (dir, spot) = (unit(s.dir), mul(g.at, -1.0));
        let flap = (s.sway[2] + 0.06 * noise(mul(s.at, 9.0), 3) + 1.0) % 1.0;
        let c = shade(o, s, lit, &mut r);
        let wild = [r.roll() - 0.5, r.roll() - 0.5, r.roll() - 0.5];
        let mut face = unit_or(sub(add(o.lift, wild, 0.9), mul(dir, dot(o.lift, dir))), [1.0, 0.0, 0.0]);
        for t in 0..if o.cross { 2 } else { 1 } {
            let x = unit_or(cross(dir, face), [1.0, 0.0, 0.0]);
            let z = cross(x, dir);
            let (a, b) = if t == 1 { (z, mul(x, -1.0)) } else { (x, z) };
            let first = out.m.nv() as u32;
            for j in 0..=o.rows {
                for i in 0..=wide {
                    let (u, v) = (i as f64 / wide as f64, j as f64 / o.rows as f64);
                    let (lx, ly) = ((u - 0.5) * g.size[0] - dot(spot, g.right), (v - 0.5) * g.size[1] - dot(spot, g.up));
                    let e = ly.max(0.0) / g.size[1];
                    let p = add(add(add(s.at, a, lx * k), dir, ly * k), b, k * lx.abs() * -o.fold * 2.0);
                    out.put(add(p, [0.0, -1.0, 0.0], o.droop * k * e * e * g.size[1]), [g.uv[0] + (g.uv[2] - g.uv[0]) * u, g.uv[3] + (g.uv[1] - g.uv[3]) * v], c, [s.sway[0], e.min(1.0), flap]);
                }
            }
            for q in (0..o.rows).flat_map(|j| (0..wide).map(move |i| first + j * (wide + 1) + i)) {
                out.tri(q, q + 1, q + wide + 2);
                out.tri(q, q + wide + 2, q + wide + 1);
            }
            face = z;
        }
    }
    out
}

pub fn flecks(sites: &[Site], n: usize, edge: f64, colors: &[P], deep: f64, seed: u32, mat: &str) -> Part {
    let (mut out, mut r) = (Part::new(mat), Dice::new(seed + 71));
    let lit = if deep > 0.0 { glow(sites) } else { Vec::new() };
    for _ in 0..if sites.is_empty() { 0 } else { n } {
        let j = r.pick(sites.len());
        let (s, lit) = (&sites[j], lit.get(j).map_or(1.0, |v| v.powf(deep).min(2.0)));
        let at = add(s.at, r.cube(), 0.12);
        let face = unit([0.45 * r.both(), 0.6 + 0.45 * r.both(), 0.45 * r.both()]);
        let x = unit(cross(face, [r.both(), 0.2 * r.both(), r.both()]));
        let y = cross(face, x);
        let (a, b) = (r.roll() * (colors.len() - 1) as f64, r.roll());
        let i = (a as usize).min(colors.len().saturating_sub(2));
        let c = mul(mix(colors[i], colors[(i + 1).min(colors.len() - 1)], a - i as f64), (0.8 + 0.4 * b) * lit);
        let q = [[-0.5, -0.5], [0.5, -0.5], [0.5, 0.5], [-0.5, 0.5]].map(|[u, v]| out.put(add(add(at, x, u * edge), y, v * edge), [0.0; 2], c, [s.sway[0], 0.5, s.sway[2]]));
        out.tri(q[0], q[1], q[2]);
        out.tri(q[0], q[2], q[3]);
    }
    out
}
