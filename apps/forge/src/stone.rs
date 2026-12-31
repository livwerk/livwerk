use crate::ray::Bvh;
use crate::sm::{Sm, key};
use crate::tnoise::{h01, sm};
use engine_core_base::fm;
use engine_core_mesh::noise;
use engine_core_mesh::v::*;

pub struct Edge {
    pub a: V3,
    pub b: V3,
    pub n: V3,
    pub turn: f32,
}

pub struct Edges {
    pub list: Vec<Edge>,
    bvh: Option<Bvh>,
}

impl Edges {
    pub fn new(m: &Sm, deg: f32) -> Edges {
        let mut e: Vec<(u64, u32, bool)> = Vec::with_capacity(m.tris.len() * 3);
        for (t, x) in m.tris.iter().enumerate() {
            (0..3).for_each(|k| e.push((key(x[k], x[(k + 1) % 3]), t as u32, x[k] < x[(k + 1) % 3])));
        }
        e.sort_unstable();
        let lim = fm::cosf(rad(deg));
        let mut list = Vec::new();
        for w in e.windows(2) {
            if w[0].0 != w[1].0 || w[0].2 == w[1].2 {
                continue;
            }
            let (n0, n1) = (norm(m.face(w[0].1 as usize)), norm(m.face(w[1].1 as usize)));
            let c = dot(n0, n1);
            if c > lim {
                continue;
            }
            let (a, b) = (m.pos[(w[0].0 >> 32) as usize], m.pos[w[0].0 as u32 as usize]);
            let far = m.tris[w[1].1 as usize].iter().map(|v| m.pos[*v as usize]).fold(0f32, |s, p| { let d = dot(sub(p, a), n0); if d.abs() > s.abs() { d } else { s } });
            if far < 0.0 {
                list.push(Edge { a, b, n: norm_or(add(n0, n1), n0), turn: fm::acosf(c.clamp(-1.0, 1.0)) });
            }
        }
        let soup: Vec<[V3; 3]> = list.iter().map(|e| { let l = dist(e.a, e.b); [e.a, e.b, madd(lerp(e.a, e.b, 0.5), perp(norm_or(sub(e.b, e.a), Y)), l * 1e-4 + 1e-9)] }).collect();
        Edges { bvh: (!soup.is_empty()).then(|| Bvh::build(&soup)), list }
    }

    pub fn near(&self, p: V3, reach: f32) -> Option<(f32, usize, V3)> {
        self.bvh.as_ref()?.nearest(p, reach).map(|(i, q, d2)| (fm::sqrtf(d2), i as usize, q))
    }

    pub fn length(&self) -> f32 {
        self.list.iter().map(|e| dist(e.a, e.b)).sum()
    }
}

pub struct Weather {
    pub wear: f32,
    pub chips: f32,
    pub chip: f32,
    pub cracks: f32,
    pub crack_w: f32,
    pub crack_d: f32,
    pub crack_s: f32,
    pub pits: f32,
    pub pit: f32,
    pub rough: f32,
    pub rough_s: f32,
    pub spall: f32,
    pub spall_d: f32,
    pub spall_s: f32,
    pub detail: f32,
    pub seed: u32,
    pub limit: usize,
    pub tint: f32,
    pub angle: f32,
}

struct Chip {
    c: V3,
    n: V3,
    r: f32,
    d: f32,
}

fn chips(e: &Edges, o: &Weather) -> Vec<Chip> {
    let total = e.length();
    let want = (total * o.chips).min(60_000.0) as usize;
    let mut cum = Vec::with_capacity(e.list.len());
    let mut s = 0.0;
    for x in &e.list {
        s += dist(x.a, x.b) * (0.4 + x.turn);
        cum.push(s);
    }
    (0..want).map(|i| {
        let r = |k: i32| h01(i as i32, k, 7, o.seed ^ 0x51f1);
        let at = r(0) * s;
        let j = cum.partition_point(|c| *c < at).min(e.list.len() - 1);
        let x = &e.list[j];
        let big = 0.35 + 0.65 * r(2) * r(2) + if r(3) > 0.93 { 1.2 } else { 0.0 };
        let rad = o.chip * big;
        let t = norm_or(sub(x.b, x.a), Y);
        let w = norm_or(cross(t, x.n), perp(x.n));
        let n = norm(add(x.n, add(mul(t, (r(4) - 0.5) * 1.1), mul(w, (r(5) - 0.5) * 1.3))));
        Chip { c: lerp(x.a, x.b, r(1)), n, r: rad, d: rad * (0.28 + 0.3 * r(6)) }
    }).collect()
}

