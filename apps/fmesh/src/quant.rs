use crate::split::{Part, Tri, split};
use engine_assets::fmesh::packed::{Chunk, FINE, Packed, RAW, Row, SHORT, Span, WIDE, lay, oct_pack, row};
use engine_assets::scenery::{StaticMesh, VERTEX_BYTES};
use std::collections::HashMap;

pub const STEPS: [i32; 5] = [-14, -12, -10, -8, -6];
const REACH: f32 = 65_535.0;

pub struct Src {
    pub pos: Vec<[f32; 3]>,
    pub nrm: Vec<[f32; 3]>,
    pub uv: Vec<[f32; 2]>,
    pub uv2: Option<Vec<[f32; 2]>>,
    pub color: Vec<[u8; 4]>,
    pub bend: Vec<u16>,
    pub levels: Vec<Vec<Tri>>,
    pub errors: Vec<f32>,
    pub texels: f32,
    pub blend: bool,
    pub made: bool,
    pub scale: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Off {
    pub pos: f32,
    pub texel: f32,
    pub angle: f32,
}

fn f32_at(b: &[u8], at: usize) -> f32 {
    f32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}

impl Src {
    pub fn new(m: &StaticMesh, texels: f32, blend: bool, made: bool, scale: f32) -> Src {
        let (n, b, own) = (m.vertex_count(), m.vertex_bytes(), m.has_uv2());
        let row = |i: usize| &b[i * VERTEX_BYTES..(i + 1) * VERTEX_BYTES];
        let i16_at = |b: &[u8], at: usize| i16::from_le_bytes([b[at], b[at + 1]]);
        let tris = |ix: &[u32]| ix.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect::<Vec<Tri>>();
        let real = |x: f32| if x.is_finite() { x } else { 0.0 };
        let mut levels = vec![tris(m.indices())];
        levels.extend(m.lod_levels().iter().map(|l| tris(&m.all_indices()[l.first as usize..(l.first + l.count) as usize])));
        Src {
            pos: (0..n).map(|i| m.position(i).to_array()).collect(),
            nrm: (0..n).map(|i| std::array::from_fn(|k| i16_at(row(i), 12 + k * 2) as f32 / 32767.0)).collect(),
            uv: (0..n).map(|i| [real(f32_at(row(i), 20)), real(f32_at(row(i), 24))]).collect(),
            uv2: own.then(|| m.uv2_bytes().chunks_exact(8).map(|c| [real(f32_at(c, 0)), real(f32_at(c, 4))]).collect()),
            color: (0..n).map(|i| row(i)[28..32].try_into().unwrap()).collect(),
            bend: (0..n).map(|i| m.extra(i) as u16).collect(),
            errors: std::iter::once(0.0).chain(m.lod_levels().iter().map(|l| l.error)).collect(),
            levels,
            texels,
            blend,
            made,
            scale,
        }
    }

    pub fn slack(&self) -> f32 {
        let base = &self.levels[0];
        let skip = (base.len() / 20_000).max(1);
        let mut edge: Vec<f32> = base.iter().step_by(skip).map(|t| {
            let [a, b] = [t[0], t[1]].map(|i| glam::Vec3::from(self.pos[i as usize]));
            (a - b).length()
        }).filter(|e| *e > 0.0).collect();
        edge.sort_by(f32::total_cmp);
        let mid = edge.get(edge.len() / 2).copied().unwrap_or(0.0);
        (mid * self.scale / 500.0).clamp(0.0005, 0.008) / self.scale.max(1e-6)
    }

    pub fn far(&self) -> f32 {
        self.pos.iter().flatten().fold(0.0, |a, x| a.max(x.abs()))
    }

