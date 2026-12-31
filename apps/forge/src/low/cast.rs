use super::Low;
use super::atlas::{PLOT, Sheet};
use super::lumps::Lump;
use crate::bake::{Texel, raster_with};
use crate::color;
use crate::ray::{Bvh, Hit};
use crate::scene::RScene;
use crate::stage::{Obj, Stage, Tex};
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use std::collections::BTreeMap;

const SPOTS: [V2; 16] = [[-0.125, -0.375], [0.375, -0.125], [0.125, 0.375], [-0.375, 0.125], [-0.4375, -0.1875], [-0.1875, -0.0625], [0.0625, -0.3125], [0.3125, -0.4375], [0.1875, 0.0625], [0.4375, 0.1875], [0.3125, 0.4375], [-0.0625, 0.1875], [-0.1875, 0.4375], [-0.4375, 0.3125], [-0.3125, -0.4375], [0.1875, -0.1875]];

pub struct Job<'a> {
    pub lump: &'a Lump,
    pub low: &'a Low,
    pub uv: &'a [V2],
}

pub struct How {
    pub size: u32,
    pub pad: u32,
    pub rays: u32,
    pub off: f32,
    pub deep: f32,
    pub reach: f32,
    pub texel: f32,
}

pub struct Cast {
    pub base: Tex,
    pub normal: Tex,
    pub data: Tex,
    pub covered: f32,
    pub void: f32,
}

#[derive(Clone, Copy)]
struct Dot {
    base: V3,
    normal: V3,
    data: [f32; 4],
    void: bool,
    high: f32,
    unit: f32,
}

pub fn rnd(a: u32, b: u32) -> f32 {
    let mut x = a.wrapping_mul(0x9E37_79B9) ^ b.wrapping_mul(0x85EB_CA6B) ^ 0x27d4_eb2f;
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    (x ^ (x >> 16)) as f32 / u32::MAX as f32
}

pub fn dome(n: V3, a: f32, b: f32) -> V3 {
    let t = perp(n);
    let (r, f) = (a.sqrt(), b * std::f32::consts::TAU);
    norm(add(add(mul(t, r * f.cos()), mul(cross(n, t), r * f.sin())), mul(n, (1.0 - a).max(0.0).sqrt())))
}

fn tangents(p: [V3; 3], uv: [V2; 3], n: V3) -> (V3, V3) {
    let (d1, d2) = (sub(p[1], p[0]), sub(p[2], p[0]));
    let (u1, u2) = ([uv[1][0] - uv[0][0], uv[1][1] - uv[0][1]], [uv[2][0] - uv[0][0], uv[2][1] - uv[0][1]]);
    let (p2, p1) = (cross(d2, n), cross(n, d1));
    let s = dot(d1, p2).signum();
    (norm_or(mul(add(mul(p2, u1[0]), mul(p1, u2[0])), s), perp(n)), norm_or(mul(add(mul(p2, u1[1]), mul(p1, u2[1])), s), cross(n, perp(n))))
}

struct Bench<'a> {
    how: &'a How,
    shade: &'a Bvh,
    src: RScene,
    low: &'a Mesh,
    ray: &'a [V3],
    uv: &'a [V2],
    out: f32,
    own: usize,
    chart: &'a [u32],
    seats: Vec<Vec<Xf>>,
}