struct Grid {
    cell: f32,
    map: crate::vox::FastMap<u64, Vec<u32>>,
}

impl Grid {
    fn key(&self, p: V3) -> [i64; 3] {
        p.map(|x| (x / self.cell).floor() as i64)
    }
    fn id(k: [i64; 3]) -> u64 {
        (k[0] & 0x1f_ffff) as u64 | ((k[1] & 0x1f_ffff) as u64) << 21 | ((k[2] & 0x1f_ffff) as u64) << 42
    }
    fn new(c: &[Chip]) -> Grid {
        let cell = c.iter().map(|c| c.r).fold(1e-6f32, f32::max) * 2.0;
        let mut g = Grid { cell, map: Default::default() };
        for (i, x) in c.iter().enumerate() {
            let (a, b) = (g.key(sub(x.c, [x.r; 3])), g.key(add(x.c, [x.r; 3])));
            for z in a[2]..=b[2] { for y in a[1]..=b[1] { for u in a[0]..=b[0] { g.map.entry(Grid::id([u, y, z])).or_default().push(i as u32) } } }
        }
        g
    }
    fn at(&self, p: V3) -> &[u32] {
        self.map.get(&Grid::id(self.key(p))).map_or(&[], |v| v.as_slice())
    }
}

fn crack(p: V3, o: &Weather) -> f32 {
    let q = mul(p, 1.0 / o.crack_s);
    let w = add(q, mul([noise::fbm(mul(q, 3.0), 3, 2.0, 0.5, o.seed + 1), noise::fbm(mul(q, 3.0), 3, 2.0, 0.5, o.seed + 2), noise::fbm(mul(q, 3.0), 3, 2.0, 0.5, o.seed + 3)], 0.35));
    let c = noise::cells(w, o.seed + 4);
    let live = noise::fbm(mul(q, 0.8), 2, 2.0, 0.5, o.seed + 5) * 0.9 + 0.5;
    if live > o.cracks { f32::INFINITY } else { (c.1 - c.0) * o.crack_s * 0.6 * (1.0 + 3.0 * sm(o.cracks - 0.12, o.cracks, live)) }
}

fn spall(p: V3, o: &Weather) -> f32 {
    let q = mul(p, 1.0 / o.spall_s);
    let v = 0.5 + 0.75 * noise::fbm(q, 5, 2.0, 0.55, o.seed + 31);
    (v - (1.0 - o.spall)) * o.spall_s * 0.7
}

