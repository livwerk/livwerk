use glam::Vec3;

pub const RAW: u8 = 0;
pub const FINE: u8 = 1;
pub const WIDE: u8 = 2;
pub const HEAD: usize = 64;
pub const SHORT: usize = 65_536;
pub const PARTS: [usize; 6] = [8, 8, 8, 4, 4, 8];
pub const ROW: usize = 40;

pub type Row = [u8; ROW];

pub fn sizes(kind: u8, own_uv2: bool) -> [usize; 6] {
    let on = [true, kind == RAW, true, true, kind != FINE, own_uv2];
    std::array::from_fn(|k| if on[k] { PARTS[k] } else { 0 })
}

pub fn offsets(kind: u8, n: usize, own_uv2: bool) -> [usize; 7] {
    let mut out = [HEAD; 7];
    for (k, w) in sizes(kind, own_uv2).into_iter().enumerate() {
        out[k + 1] = out[k] + n * w;
    }
    out
}

pub fn row(v: &[u8], uv2: Option<&[u8]>) -> Row {
    let mut o = [0u8; ROW];
    for k in 0..3 {
        o[k * 2..k * 2 + 2].copy_from_slice(&v[k * 4 + 2..k * 4 + 4]);
        o[8 + k * 2..10 + k * 2].copy_from_slice(&v[k * 4..k * 4 + 2]);
    }
    o[6..8].copy_from_slice(&v[18..20]);
    o[14..16].copy_from_slice(&v[16..18]);
    o[16..20].copy_from_slice(&v[12..16]);
    o[20..24].copy_from_slice(&v[28..32]);
    halves(&v[20..28], &mut o[24..32]);
    if let Some(v) = uv2 {
        halves(v, &mut o[32..40]);
    }
    o
}

pub fn halves(v: &[u8], to: &mut [u8]) {
    for k in 0..2 {
        to[k * 2..k * 2 + 2].copy_from_slice(&v[k * 4 + 2..k * 4 + 4]);
        to[4 + k * 2..6 + k * 2].copy_from_slice(&v[k * 4..k * 4 + 2]);
    }
}

pub fn head(grid: &[f32; 12]) -> [u8; HEAD] {
    let mut out = [0u8; HEAD];
    let own = if grid[8] > 0.0 { -if grid[7] > 0.0 { grid[7] } else { 1.0 } } else { grid[7] };
    grid[..7].iter().chain([&own]).enumerate().for_each(|(k, x)| out[k * 4..k * 4 + 4].copy_from_slice(&x.to_le_bytes()));
    out
}