impl Bench<'_> {
    fn look(&self, p: V3, d: V3) -> Option<Hit> {
        let o = madd(p, d, -self.out);
        self.src.bvh.closest(o, d, 0.0, self.out + self.how.deep, &mut |t, _, _, _| { let q = self.src.tri_at(t); dot(cross(sub(q[1], q[0]), sub(q[2], q[0])), d) < 0.0 })
    }

    fn under(&self, h: &Hit, p: V3, d: V3) -> Option<(f32, V3)> {
        if (h.tri as usize) < self.own {
            return None;
        }
        let o = madd(p, d, -self.out);
        let g = self.src.bvh.closest(o, d, 0.0, self.out * 2.0, &mut |t, _, _, _| (t as usize) < self.own && { let q = self.src.tri_at(t); dot(cross(sub(q[1], q[0]), sub(q[2], q[0])), d) < 0.0 })?;
        (g.t > h.t).then(|| (g.t - h.t, self.src.shading_normal(&self.src.surf(&g))))
    }

    fn dot(&self, i: usize, c: Texel) -> Dot {
        let v = self.low.tri(c.tri as usize);
        let (p, n, r, uv) = (v.map(|i| self.low.pos[i]), v.map(|i| self.low.nrm[i]), v.map(|i| self.ray[i]), v.map(|i| self.uv[i]));
        let mix = |q: [V3; 3], u: f32, w: f32| add(add(mul(q[0], 1.0 - u - w), mul(q[1], u)), mul(q[2], w));
        let size = self.how.size as f32;
        let (e1, e2) = ([(uv[1][0] - uv[0][0]) * size, (uv[1][1] - uv[0][1]) * size], [(uv[2][0] - uv[0][0]) * size, (uv[2][1] - uv[0][1]) * size]);
        let det = e1[0] * e2[1] - e1[1] * e2[0];
        let nn = norm_or(mix(n, c.u, c.v), Y);
        let (mut sum, mut base, mut data, mut got, mut first) = ([0f32; 3], [0f32; 3], [0f32; 4], 0f32, None);
        let (mut wire, mut deep, mut high, mut rose) = ([0f32; 2], 0f32, 0f32, 0f32);
        let unit = (len(cross(sub(p[1], p[0]), sub(p[2], p[0]))) / det.abs().max(1e-9)).sqrt();
        let frame = crate::scene::frame(&p, &uv, nn);
        for (j, s) in SPOTS.into_iter().enumerate() {
            if j == 4 && got > 3.5 && len(sum) > 0.99 * got && (high == 0.0 || (high - rose * got).abs() < self.how.off * 0.05) {
                break;
            }
            let s = if j < 4 { s } else { s.map(|v| v * 1.8) };
            let (u, w) = if det.abs() > 1e-9 { (c.u + (s[0] * e2[1] - s[1] * e2[0]) / det, c.v + (s[1] * e1[0] - s[0] * e1[1]) / det) } else { (c.u, c.v) };
            let (u, w) = (u.max(0.0), w.max(0.0));
            let k = (u + w).max(1.0);
            let (u, w) = (u / k, w / k);
            let (at, d) = (mix(p, u, w), mul(norm_or(mix(r, u, w), nn), -1.0));
            let far = |h: &Option<Hit>| h.as_ref().map_or(f32::MAX, |h| (h.t - self.out).abs());
            let mut h = self.look(at, d);
            let mut d = d;
            if far(&h) > self.how.off * 0.4 {
                let straight = mul(norm_or(mix(n, u, w), nn), -1.0);
                let o = self.look(at, straight);
                if far(&o) < far(&h) {
                    (h, d) = (o, straight);
                }
            }
            let Some(h) = h else { continue };
            let f = self.src.surf(&h);
            let mut sn = self.src.shading_normal(&f);
            if let Some((rise, n)) = self.under(&h, at, d) {
                (high, rose, sn) = (high + rise, rise, n);
            }
            if dot(sn, d) > 0.0 {
                sn = madd(sn, d, -1.02 * dot(sn, d));
            }
            let (rough, metal, _) = self.src.sc.rough_metal_coat(&f);
            let col = self.src.base(&f);
            base = add(base, [col[0], col[1], col[2]]);
            sum = add(sum, norm_or(sn, nn));
            (data[0], data[3]) = (data[0] + rough * rough, data[3] + metal);
            if let (Some(a), Some((t, b))) = (self.src.sc.across(&f, sn), frame) {
                let g = dot(a, b).atan2(dot(a, t)) * 2.0;
                wire = [wire[0] + g.cos(), wire[1] + g.sin()];
            }
            got += 1.0;
            deep += h.t - self.out;
            first.get_or_insert((madd(at, d, h.t - self.out), if dot(f.n, d) < 0.0 { f.n } else { mul(d, -1.0) }));
        }
        let depth = deep / got.max(1.0);
        let Some((from, up)) = first else { return Dot { base: [0.012; 3], normal: [0.0, 0.0, 1.0], data: [0.9, 0.0, 0.0, 0.0], void: true, high: 0.0, unit } };
        let k = 1.0 / got;
        let mean = mul(sum, k);
        let long = len(mean).clamp(0.2, 1.0);
        let cave = if depth > self.how.off * 0.3 || long < 0.97 || dot(mean, nn) < 0.92 * long { self.cave(i, from, up) } else { 1.0 };
        let sn = norm_or(lerp(nn, norm_or(mean, nn), 0.35 + cave * 0.65), nn);
        let rough = (data[0] * k + ((1.0 - long) / long * 0.9).min(0.35)).sqrt();
        let rough = rough + (0.95 - rough).max(0.0) * (1.0 - cave);
        let base = mul(base, 0.12 + 0.88 * cave);
        let (t, b) = tangents(p, uv, nn);
        let q = madd(sn, nn, -dot(sn, nn));
        let (tb, dt, db) = (dot(t, b), dot(q, t), dot(q, b));
        let det = (1.0 - tb * tb).max(1e-4);
        let (x, y) = ((dt - db * tb) / det, -(db - dt * tb) / det);
        let far = x.hypot(y).max(1e-9);
        let far = if dot(sn, nn) < 0.05 { 0.97 / far } else { (0.97 / far).min(1.0) };
        let (x, y) = if x.hypot(y) < 0.014 { (0.0, 0.0) } else { (x * far, y * far) };
        let seats = &self.seats[self.chart[c.tri as usize] as usize];
        let lift = self.how.off * if seats.len() > 1 { 0.15 } else { 0.02 };
        let count = |pick: &dyn Fn(usize) -> usize| (0..self.how.rays).filter(|s| {
            let d = dome(up, rnd(i as u32, s * 2), rnd(i as u32, s * 2 + 1));
            let x = &seats[pick(*s as usize)];
            !self.shade.blocked(x.point(madd(from, up, lift)), x.dir(d), 0.0, self.how.reach, &mut |_, _, _, _| true)
        }).count();
        let open = if seats.len() < 5 { (0..seats.len()).map(|k| count(&|_| k)).max().unwrap_or(0) } else { count(&|s| (s + i) % seats.len()) };
        let way = if wire != [0.0; 2] { let a = (wire[1].atan2(wire[0]) * 0.5).rem_euclid(std::f32::consts::PI); a.cos() * 0.5 + 0.5 } else { 1.0 };
        Dot { base: mul(base, k), normal: [x, y, (1.0 - x * x - y * y).max(0.0).sqrt()], data: [rough, way, open as f32 / self.how.rays.max(1) as f32, data[3] * k], void: false, high: high * k, unit }
    }
}