pub fn weather(m: &mut Sm, o: &Weather) -> (usize, usize) {
    let e = Edges::new(m, o.angle);
    let reach = (o.wear * 1.6).max(if o.chips > 0.0 { o.chip * 1.8 } else { 0.0 });
    let coarse = if o.rough > 0.0 { (o.rough_s * 0.3).max(o.detail) } else { f32::INFINITY };
    let ch = if o.chips > 0.0 && !e.list.is_empty() { chips(&e, o) } else { Vec::new() };
    let grid = Grid::new(&ch);
    for _ in 0..40 {
        let n = m.split(
            &|m, _, a, b| {
                let (pa, pb) = (m.pos[a as usize], m.pos[b as usize]);
                let l = dist(pa, pb);
                if l <= o.detail * 1.4 {
                    return false;
                }
                if l > coarse * 1.4 {
                    return true;
                }
                let c = lerp(pa, pb, 0.5);
                if reach > 0.0 && e.near(c, reach + l * 0.6).is_some() {
                    return true;
                }
                if o.pits > 0.0 {
                    let q = noise::cells(mul(c, 0.5 / o.pit), o.seed + 21);
                    if q.2 < o.pits && q.0 * o.pit * 2.0 < o.pit * 1.1 + l * 0.5 {
                        return true;
                    }
                }
                (o.cracks > 0.0 && crack(c, o) < o.crack_w + l * 0.5) || (o.spall > 0.0 && spall(c, o).abs() < l * 0.8)
            },
            &|_, _| true,
            o.limit,
        );
        let all: Vec<u32> = (0..m.tris.len() as u32).collect();
        m.flips(&all, 8.0);
        if n == 0 {
            break;
        }
    }
    let nrm = m.normals();
    let chunk = 2048usize;
    let this = &*m;
    let out: Vec<(V3, f32)> = crate::par::rows(this.pos.len().div_ceil(chunk) as u32, &|r| {
        (r as usize * chunk..((r as usize + 1) * chunk).min(this.pos.len())).map(|v| {
            let (p0, n) = (this.pos[v], nrm[v]);
            let k = 1.0 - this.mask[v];
            let (mut p, mut dark) = (p0, 0f32);
            if k <= 0.0 {
                return (p0, 0.0);
            }
            if o.wear > 0.0 && let Some((d, i, _)) = e.near(p0, reach) {
                let x = &e.list[i];
                let w = o.wear * (0.55 + 0.9 * noise::fbm(mul(p0, 0.35 / o.wear), 3, 2.0, 0.5, o.seed + 11)).max(0.12);
                let t = (1.0 - d / (w * 1.6)).max(0.0);
                p = madd(p, x.n, -t * t * w * 0.62 * (x.turn / 1.57).min(1.4) * k);
            }
            let bend = if ch.is_empty() { [0.0; 3] } else { let q = mul(p0, 1.6 / o.chip); [noise::fbm(q, 3, 2.0, 0.5, o.seed + 12), noise::fbm(q, 3, 2.0, 0.5, o.seed + 13), noise::fbm(q, 3, 2.0, 0.5, o.seed + 14)] };
            for i in grid.at(p0) {
                let c = &ch[*i as usize];
                let q = sub(p, c.c);
                if dist(p0, c.c) < c.r * 1.4 {
                    let h = dot(q, c.n) + c.d + dot(bend, c.n) * c.d * 0.7;
                    let lat = len(sub(q, mul(c.n, dot(q, c.n)))) / c.r;
                    let h = h - sm(0.65, 1.15, lat) * c.d * 1.6;
                    let h = h.min(c.d * 1.2) * (1.0 - sm(c.d * 1.2, c.d * 4.2, h));
                    if h > 0.0 {
                        p = madd(p, c.n, -h * k);
                        dark = dark.max(0.15);
                    }
                }
            }
            let mut push = 0.0;
            if o.spall > 0.0 {
                let s = spall(p0, o);
                let t = sm(-o.detail * 0.5, o.detail * 0.8, s);
                push -= t * o.spall_d * (0.8 + 0.6 * noise::fbm(mul(p0, 3.0 / o.spall_s), 4, 2.0, 0.55, o.seed + 32));
                dark = dark.max(t * 0.35);
            }
            if o.cracks > 0.0 {
                let c = crack(p0, o);
                if c < o.crack_w {
                    let t = 1.0 - c / o.crack_w;
                    push -= t.sqrt() * o.crack_d;
                    dark = dark.max(t);
                }
            }
            if o.pits > 0.0 {
                let c = noise::cells(mul(p0, 0.5 / o.pit), o.seed + 21);
                if c.2 < o.pits {
                    let t = (1.0 - c.0 / (0.25 + 0.35 * c.2 / o.pits)).max(0.0);
                    push -= t.sqrt() * o.pit * 0.7;
                    dark = dark.max(t * 0.7);
                }
            }
            if o.rough > 0.0 {
                push += noise::fbm(mul(p0, 1.0 / o.rough_s), 5, 2.0, 0.55, o.seed + 22) * o.rough * 1.6;
            }
            (madd(p, n, push * k), dark)
        }).collect::<Vec<_>>()
    }).into_iter().flatten().collect();
    for (v, (p, d)) in out.into_iter().enumerate() {
        m.pos[v] = p;
        if o.tint > 0.0 && d > 0.0 {
            let k = 1.0 - d * o.tint;
            (0..3).for_each(|i| m.col[v][i] = (m.col[v][i] as f32 * k) as u8);
        }
    }
    tidy(m, o.detail);
    (e.list.len(), ch.len())
}