    pub fn span(&self) -> f32 {
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for p in &self.pos {
            (0..3).for_each(|k| (lo[k], hi[k]) = (lo[k].min(p[k]), hi[k].max(p[k])));
        }
        (0..3).map(|k| hi[k] - lo[k]).fold(0.0, f32::max)
    }
}

fn box_of<const N: usize>(part: &Part, v: &[[f32; N]]) -> [[f32; N]; 2] {
    let (mut lo, mut hi) = ([f32::MAX; N], [f32::MIN; N]);
    for i in part.verts() {
        (0..N).for_each(|k| (lo[k], hi[k]) = (lo[k].min(v[i as usize][k]), hi[k].max(v[i as usize][k])));
    }
    [lo, hi]
}

fn room<const N: usize>(b: [[f32; N]; 2], step: f32) -> bool {
    (0..N).all(|k| (b[1][k] / step).round() - (b[0][k] / step).round() <= REACH)
}

fn finest(b: [[f32; 2]; 2]) -> f32 {
    let wide = (0..2).map(|k| b[1][k] - b[0][k]).fold(0.0, f32::max);
    let mut s = 2f32.powi((wide.max(1e-6) / REACH).log2().ceil() as i32);
    while !room(b, s) {
        s *= 2.0;
    }
    s
}

fn uv_plan(src: &Src, parts: &[Part]) -> Vec<Option<f32>> {
    let (most, least) = (0.25 / src.texels, 2f32.powi((1.0 / (64.0 * src.texels)).log2().floor() as i32));
    let need: Vec<f32> = parts.iter().map(|p| finest(box_of(p, &src.uv)).max(least)).collect();
    let top = need.iter().copied().filter(|s| *s <= most).fold(0.0, f32::max);
    need.iter().map(|s| (*s <= most).then_some(top)).collect()
}

fn chunk(src: &Src, part: &Part, step: Option<f32>, fine: Option<f32>) -> Chunk {
    let kind = match (step, fine) {
        (None, _) => RAW,
        (_, Some(_)) => FINE,
        _ => WIDE,
    };
    let own = src.uv2.is_some();
    let mut grid = [0.0f32; 12];
    grid[8] = own as u8 as f32;
    if let Some(s) = step {
        let lo = box_of(part, &src.pos)[0];
        (0..3).for_each(|k| grid[k] = (lo[k] / s).round());
        grid[3] = s;
    }
    let uv = fine.filter(|_| kind == FINE).map(|s| (s, box_of(part, &src.uv)[0].map(|x| (x / s).round())));
    if let Some((s, o)) = uv {
        grid[4..8].copy_from_slice(&[o[0] * s, o[1] * s, s, s]);
    }
    let pack = |i: usize| -> Row {
        let mut v = [0u8; 32];
        src.pos[i].iter().enumerate().for_each(|(k, x)| v[k * 4..k * 4 + 4].copy_from_slice(&x.to_le_bytes()));
        src.nrm[i].iter().enumerate().for_each(|(k, x)| v[12 + k * 2..14 + k * 2].copy_from_slice(&((x * 32767.0).round() as i16).to_le_bytes()));
        v[18..20].copy_from_slice(&src.bend[i].to_le_bytes());
        src.uv[i].iter().enumerate().for_each(|(k, x)| v[20 + k * 4..24 + k * 4].copy_from_slice(&x.to_le_bytes()));
        v[28..32].copy_from_slice(&src.color[i]);
        let two: Option<Vec<u8>> = src.uv2.as_ref().map(|u| u[i].iter().flat_map(|x| x.to_le_bytes()).collect());
        let mut o = row(&v, two.as_deref());
        if let Some(s) = step {
            (0..3).for_each(|k| o[k * 2..k * 2 + 2].copy_from_slice(&(((src.pos[i][k] / s).round() - grid[k]) as u16).to_le_bytes()));
            o[8..16].fill(0);
            oct_pack(src.nrm[i]).iter().enumerate().for_each(|(k, x)| o[16 + k * 2..18 + k * 2].copy_from_slice(&x.to_le_bytes()));
        }
        if let Some((s, from)) = uv {
            (0..2).for_each(|k| o[24 + k * 2..26 + k * 2].copy_from_slice(&(((src.uv[i][k] / s).round() - from[k]) as u16).to_le_bytes()));
            o[28..32].fill(0);
        }
        o
    };
    let mut seen: HashMap<Row, u32> = HashMap::new();
    let mut verts: Vec<Row> = Vec::new();
    let mut lists: Vec<(Vec<u16>, u32)> = Vec::new();
    for l in part.levels.iter().rev() {
        let flat: Vec<u32> = l.iter().flatten().copied().collect();
        let flat = if src.blend || flat.is_empty() { flat } else { meshopt::optimize_vertex_cache(&flat, src.pos.len()) };
        let mut ix = Vec::with_capacity(flat.len());
        for t in flat.chunks_exact(3) {
            let t: [u32; 3] = std::array::from_fn(|c| {
                let k = pack(t[c] as usize);
                *seen.entry(k).or_insert_with(|| {
                    verts.push(k);
                    verts.len() as u32 - 1
                })
            });
            if t[0] != t[1] && t[1] != t[2] && t[2] != t[0] {
                ix.extend(t.map(|i| i as u16));
            }
        }
        lists.push((ix, verts.len() as u32));
    }
    lists.reverse();
    let n = verts.len();
    let mut out = Chunk { kind, grid, n, vertex: lay(kind, own, &grid, verts.into_iter()), ..Default::default() };
    let mut first = 0;
    for (ix, n) in &lists {
        out.levels.push(Span { first, count: ix.len() as u32, verts: *n });
        first += ix.len() as u32;
        ix.iter().for_each(|i| out.index.extend_from_slice(&i.to_le_bytes()));
    }
    out.index.resize(out.index.len().next_multiple_of(4), 0);
    let (mut lo, mut hi) = (glam::Vec3::MAX, glam::Vec3::MIN);
    (0..n).for_each(|i| (lo, hi) = (lo.min(out.position(i).into()), hi.max(out.position(i).into())));
    let mid = (lo + hi) * 0.5;
    let r = (0..n).map(|i| mid.distance(out.position(i).into())).fold(0.0, f32::max);
    out.ball = [mid.x, mid.y, mid.z, r];
    out
}

pub fn parts(src: &Src, step: Option<f32>) -> Option<Vec<Part>> {
    let fits = |p: &Part| p.verts().len() <= SHORT && step.is_none_or(|s| room(box_of(p, &src.pos), s));
    split(Part { levels: src.levels.clone() }, &src.pos, 4 + src.pos.len() / 4000, &fits)
}

pub fn build(src: &Src, step: Option<f32>, parts: &[Part]) -> Packed {
    let plan = uv_plan(src, parts);
    let chunks: Vec<Chunk> = parts.iter().zip(plan).map(|(p, fine)| chunk(src, p, step, fine)).filter(|c| c.n > 0).collect();
    let (mut lo, mut hi) = (glam::Vec3::MAX, glam::Vec3::MIN);
    let mut spread = [0f64; 2];
    for c in &chunks {
        (0..c.n).for_each(|i| (lo, hi) = (lo.min(c.position(i).into()), hi.max(c.position(i).into())));
        let ix: Vec<usize> = c.corners(0).map(usize::from).collect();
        for t in ix.chunks_exact(3) {
            let [a, b, d] = [t[0], t[1], t[2]].map(|i| glam::Vec3::from(c.position(i)));
            let [u, v, w] = [t[0], t[1], t[2]].map(|i| glam::Vec2::from(c.uv(i)));
            spread[0] += (v - u).perp_dot(w - u).abs() as f64;
            spread[1] += (b - a).cross(d - a).length() as f64;
        }
    }
    Packed { chunks, errors: src.errors.clone(), own_uv2: src.uv2.is_some(), made: src.made, bounds: (lo.to_array(), hi.to_array()), spread }
}

pub fn off(src: &Src, step: Option<f32>, m: &Packed) -> Off {
    let mut out = Off::default();
    if let Some(s) = step {
        for p in &src.pos {
            let d: [f32; 3] = std::array::from_fn(|k| (p[k] / s).round() * s - p[k]);
            out.pos = out.pos.max((d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt());
        }
        for n in src.nrm.iter().step_by(1 + src.nrm.len() / 100_000) {
            let (a, b) = (glam::Vec3::from(*n).normalize_or_zero(), glam::Vec3::from(engine_assets::fmesh::packed::oct_open(oct_pack(*n))));
            out.angle = out.angle.max(a.cross(b).length().asin().to_degrees());
        }
    }
    for c in m.chunks.iter().filter(|c| c.kind == FINE) {
        out.texel = out.texel.max(0.5 * c.grid[6] * src.texels * std::f32::consts::SQRT_2);
    }
    out
}