impl Bench<'_> {
    fn cave(&self, i: usize, from: V3, up: V3) -> f32 {
        const RAYS: u32 = 40;
        let reach = self.how.off * 12.0;
        let open = (0..RAYS).filter(|s| {
            let d = dome(up, rnd(i as u32, s * 2 + 501), rnd(i as u32, s * 2 + 502));
            !self.src.bvh.blocked(madd(from, up, self.how.off * 0.02), d, 0.0, reach, &mut |_, _, _, _| true)
        }).count();
        (open as f32 / RAYS as f32 * 1.25).min(1.0)
    }
}

pub fn spread(on: &[bool], n: usize) -> (Vec<u32>, Vec<u16>) {
    let mut from: Vec<u32> = (0..on.len() as u32).map(|i| if on[i as usize] { i } else { u32::MAX }).collect();
    let mut far = vec![0u16; on.len()];
    let mut edge: Vec<u32> = (0..on.len() as u32).filter(|i| on[*i as usize]).collect();
    let mut step = 0u16;
    while !edge.is_empty() {
        step = step.saturating_add(1);
        let mut next = Vec::new();
        for i in edge {
            let (x, y) = (i as usize % n, i as usize / n);
            for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                let (a, b) = ((x as i32 + dx).rem_euclid(n as i32) as usize, (y as i32 + dy).rem_euclid(n as i32) as usize);
                let j = b * n + a;
                if from[j] == u32::MAX {
                    (from[j], far[j]) = (from[i as usize], step);
                    next.push(j as u32);
                }
            }
        }
        edge = next;
    }
    (from, far)
}

fn even(rows: &mut [Option<Dot>], deep: &[u16], n: usize) {
    const R: i32 = 3;
    let rim = |i: usize| rows[i].filter(|d| !d.void && deep[i] < 3);
    let made: Vec<(usize, Dot)> = crate::par::rows(n as u32, &|y| (0..n).filter_map(|x| {
        let i = y as usize * n + x;
        let d = rim(i)?;
        let (mut sum, mut base, mut rough, mut w) = ([0f32; 3], [0f32; 3], 0f32, 0f32);
        for (a, b) in (-R..=R).flat_map(|b| (-R..=R).map(move |a| (a, b))) {
            let (p, q) = (x as i32 + a, y as i32 + b);
            if p < 0 || q < 0 || p >= n as i32 || q >= n as i32 {
                continue;
            }
            let j = q as usize * n + p as usize;
            let Some(o) = rim(j).filter(|_| deep[j] == deep[i]) else { continue };
            let k = (-((a * a + b * b) as f32) / 4.0).exp();
            (sum, base, rough, w) = (madd(sum, o.normal, k), madd(base, o.base, k), rough + o.data[0] * k, w + k);
        }
        let mean = norm_or(sum, d.normal);
        (len(sum) > 0.75 * w && dot(mean, d.normal) < 0.95).then_some((i, Dot { normal: mean, base: mul(base, 1.0 / w), data: [rough / w, d.data[1], d.data[2], d.data[3]], ..d }))
    }).collect::<Vec<_>>()).concat();
    made.into_iter().for_each(|(i, d)| rows[i] = Some(d));
}