fn tidy(m: &mut Sm, detail: f32) {
    let all: Vec<u32> = (0..m.tris.len() as u32).collect();
    m.flips(&all, 25.0);
    for _ in 0..4 {
        let l = vec![detail * 0.35; m.pos.len()];
        if crate::rmesh::collapse(m, &l, 181.0) == 0 {
            break;
        }
        m.finish();
    }
}

pub struct Joints {
    pub course: f32,
    pub block: f32,
    pub vary: f32,
    pub width: f32,
    pub depth: f32,
    pub uneven: f32,
    pub detail: f32,
    pub base: f32,
    pub around: Option<[f32; 2]>,
    pub seed: u32,
    pub limit: usize,
    pub tint: f32,
}

pub fn joint(p: V3, n: V3, o: &Joints) -> (f32, f32) {
    let wob = noise::fbm(mul(p, 0.8 / o.course), 3, 2.0, 0.5, o.seed + 1) * o.width * 0.8;
    let y = (p[1] - o.base) / o.course;
    let row = y.floor();
    let fy = (y - row).min(1.0 - (y - row)) * o.course;
    if n[1].abs() > 0.8 {
        let (x, z) = (p[0] / o.block, p[2] / o.block);
        let r = x.floor();
        let zz = z + h01(r as i32, 3, 3, o.seed);
        let fx = (x - r).min(1.0 - (x - r)) * o.block;
        let fz = (zz - zz.floor()).min(1.0 - (zz - zz.floor())) * o.block;
        return (fx.min(fz) + wob, h01(r as i32, zz.floor() as i32, 9, o.seed));
    }
    let s = match o.around {
        Some(c) => { let (x, z) = (p[0] - c[0], p[2] - c[1]); let r = fm::sqrtf(x * x + z * z); fm::atan2f(z, x) * r.max(1e-6) }
        None => if n[0].abs() > n[2].abs() { p[2] } else { p[0] },
    };
    let x = s / o.block + h01(row as i32, 5, 5, o.seed);
    let cut = |i: f32| i + (h01(i as i32, row as i32, 11, o.seed) - 0.5) * o.vary;
    let mut i = x.floor();
    if x < cut(i) { i -= 1.0 } else if x >= cut(i + 1.0) { i += 1.0 }
    let fx = (x - cut(i)).min(cut(i + 1.0) - x) * o.block;
    (fx.min(fy) + wob, h01(i as i32, row as i32, 13, o.seed))
}

pub fn joints(m: &mut Sm, o: &Joints) {
    let n0 = |m: &Sm, t: usize| norm(m.face(t));
    for _ in 0..40 {
        let n = m.split(
            &|m, t, a, b| {
                let (pa, pb) = (m.pos[a as usize], m.pos[b as usize]);
                let l = dist(pa, pb);
                l > o.detail * 1.4 && (l > o.course.min(o.block) * 0.7 || [0.25, 0.5, 0.75].iter().any(|k| joint(lerp(pa, pb, *k), n0(m, t), o).0 < o.width + l * 0.3))
            },
            &|_, _| true,
            o.limit,
        );
        let all: Vec<u32> = (0..m.tris.len() as u32).collect();
        m.flips(&all, 8.0);
        if n == 0 {
            break;
        }
    }
    let nrm = m.normals();
    let this = &*m;
    let out: Vec<(V3, f32)> = crate::par::rows(this.pos.len().div_ceil(2048) as u32, &|r| {
        (r as usize * 2048..((r as usize + 1) * 2048).min(this.pos.len())).map(|v| {
            let (p, n, k) = (this.pos[v], nrm[v], 1.0 - this.mask[v]);
            let (d, id) = joint(p, n, o);
            let t = 1.0 - sm(o.width * 0.35, o.width, d);
            let lift = (id - 0.5) * o.uneven * (1.0 - t);
            (madd(p, n, (lift - t * o.depth) * k), t)
        }).collect::<Vec<_>>()
    }).into_iter().flatten().collect();
    for (v, (p, t)) in out.into_iter().enumerate() {
        m.pos[v] = p;
        let k = 1.0 - t * o.tint;
        (0..3).for_each(|i| m.col[v][i] = (m.col[v][i] as f32 * k) as u8);
    }
    tidy(m, o.detail);
}
