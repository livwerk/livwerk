use crate::crowd_ban::Ban;
use crate::crowd_land::Field;
use crate::grow::rnd;
use engine_core_mesh::v::*;
use std::collections::HashMap;

pub struct Kind {
    pub part: f32,
    pub lo: V3,
    pub hi: V3,
    pub foot: f32,
}

pub struct Put {
    pub kind: usize,
    pub xf: Xf,
}

pub enum Turn {
    Any,
    Step(f32),
    Span(f32, f32),
    None,
}

pub struct How {
    pub count: Option<usize>,
    pub seed: u32,
    pub gap: Option<[f32; 2]>,
    pub size: [f32; 2],
    pub turn: Turn,
    pub lean: f32,
    pub sink: f32,
    pub follow: f32,
    pub clear: f32,
    pub clump: f32,
    pub loose: f32,
    pub skip: f32,
}

pub struct Land {
    pub tris: Vec<[V3; 3]>,
    pub slope: [f32; 2],
    pub height: [f32; 2],
    pub face: Option<V3>,
    pub edge: Vec<V2>,
}

pub struct Map {
    pub w: usize,
    pub h: usize,
    pub v: Vec<f32>,
    pub lo: V2,
    pub hi: V2,
}

#[derive(Default)]
pub struct Told {
    pub area: f64,
    pub open: f64,
    pub shut: usize,
    pub tight: usize,
}

const FILL: usize = 200_000;

impl Map {
    fn at(&self, p: V2) -> f32 {
        let q = [0, 1].map(|k| ((p[k] - self.lo[k]) / (self.hi[k] - self.lo[k]).max(1e-6)).clamp(0.0, 1.0));
        let (x, y) = (q[0] * (self.w - 1) as f32, q[1] * (self.h - 1) as f32);
        let (i, j) = (x as usize, y as usize);
        let g = |a: usize, b: usize| self.v[b.min(self.h - 1) * self.w + a.min(self.w - 1)];
        let (u, v) = (x - i as f32, y - j as f32);
        (g(i, j) * (1.0 - u) + g(i + 1, j) * u) * (1.0 - v) + (g(i, j + 1) * (1.0 - u) + g(i + 1, j + 1) * u) * v
    }
}

fn within(edge: &[V2], p: V2) -> bool {
    let mut on = edge.is_empty();
    for i in 0..edge.len() {
        let (a, b) = (edge[i], edge[(i + 1) % edge.len()]);
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
            on = !on;
        }
    }
    on
}

impl How {
    fn mix(&self, r: f32) -> f32 {
        self.size[0] + (self.size[1] - self.size[0]) * r
    }

    fn yaw(&self, r: f32) -> f32 {
        match self.turn {
            Turn::Any => r * 360.0,
            Turn::Step(d) => (r * (360.0 / d.max(1e-3)).round().max(1.0)).floor() * d,
            Turn::Span(a, b) => a + (b - a) * r,
            Turn::None => 0.0,
        }
    }

    fn stand(&self, p: V3, up: V3, ahead: V3, size: f32, r: [f32; 3]) -> Xf {
        let z = norm_or(sub(ahead, mul(up, dot(ahead, up))), perp(up));
        let base = Xf { x: cross(up, z), y: up, z, t: madd(p, up, -self.sink) };
        let tip = Xf::rotate(rotate(X, Y, r[1] * 360.0), self.lean * r[2]);
        base.mul(tip).mul(Xf::rotate(Y, self.yaw(r[0]))).mul(Xf::scale([size; 3]))
    }
}

pub fn choose(kinds: &[Kind], r: f32) -> usize {
    let all: f32 = kinds.iter().map(|k| k.part).sum();
    let mut left = r * all;
    kinds.iter().position(|k| { left -= k.part; left < 0.0 }).unwrap_or(kinds.len() - 1)
}

