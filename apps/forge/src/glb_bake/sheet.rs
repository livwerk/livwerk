use super::skin::{Field, Spot, Ware};
use crate::bake::{Texel, dilate, raster_with};
use crate::color::to_byte;
use crate::scene::{frame, sample};
use crate::stage::{Mat, Stage, Tex};
use engine_core_base::fm;
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use std::sync::Arc;

const PAD: u32 = 4;
const FILL: f32 = 0.62;

pub struct Sheet {
    pub uvs: Vec<Vec<[V2; 3]>>,
    pub base: Arc<Tex>,
    pub normal: Option<Arc<Tex>>,
    pub data: Option<Arc<Tex>>,
    pub emit: Option<(Arc<Tex>, f32)>,
    pub dense: f32,
}

pub struct Ask<'a> {
    pub mat: &'a Mat,
    pub dense: f32,
    pub most: u32,
    pub fixed: bool,
}

struct Ink<'a> {
    mat: &'a Mat,
    ware: Option<Ware>,
    layers: Vec<engine_core_trace::Layer>,
    maps: [Option<&'a Tex>; 4],
    rough: f32,
    rough_map: f32,
    metal: f32,
    normal: f32,
    emit: V3,
    rain: bool,
    way: bool,
}

#[derive(Clone, Copy)]
struct Px {
    base: [u8; 4],
    data: [u8; 4],
    lean: V2,
    high: f32,
    wide: V2,
}