fn emboss(rows: &mut [Option<Dot>], n: usize) {
    let made: Vec<(usize, V3)> = crate::par::rows(n as u32, &|y| (0..n).filter_map(|x| {
        let i = y as usize * n + x;
        let d = rows[i].filter(|d| !d.void)?;
        let at = |a: i32, b: i32| {
            let (p, q) = (x as i32 + a, y as i32 + b);
            if p < 0 || q < 0 || p >= n as i32 || q >= n as i32 { d.high } else { rows[q as usize * n + p as usize].filter(|o| !o.void).map_or(d.high, |o| o.high) }
        };
        let s = [-1, 0, 1].map(|b| [-1, 0, 1].map(|a| at(a, b)));
        let g = [(s[0][2] - s[0][0]) + 2.0 * (s[1][2] - s[1][0]) + (s[2][2] - s[2][0]), (s[2][0] - s[0][0]) + 2.0 * (s[2][1] - s[0][1]) + (s[2][2] - s[0][2])].map(|v| v / (8.0 * d.unit.max(1e-9)));
        let l = g[0].hypot(g[1]);
        (l > 0.02).then(|| {
            let k = 1.6 / l.max(1.6);
            let z = d.normal[2].max(0.15);
            (i, norm([d.normal[0] / z - g[0] * k, d.normal[1] / z + g[1] * k, 1.0]))
        })
    }).collect::<Vec<_>>()).concat();
    for (i, v) in made {
        if let Some(d) = rows[i].as_mut() {
            d.normal = v;
        }
    }
}