pub fn cover(kinds: &[Kind], how: &How, land: &Land, ban: &Ban, map: Option<&Map>) -> (Vec<Put>, Told) {
    let limit = [land.slope[0], land.slope[1]].map(|d| engine_core_base::fm::cosf(d.to_radians()));
    let ok: Vec<([V3; 3], V3)> = land.tris.iter().filter_map(|t| {
        let n = norm_or(cross(sub(t[1], t[0]), sub(t[2], t[0])), Y);
        let fine = match land.face {
            Some(f) => dot(n, f) > 0.7,
            None => n[1] <= limit[0] + 1e-4 && n[1] >= limit[1] - 1e-4,
        };
        fine.then_some((*t, n))
    }).collect();
    let mut out = Vec::new();
    let Some(field) = Field::new(ok, land.face) else { return (out, Told::default()) };
    let area = field.area;
    let mut told = Told { area, ..Told::default() };
    let reach = how.gap.map_or_else(|| kinds.iter().map(|k| k.foot).fold(0.01, f32::max) * how.size[1] * 2.0, |g| g[1].max(1e-3));
    let key = |p: V3| [0, 1, 2].map(|k| engine_core_base::fm::floorf(p[k] / reach) as i32);
    let mut grid: HashMap<[i32; 3], Vec<(V3, f32)>> = HashMap::new();
    let want = how.count.unwrap_or(FILL).min(FILL);
    let tries = if how.count.is_some() { want.saturating_mul(60).max(2000) } else { ((area / (reach * reach) as f64 * 40.0) as usize).clamp(2000, FILL * 30) } * field.waste().round() as usize;
    let (mut tried, mut open) = (0usize, 0usize);
    for i in 0..tries as u32 {
        if out.len() >= want {
            break;
        }
        let r = |k: u32| rnd(how.seed, i.wrapping_mul(12) + k);
        let Some((p, n)) = field.pick([r(0), r(1), r(2), r(11)]) else { continue };
        tried += 1;
        let flat = [p[0], p[2]];
        let kind = choose(kinds, r(3));
        let size = how.mix(r(4));
        let foot = kinds[kind].foot * size;
        if p[1] < land.height[0] || p[1] > land.height[1] || !within(&land.edge, flat) || ban.room(flat) < how.clear + foot {
            told.shut += 1;
            continue;
        }
        if map.is_some_and(|m| r(5) >= m.at(flat)) {
            continue;
        }
        if how.clump > 0.0 {
            let v = engine_core_mesh::noise::fbm(mul(p, 1.0 / how.clump), 3, 2.0, 0.5, how.seed ^ 0x77);
            if r(6) >= ((v + 0.12) * 3.2).clamp(0.02, 1.0) {
                continue;
            }
        }
        open += 1;
        let own = how.gap.map_or(foot, |g| (g[0] + (g[1] - g[0]) * r(7)) * 0.5);
        let k = key(p);
        let near = (-1..=1).any(|x| (-1..=1).any(|y| (-1..=1).any(|z| grid.get(&[k[0] + x, k[1] + y, k[2] + z]).is_some_and(|l| l.iter().any(|q| dist(q.0, p) < q.1 + own)))));
        if near {
            told.tight += 1;
            continue;
        }
        grid.entry(k).or_default().push((p, own));
        let (up, ahead) = match land.face {
            Some(_) => (n, Y),
            None => (norm(lerp(Y, n, how.follow)), Z),
        };
        let xf = if land.face.is_some() { wall(how, &kinds[kind], p, n, size, r(8)) } else { how.stand(p, up, ahead, size, [r(8), r(9), r(10)]) };
        out.push(Put { kind, xf });
    }
    told.open = area * open as f64 / tried.max(1) as f64;
    (out, told)
}

fn wall(how: &How, k: &Kind, p: V3, n: V3, size: f32, r: f32) -> Xf {
    let up = norm_or(sub(Y, mul(n, n[1])), perp(n));
    let base = Xf { x: cross(up, n), y: up, z: n, t: madd(p, n, -how.sink) };
    let own = [(k.lo[0] + k.hi[0]) * 0.5, (k.lo[1] + k.hi[1]) * 0.5, k.lo[2]];
    let spin = match how.turn { Turn::Any | Turn::None => 0.0, _ => how.yaw(r) };
    base.mul(Xf::rotate(Z, spin)).mul(Xf::scale([size; 3])).mul(Xf::translate(mul(own, -1.0)))
}

pub struct Way {
    pub path: Vec<V3>,
    pub sides: Vec<f32>,
}