pub fn lay(kind: u8, own_uv2: bool, grid: &[f32; 12], rows: impl ExactSizeIterator<Item = Row>) -> Vec<u8> {
    let n = rows.len();
    let (w, at) = (sizes(kind, own_uv2), offsets(kind, n, own_uv2));
    let mut out = vec![0u8; at[6]];
    let (first, mut rest) = out.split_at_mut(HEAD);
    first.copy_from_slice(&head(grid));
    let mut lanes: [&mut [u8]; 6] = Default::default();
    for (lane, w) in lanes.iter_mut().zip(w) {
        (*lane, rest) = rest.split_at_mut(n * w);
    }
    for (i, r) in rows.enumerate() {
        let mut from = 0;
        for k in 0..6 {
            lanes[k][i * w[k]..(i + 1) * w[k]].copy_from_slice(&r[from..from + w[k]]);
            from += PARTS[k];
        }
    }
    out
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Span {
    pub first: u32,
    pub count: u32,
    pub verts: u32,
}

#[derive(Clone, Default)]
pub struct Chunk {
    pub kind: u8,
    pub grid: [f32; 12],
    pub ball: [f32; 4],
    pub levels: Vec<Span>,
    pub n: usize,
    pub vertex: Vec<u8>,
    pub index: Vec<u8>,
}

#[derive(Clone, Default)]
pub struct Packed {
    pub chunks: Vec<Chunk>,
    pub errors: Vec<f32>,
    pub own_uv2: bool,
    pub made: bool,
    pub bounds: ([f32; 3], [f32; 3]),
    pub spread: [f64; 2],
}

pub fn oct_pack(n: [f32; 3]) -> [i16; 2] {
    let v = Vec3::from(n).normalize_or(Vec3::Y);
    let v = v / (v.x.abs() + v.y.abs() + v.z.abs());
    let sign = |x: f32| if x >= 0.0 { 1.0 } else { -1.0 };
    let (x, y) = if v.z >= 0.0 { (v.x, v.y) } else { ((1.0 - v.y.abs()) * sign(v.x), (1.0 - v.x.abs()) * sign(v.y)) };
    [x, y].map(|c| (c * 32767.0).round() as i16)
}

pub fn oct_open(o: [i16; 2]) -> [f32; 3] {
    let [x, y] = o.map(|c| (c as f32 / 32767.0).max(-1.0));
    let z = 1.0 - x.abs() - y.abs();
    let t = (-z).max(0.0);
    Vec3::new(x - t.copysign(x), y - t.copysign(y), z).normalize_or(Vec3::Y).to_array()
}

fn u(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}

fn join(hi: u16, lo: u16) -> f32 {
    f32::from_bits((hi as u32) << 16 | lo as u32)
}

impl Chunk {
    fn part(&self, k: usize, i: usize) -> &[u8] {
        &self.vertex[offsets(self.kind, self.n, true)[k] + i * PARTS[k]..][..PARTS[k]]
    }

    pub fn position(&self, i: usize) -> [f32; 3] {
        let a = self.part(0, i);
        if self.kind == RAW {
            let b = self.part(1, i);
            return std::array::from_fn(|k| join(u(a, k * 2), u(b, k * 2)));
        }
        std::array::from_fn(|k| (u(a, k * 2) as f32 + self.grid[k]) * self.grid[3])
    }

    pub fn bend(&self, i: usize) -> u16 {
        u(self.part(0, i), 6)
    }

    pub fn oct(&self, i: usize) -> [i16; 2] {
        let s = self.part(2, i);
        if self.kind == RAW { oct_pack(self.normal(i)) } else { [u(s, 0) as i16, u(s, 2) as i16] }
    }

    pub fn normal(&self, i: usize) -> [f32; 3] {
        if self.kind != RAW {
            return oct_open(self.oct(i));
        }
        let s = self.part(2, i);
        [u(s, 0), u(s, 2), u(self.part(1, i), 6)].map(|x| (x as i16 as f32 / 32767.0).max(-1.0))
    }

    pub fn color(&self, i: usize) -> [u8; 4] {
        self.part(2, i)[4..8].try_into().unwrap()
    }

    pub fn uv(&self, i: usize) -> [f32; 2] {
        let a = self.part(3, i);
        if self.kind == FINE {
            return std::array::from_fn(|k| u(a, k * 2) as f32 * self.grid[6 + k] + self.grid[4 + k]);
        }
        let b = self.part(4, i);
        std::array::from_fn(|k| join(u(a, k * 2), u(b, k * 2)))
    }

    pub fn uv2(&self, i: usize) -> [f32; 2] {
        let s = self.part(5, i);
        std::array::from_fn(|k| join(u(s, k * 2), u(s, 4 + k * 2)))
    }

    pub fn corners(&self, level: usize) -> impl Iterator<Item = u16> + '_ {
        let l = self.levels.get(level).copied().unwrap_or_default();
        self.index[l.first as usize * 2..(l.first + l.count) as usize * 2].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]]))
    }

    pub fn cut(&self, lo: usize, hi: usize, own_uv2: bool) -> (Vec<u8>, Vec<u8>) {
        let n = self.levels[lo].verts as usize;
        let (from, w) = (offsets(self.kind, self.n, own_uv2), sizes(self.kind, own_uv2));
        let mut v = self.vertex[..HEAD].to_vec();
        (0..6).for_each(|k| v.extend_from_slice(&self.vertex[from[k]..from[k] + n * w[k]]));
        let (a, b) = (self.levels[lo].first as usize, self.levels[hi - 1]);
        let mut ix = self.index[a * 2..(b.first + b.count) as usize * 2].to_vec();
        ix.resize(ix.len().next_multiple_of(4), 0);
        (v, ix)
    }

    pub fn bytes(&self) -> usize {
        self.vertex.len() + self.index.len()
    }
}

#[derive(Clone)]
pub struct Held {
    pub of: std::sync::Arc<Packed>,
    pub lo: usize,
    pub hi: usize,
}

pub struct Flat {
    pub vertices: Vec<u8>,
    pub uv2: Vec<u8>,
    pub indices: Vec<u32>,
}

impl Held {
    pub fn verts(&self, c: &Chunk) -> usize {
        c.levels[self.lo].verts as usize
    }

    pub fn vertex_count(&self) -> usize {
        self.of.chunks.iter().map(|c| self.verts(c)).sum()
    }

    pub fn count(&self, level: usize) -> usize {
        self.of.chunks.iter().map(|c| c.levels[self.lo + level].count as usize).sum()
    }

    pub fn whole(&self) -> bool {
        self.lo == 0 && self.hi == self.of.errors.len()
    }

    pub fn flat(&self) -> Flat {
        let n = self.vertex_count();
        let mut out = Flat { vertices: Vec::with_capacity(n * 32), uv2: Vec::with_capacity(n * 8), indices: Vec::new() };
        let mut base = Vec::with_capacity(self.of.chunks.len());
        for c in &self.of.chunks {
            base.push((out.vertices.len() / 32) as u32);
            for i in 0..self.verts(c) {
                let v = &mut out.vertices;
                c.position(i).iter().for_each(|x| v.extend_from_slice(&x.to_le_bytes()));
                c.normal(i).iter().for_each(|x| v.extend_from_slice(&((x * 32767.0).round() as i16).to_le_bytes()));
                v.extend_from_slice(&c.bend(i).to_le_bytes());
                let uv = c.uv(i);
                uv.iter().for_each(|x| v.extend_from_slice(&x.to_le_bytes()));
                v.extend_from_slice(&c.color(i));
                if self.of.own_uv2 { c.uv2(i) } else { uv }.iter().for_each(|x| out.uv2.extend_from_slice(&x.to_le_bytes()));
            }
        }
        for l in self.lo..self.hi {
            for (c, b) in self.of.chunks.iter().zip(&base) {
                out.indices.extend(c.corners(l).map(|i| i as u32 + b));
            }
        }
        out
    }

    pub fn bytes(&self) -> usize {
        self.of.chunks.iter().map(Chunk::bytes).sum()
    }
}