pub fn cast(st: &Stage, jobs: &[Job], sheet: &Sheet, shade: &[Bvh], how: &How) -> Cast {
    let n = how.size as usize;
    let mut all = Mesh::new();
    let mut from = vec![0usize];
    let mut uv: Vec<V2> = Vec::new();
    for j in jobs {
        all.append(&j.low.mesh, Xf::ID);
        uv.extend_from_slice(j.uv);
        from.push(all.nt());
    }
    let main: Vec<bool> = jobs.iter().enumerate().flat_map(|(k, j)| j.low.chart.iter().map(move |c| j.low.like[*c as usize].0 == *c && !sheet.calm.get(&(k, *c)).copied().unwrap_or(false))).collect();
    let cells = raster_with(&all, &uv, how.size, &|t| main[t]);
    let benches: Vec<Bench> = jobs.iter().map(|j| {
        let mut one = Stage { mats: st.mats.clone(), texs: st.texs.clone(), ..Stage::default() };
        let full = j.lump.full();
        super::kinds::soft(&mut one, &full, how.texel);
        one.objs.insert("x".into(), Obj::new(full));
        let places: Vec<Xf> = j.lump.places();
        let mut seats: Vec<Vec<Xf>> = vec![Vec::new(); j.low.like.len()];
        j.low.like.iter().for_each(|(of, by)| seats[*of as usize].extend(places.iter().map(|x| x.mul(*by))));
        Bench { chart: &j.low.chart, seats, how, shade: &shade[j.lump.apart], src: RScene::build(&one, &["x".to_string()], &BTreeMap::new()), low: &j.low.mesh, ray: &j.low.ray, uv: j.uv, out: how.off * 1.6 + j.lump.rough, own: j.lump.hi.nt() }
    }).collect();
    let mut rows = crate::par::rows(how.size, &|y| {
        (0..n).map(|x| {
            let i = y as usize * n + x;
            let c = cells[i]?;
            let k = from.partition_point(|f| *f <= c.tri as usize) - 1;
            Some(benches[k].dot(i, Texel { tri: c.tri - from[k] as u32, ..c }))
        }).collect::<Vec<_>>()
    }).concat();
    emboss(&mut rows, n);
    for (k, p) in sheet.plots.iter().enumerate() {
        let d = benches[p.item].dot(k, Texel { tri: p.tri as u32, u: 1.0 / 3.0, v: 1.0 / 3.0 });
        let d = Dot { normal: [0.0, 0.0, 1.0], data: [d.data[0], d.data[1], p.ao, d.data[3]], void: false, ..d };
        (0..PLOT * PLOT).for_each(|q| rows[((p.at[1] + q / PLOT) * how.size + p.at[0] + q % PLOT) as usize] = Some(d));
    }
    let (mut base, mut normal, mut data) = (Tex::new(how.size, how.size, true), Tex::new(how.size, how.size, false), Tex::new(how.size, how.size, false));
    let on: Vec<bool> = rows.iter().map(|r| r.is_some()).collect();
    let (_, deep) = spread(&on.iter().map(|x| !x).collect::<Vec<_>>(), n);
    let (core, _) = spread(&(0..n * n).map(|i| on[i] && deep[i] > 2).collect::<Vec<_>>(), n);
    let crisp: Vec<(usize, Dot)> = (0..n * n).filter(|i| on[*i] && deep[*i] < 3).filter_map(|i| {
        let j = core[i] as usize;
        let near = j < n * n && (i % n).abs_diff(j % n).max((i / n).abs_diff(j / n)) < 4;
        let (a, b) = (rows[i]?, rows.get(j).copied().flatten()?);
        (near && !b.void && (a.void || dot(a.normal, b.normal) < 0.5)).then_some((i, Dot { normal: b.normal, base: b.base, data: [b.data[0], b.data[1], if a.void { b.data[2] } else { a.data[2] }, b.data[3]], ..a }))
    }).collect();
    crisp.into_iter().for_each(|(i, d)| rows[i] = Some(d));
    even(&mut rows, &deep, n);
    let to8 = |x: f32| (x.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    let mut ao: Vec<f32> = rows.iter().map(|r| r.map_or(1.0, |d| d.data[2])).collect();
    for step in [1i32, 2] {
        ao = crate::par::rows(how.size, &|y| (0..n).map(|x| {
            let i = y as usize * n + x;
            let Some(d) = rows[i].filter(|d| !d.void) else { return ao[i] };
            let (mut sum, mut w) = (ao[i] * 4.0, 4.0);
            for (a, b, k) in [(-1i32, 0i32, 2.0), (1, 0, 2.0), (0, -1, 2.0), (0, 1, 2.0), (-1, -1, 1.0), (1, 1, 1.0), (-1, 1, 1.0), (1, -1, 1.0)] {
                let (p, q) = (x as i32 + a * step, y as i32 + b * step);
                if p < 0 || q < 0 || p >= n as i32 || q >= n as i32 {
                    continue;
                }
                let j = q as usize * n + p as usize;
                if rows[j].is_some_and(|o| !o.void && dot(o.normal, d.normal) > 0.9) && (ao[j] - ao[i]).abs() < 0.3 {
                    (sum, w) = (sum + ao[j] * k, w + k);
                }
            }
            sum / w
        }).collect::<Vec<_>>()).concat();
    }
    for (i, r) in rows.iter().enumerate() {
        let Some(d) = r else { continue };
        let (x, y) = (i % n, i / n);
        let c = d.base.map(color::to_byte);
        base.put(x as u32, y as u32, [c[0], c[1], c[2], 255]);
        normal.put(x as u32, y as u32, [to8(d.normal[0] * 0.5 + 0.5), to8(d.normal[1] * 0.5 + 0.5), to8(d.normal[2] * 0.5 + 0.5), 255]);
        data.put(x as u32, y as u32, [to8(d.data[0]), to8(d.data[1]), to8(ao[i]), to8(d.data[3])]);
    }
    let count = on.iter().filter(|c| **c).count().max(1);
    let void = rows.iter().flatten().filter(|d| d.void).count() as f32 / count as f32;
    let (from, far) = spread(&on, n);
    for i in (0..n * n).filter(|i| !on[*i] && from[*i] != u32::MAX) {
        let j = from[i] as usize * 4;
        let flat = ((far[i] as f32 / how.pad as f32 - 0.5) / 1.5).clamp(0.0, 1.0);
        for k in 0..4 {
            (base.px[i * 4 + k], data.px[i * 4 + k]) = (base.px[j + k], data.px[j + k]);
            normal.px[i * 4 + k] = (normal.px[j + k] as f32 * (1.0 - flat) + [128.0, 128.0, 255.0, 255.0][k] * flat + 0.5) as u8;
        }
    }
    Cast { base, normal, data, covered: count as f32 / (n * n) as f32, void }
}