pub fn along(kinds: &[Kind], how: &How, way: &Way, ban: &Ban, drop: &dyn Fn(V3) -> Option<(V3, V3)>) -> Vec<Put> {
    let mut cum = vec![0f32];
    way.path.windows(2).for_each(|s| cum.push(cum[cum.len() - 1] + dist(s[0], s[1])));
    let all = cum[cum.len() - 1];
    let at = |s: f32| {
        let s = s.clamp(0.0, all);
        let i = cum.partition_point(|c| *c < s).clamp(1, cum.len() - 1);
        lerp(way.path[i - 1], way.path[i], (s - cum[i - 1]) / (cum[i] - cum[i - 1]).max(1e-9))
    };
    let mut out = Vec::new();
    let each = how.count.map(|n| n.div_ceil(way.sides.len().max(1)));
    for (si, side) in way.sides.iter().enumerate() {
        let mut s = 0f32;
        for i in 0..FILL as u32 {
            let r = |k: u32| rnd(how.seed.wrapping_add(si as u32 * 7919), i.wrapping_mul(12) + k);
            let kind = choose(kinds, r(3));
            let (k, size) = (&kinds[kind], how.mix(r(4)));
            let wide = (k.hi[0] - k.lo[0]) * size;
            let gap = how.gap.map_or(0.0, |g| g[0] + (g[1] - g[0]) * r(7));
            let from = match each {
                Some(n) if i as usize >= n => break,
                Some(1) => all * 0.5 - wide * 0.5,
                Some(n) => (all - wide).max(0.0) * i as f32 / (n - 1) as f32,
                None if s + wide > all + wide * 0.02 + 1e-4 => break,
                None => s,
            };
            s = from + wide + gap.max(1e-4);
            if wide + gap < 1e-4 || rnd(how.seed, i ^ 0x5151_0000) < how.skip {
                if wide + gap < 1e-4 {
                    break;
                }
                continue;
            }
            let (a, b) = (at(from), at(from + wide));
            let mid = mul(add(a, b), 0.5);
            let ahead = norm_or([b[0] - a[0], 0.0, b[2] - a[2]], X);
            let out_dir = [ahead[2], 0.0, -ahead[0]];
            let mut p = madd(mid, out_dir, *side);
            p = add(p, [how.loose * (r(5) * 2.0 - 1.0), 0.0, how.loose * (r(6) * 2.0 - 1.0)]);
            let n = match drop(p) {
                Some((q, n)) => { p = q; n }
                None => Y,
            };
            if ban.room([p[0], p[2]]) < how.clear {
                continue;
            }
            let up = norm(lerp(Y, n, how.follow));
            let front = mul(out_dir, if *side > 0.0 { -1.0 } else { 1.0 });
            let own = Xf::translate([-(k.lo[0] + k.hi[0]) * 0.5, 0.0, 0.0]);
            out.push(Put { kind, xf: how.stand(p, up, front, size, [r(8), r(9), r(10)]).mul(own) });
        }
    }
    out
}

pub struct Grid {
    pub at: V3,
    pub right: V3,
    pub up: V3,
    pub n: V3,
    pub size: V2,
    pub cols: Option<usize>,
    pub rows: Option<usize>,
    pub stagger: f32,
}

pub fn grid(kinds: &[Kind], how: &How, g: &Grid) -> Vec<Put> {
    let flat = g.n[1] > 0.7;
    let most = |k: usize| kinds.iter().map(|x| x.hi[k] - x.lo[k]).fold(0.0, f32::max) * how.size[1];
    let gap = how.gap.map_or([0.0; 2], |g| g);
    let cell = [most(0), most(if flat { 2 } else { 1 })];
    let fit = |k: usize, n: Option<usize>| n.unwrap_or_else(|| (((g.size[k] + gap[k]) / (cell[k] + gap[k]).max(1e-4) + 1e-3).floor() as usize).clamp(1, 4096));
    let n = [fit(0, g.cols), fit(1, g.rows)];
    let step: [f32; 2] = [0, 1].map(|k| if [g.cols, g.rows][k].is_some() && how.gap.is_none() { g.size[k] / n[k] as f32 } else { cell[k] + gap[k] });
    let mut out = Vec::new();
    for row in 0..n[1] {
        let push = if row % 2 == 1 { g.stagger } else { 0.0 };
        for col in 0..n[0] {
            let i = (row * 4096 + col) as u32;
            let r = |k: u32| rnd(how.seed, i.wrapping_mul(12) + k);
            if r(0) < how.skip {
                continue;
            }
            let (kind, size) = (choose(kinds, r(3)), how.mix(r(4)));
            let k = &kinds[kind];
            let jig = [5, 6].map(|j| how.loose * (r(j) * 2.0 - 1.0));
            let u = (col as f32 + push - (n[0] - 1) as f32 * 0.5) * step[0] + jig[0];
            let v = (row as f32 - (n[1] - 1) as f32 * 0.5) * step[1] + jig[1];
            let p = madd(madd(g.at, g.right, u), g.up, v);
            let xf = if flat {
                let own = [-(k.lo[0] + k.hi[0]) * 0.5, -k.lo[1], -(k.lo[2] + k.hi[2]) * 0.5];
                how.stand(p, g.n, mul(g.up, -1.0), size, [r(8), r(9), r(10)]).mul(Xf::translate(own))
            } else {
                wall(how, k, p, g.n, size, r(8))
            };
            out.push(Put { kind, xf });
        }
    }
    out
}