fn byte(x: f32) -> u8 {
    (x.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

impl<'a> Ink<'a> {
    fn of(st: &'a Stage, mat: &'a Mat) -> Ink<'a> {
        let on = mat.params.get("stock.on").map_or(0, |v| v[0] as u8);
        let rain = on == 2;
        let map = |t: &Option<String>| t.as_ref().and_then(|t| st.texs.get(t)).map(|t| t.as_ref());
        Ink {
            mat,
            ware: (on > 2).then(|| Ware::of(mat)),
            layers: mat.layers(),
            maps: [map(&mat.base_tex), map(&mat.normal_tex), map(&mat.data_tex), map(&mat.emit_tex)],
            rough: mat.num("surf.rough"),
            rough_map: mat.num("surf.rough_map"),
            metal: mat.num("surf.metal"),
            normal: mat.num("surf.normal"),
            emit: if rain { [0.0; 3] } else { mat.rgb("surf.emit_rgb") },
            rain,
            way: mat.num("surf.aniso") > 0.0,
        }
    }

    fn lit(&self) -> bool {
        self.emit != [0.0; 3] || self.layers.iter().any(|l| l.emit > 0.0)
    }

    fn coded(&self) -> bool {
        self.ware.is_some() || self.rain || self.maps[2].is_some() || self.layers.iter().any(|l| l.rough >= 0.0 || l.metal >= 0.0)
    }

    fn bumpy(&self) -> bool {
        self.ware.is_some() || self.maps[1].is_some()
    }
}

struct Face {
    p: [V3; 3],
    n: [V3; 3],
    old: [V2; 3],
    two: Option<[V2; 3]>,
    was: Option<(V3, V3)>,
    now: Option<(V3, V3)>,
    wide: V2,
}

fn faces(m: &Mesh, new: &[[V2; 3]], size: u32) -> Vec<Face> {
    (0..m.nt()).map(|t| {
        let tri = m.tri(t);
        let (p, n, old) = (tri.map(|i| m.pos[i]), tri.map(|i| m.nrm[i]), tri.map(|i| m.uv[i]));
        let flat = norm_or(m.face_normal(t), Y);
        let uv = new[t];
        let det = (uv[1][0] - uv[0][0]) * (uv[2][1] - uv[0][1]) - (uv[2][0] - uv[0][0]) * (uv[1][1] - uv[0][1]);
        let side = if det.abs() > 1e-20 { fm::sqrtf(len(m.face_normal(t)) / det.abs()) / size as f32 } else { 1.0 };
        Face { p, n, old, two: (!m.uv2.is_empty()).then(|| tri.map(|i| m.uv2[i])), was: frame(&p, &old, flat), now: frame(&p, &uv, flat), wide: [side; 2] }
    }).collect()
}

fn blend<const N: usize>(v: &[[f32; N]; 3], w: [f32; 3]) -> [f32; N] {
    core::array::from_fn(|k| v[0][k] * w[0] + v[1][k] * w[1] + v[2][k] * w[2])
}

fn shade(ink: &Ink, f: &Face, c: Texel) -> (Px, V3) {
    let w = [1.0 - c.u - c.v, c.u, c.v];
    let (p, uv) = (blend(&f.p, w), blend(&f.old, w));
    let n = norm_or(blend(&f.n, w), Y);
    let read = |k: usize| ink.maps[k].map(|t| sample(t, uv));
    let tone = read(0).unwrap_or([1.0; 4]);
    let mut base: [f32; 4] = core::array::from_fn(|k| tone[k] * ink.mat.base[k]);
    let data = read(2);
    let (mut rough, mut metal) = data.map_or((ink.rough, ink.metal), |d| (ink.rough + (d[0] - ink.rough) * ink.rough_map, ink.metal * d[3]));
    let (mut coat, cave) = data.map_or((0.5, 1.0), |d| (d[1], d[2]));
    let mut glow = read(3).filter(|_| !ink.rain).map_or(ink.emit, |e| [0, 1, 2].map(|k| ink.emit[k] * e[k]));
    let mut bent = match (read(1), f.was) {
        (Some(t), Some(fr)) => engine_core_trace::surf::bump(n, fr, t, ink.normal),
        _ => n,
    };
    let mut high = 0.0;
    if let Some(ware) = &ink.ware {
        let s = ware.at(Field(0.0), &Spot { p, n, uv, px: f.wide[0].max(f.wide[1]) });
        (base[0], base[1], base[2], rough, metal, high) = (s.base[0], s.base[1], s.base[2], s.rough, s.metal, s.high);
        if let (Some((across, _)), Some((t, b))) = (f.was, f.now) {
            bent = norm_or(madd(bent, across, s.lean), n);
            if ink.way {
                let l = fm::sqrtf(dot(across, t).powi(2) + dot(across, b).powi(2)).max(1e-6);
                coat = dot(across, t) / l * if dot(across, b) < 0.0 { -0.5 } else { 0.5 } + 0.5;
            }
        }
    }
    if let (true, Some(two), Some(t)) = (ink.rain, &f.two, ink.maps[3]) {
        let w = sample(t, blend(two, w));
        for k in 0..3 {
            base[k] *= (1.0 + ([0.46, 0.44, 0.41][k] - 1.0) * w[0]) * (1.0 + ([0.62, 0.55, 0.42][k] - 1.0) * w[1]);
            base[k] += ([0.5, 0.49, 0.46][k] - base[k]) * w[2] * 0.4;
        }
        rough += (0.95 - rough) * 0.5 * w[0].max(w[1]);
    }
    for l in &ink.layers {
        let (k, full) = { let k = l.at_n(p, n); (k * l.mix, k) };
        (0..3).for_each(|i| base[i] += (l.color[i] - base[i]) * k);
        rough += if l.rough >= 0.0 { (l.rough - rough) * k } else { 0.0 };
        metal += if l.metal >= 0.0 { (l.metal - metal) * k } else { 0.0 };
        glow = madd(glow, l.color, full * l.emit);
    }
    let lean = f.now.map_or([0.0; 2], |(t, b)| {
        let up = mul(b, -1.0);
        let deep = dot(bent, n).max(0.05);
        let d = madd(bent, n, -dot(bent, n));
        let (x, y, k) = (dot(d, t), dot(d, up), dot(t, up));
        let det = (1.0 - k * k).max(1e-3);
        [(x - y * k) / det / deep, (y - x * k) / det / deep]
    });
    let solid = ink.mat.alpha == crate::stage::Alpha::Opaque;
    (Px { base: [to_byte(base[0]), to_byte(base[1]), to_byte(base[2]), if solid { 255 } else { byte(base[3]) }], data: [byte(rough), byte(coat), byte(cave), byte(metal)], lean, high, wide: f.wide }, glow)
}

struct Square {
    at: [usize; 2],
    side: usize,
    maps: [Tex; 3],
    glow: Vec<V3>,
}

fn square(ink: &Ink, m: &Mesh, new: &[[V2; 3]], side: u32) -> Square {
    let n = side as usize;
    let mut flat = Mesh { pos: vec![[0.0; 3]; m.nt() * 3], ..Mesh::new() };
    (flat.idx, flat.tri_mat) = ((0..m.nt() as u32 * 3).collect(), vec![0; m.nt()]);
    let cells = raster_with(&flat, &new.concat(), side, &|_| true);
    let face = faces(m, new, side);
    let lit = ink.lit();
    let rows = crate::par::rows(side, &|y| (0..n).map(|x| cells[y as usize * n + x].map(|c| {
        let (px, glow) = shade(ink, &face[c.tri as usize], c);
        (px, if lit { glow } else { [0.0; 3] })
    })).collect::<Vec<_>>());
    let cov: Vec<bool> = cells.iter().map(Option::is_some).collect();
    let high = |x: usize, y: usize| rows.get(y).and_then(|r| r.get(x)).and_then(|p| p.as_ref()).map(|p| p.0.high);
    let slope = |here: f32, a: Option<f32>, b: Option<f32>| (a.unwrap_or(here) - b.unwrap_or(here)) / (a.is_some() as u8 + b.is_some() as u8).max(1) as f32;
    let mut maps = [Tex::new(side, side, true), Tex::new(side, side, false), Tex::new(side, side, false)];
    let mut glow = if lit { vec![[0.0; 3]; n * n] } else { Vec::new() };
    let (mut sum, mut many) = ([[0u64; 4]; 2], 0u64);
    for (y, r) in rows.iter().enumerate() {
        for (x, p) in r.iter().enumerate() {
            let Some((p, g)) = p else { continue };
            let (i, h) = (y * n + x, p.high);
            let e = norm([p.lean[0] - slope(h, high(x + 1, y), x.checked_sub(1).and_then(|x| high(x, y))) / p.wide[0], p.lean[1] + slope(h, high(x, y + 1), y.checked_sub(1).and_then(|y| high(x, y))) / p.wide[1], 1.0]);
            for (t, c) in maps.iter_mut().zip([p.base, [byte(e[0] * 0.5 + 0.5), byte(e[1] * 0.5 + 0.5), byte(e[2] * 0.5 + 0.5), 255], p.data]) {
                t.px[i * 4..i * 4 + 4].copy_from_slice(&c);
            }
            (0..4).for_each(|k| { sum[0][k] += p.base[k] as u64; sum[1][k] += p.data[k] as u64 });
            many += 1;
            if lit {
                glow[i] = *g;
            }
        }
    }
    let mean = sum.map(|s| s.map(|x| (x / many.max(1)) as u8));
    for (t, c) in maps.iter_mut().zip([mean[0], [128, 128, 255, 255], mean[1]]) {
        let mut own = cov.clone();
        dilate(t, &mut own, PAD);
        own.iter().enumerate().filter(|x| !*x.1).for_each(|(i, _)| t.px[i * 4..i * 4 + 4].copy_from_slice(&c));
    }
    Square { at: [0; 2], side: n, maps, glow }
}

fn layout(areas: &[f32], ask: &Ask) -> ([usize; 2], Vec<[usize; 2]>, Vec<usize>, f32) {
    let all: f32 = areas.iter().sum();
    if areas.len() == 1 {
        let side = if ask.fixed { ask.most as usize } else { (fm::sqrtf(all / FILL) * ask.dense) as usize };
        let side = side.clamp(64, ask.most as usize).next_multiple_of(if side > 256 { 128 } else { 64 }).min(ask.most as usize);
        return ([side; 2], vec![[0; 2]], vec![side], side as f32 * fm::sqrtf(FILL / all.max(1e-12)));
    }
    let mut dense = ask.dense.min(ask.most as f32 * fm::sqrtf(0.9 * FILL / all.max(1e-12)));
    loop {
        let sides: Vec<usize> = areas.iter().map(|a| ((fm::sqrtf(a / FILL) * dense) as usize).max(16).next_multiple_of(4)).collect();
        match crate::stock_slab::shelve(&sides.iter().map(|s| [*s; 2]).collect::<Vec<_>>(), ask.most as usize) {
            Some((size, at)) => return (size, at, sides, dense),
            None if sides.iter().all(|s| *s == 16) => return ([16 * areas.len().next_power_of_two().min(512), 16 * areas.len().div_ceil(512)], (0..areas.len()).map(|i| [i % 512 * 16, i / 512 * 16]).collect(), sides, dense),
            None => dense *= 0.88,
        }
    }
}

pub fn paint(st: &Stage, groups: &[Mesh], ask: &Ask) -> Sheet {
    let ink = Ink::of(st, ask.mat);
    let areas: Vec<f32> = groups.iter().map(|m| (m.area() as f32).max(1e-10)).collect();
    let (size, at, sides, dense) = layout(&areas, ask);
    let mut whole = [Tex::new(size[0] as u32, size[1] as u32, true), Tex::new(size[0] as u32, size[1] as u32, false), Tex::new(size[0] as u32, size[1] as u32, false)];
    for (t, c) in whole.iter_mut().zip([[128, 128, 128, 255], [128, 128, 255, 255], [128, 128, 255, 0]]) {
        t.px.chunks_exact_mut(4).for_each(|p| p.copy_from_slice(&c));
    }
    let mut glow = if ink.lit() { vec![[0f32; 3]; size[0] * size[1]] } else { Vec::new() };
    let mut uvs = Vec::with_capacity(groups.len());
    for (i, m) in groups.iter().enumerate() {
        let side = sides[i] as u32;
        let (orig, corner) = crate::fastuv::corners(m, false, side, PAD.min(side / 16), 66.0);
        let mut own = vec![[[0.5; 2]; 3]; m.nt()];
        orig.iter().zip(corner).for_each(|(t, c)| own[*t as usize] = c);
        let s = Square { at: at[i], ..square(&ink, m, &own, side) };
        for y in 0..s.side {
            let to = ((s.at[1] + y) * size[0] + s.at[0]) * 4;
            for (w, t) in whole.iter_mut().zip(&s.maps) {
                w.px[to..to + s.side * 4].copy_from_slice(&t.px[y * s.side * 4..(y + 1) * s.side * 4]);
            }
            if !glow.is_empty() {
                glow[to / 4..to / 4 + s.side].copy_from_slice(&s.glow[y * s.side..(y + 1) * s.side]);
            }
        }
        uvs.push(own.iter().map(|c| c.map(|p| [(p[0] * s.side as f32 + s.at[0] as f32) / size[0] as f32, (p[1] * s.side as f32 + s.at[1] as f32) / size[1] as f32])).collect());
    }
    let peak = glow.iter().flatten().copied().fold(0f32, f32::max);
    let emit = (peak > 0.0).then(|| {
        let mut t = Tex::new(size[0] as u32, size[1] as u32, true);
        t.px = glow.iter().flat_map(|g| [to_byte(g[0] / peak), to_byte(g[1] / peak), to_byte(g[2] / peak), 255]).collect();
        (Arc::new(t), peak)
    });
    let [base, normal, data] = whole.map(Arc::new);
    Sheet { uvs, base, normal: ink.bumpy().then_some(normal), data: ink.coded().then_some(data), emit, dense }
}

pub fn tile(mat: &Mat, side: u32, wide: f32) -> [Arc<Tex>; 3] {
    let (ware, n) = (Ware::of(mat), side as usize);
    let step = wide / side as f32;
    let rows = crate::par::rows(side, &|y| (0..n).map(|x| {
        let uv = [(x as f32 + 0.5) * step, (y as f32 + 0.5) * step];
        ware.at(Field(wide), &Spot { p: [uv[0], uv[1], 0.0], n: Y, uv, px: step })
    }).collect::<Vec<_>>());
    let mut maps = [Tex::new(side, side, true), Tex::new(side, side, false), Tex::new(side, side, false)];
    for y in 0..n {
        for x in 0..n {
            let s = &rows[y][x];
            let high = |x: usize, y: usize| rows[y % n][x % n].high;
            let e = norm([s.lean - (high(x + 1, y) - high(x + n - 1, y)) / (2.0 * step), (high(x, y + 1) - high(x, y + n - 1)) / (2.0 * step), 1.0]);
            for (t, c) in maps.iter_mut().zip([[to_byte(s.base[0]), to_byte(s.base[1]), to_byte(s.base[2]), 255], [byte(e[0] * 0.5 + 0.5), byte(e[1] * 0.5 + 0.5), byte(e[2] * 0.5 + 0.5), 255], [byte(s.rough), 128, 255, byte(s.metal)]]) {
                t.put(x as u32, y as u32, c);
            }
        }
    }
    maps.map(Arc::new)
}
