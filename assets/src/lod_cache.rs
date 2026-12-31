use std::path::Path;

const CODE: &str = concat!(include_str!("lod.rs"), include_str!("lod_vis.rs"));

const fn mix(h: u64, w: u64, k: u64) -> u64 {
    let h = (h ^ w).wrapping_mul(k);
    h ^ (h >> 32)
}

#[derive(Clone, Copy)]
struct Digest(u64, u64);

impl Digest {
    fn new() -> Digest {
        Digest(0xcbf2_9ce4_8422_2325, 0x6c62_272e_07bb_0142)
    }
    fn word(&mut self, w: u64) {
        (self.0, self.1) = (mix(self.0, w, 0x9e37_79b9_7f4a_7c15), mix(self.1, w, 0xc2b2_ae3d_27d4_eb4f));
    }
    fn bytes(&mut self, b: &[u8]) {
        self.word(b.len() as u64);
        let mut chunks = b.chunks_exact(8);
        for c in &mut chunks {
            self.word(u64::from_le_bytes(c.try_into().unwrap()));
        }
        self.word(chunks.remainder().iter().fold(0u64, |a, x| a << 8 | *x as u64));
    }
    fn floats(&mut self, f: impl Iterator<Item = f32>) {
        f.for_each(|x| self.word(x.to_bits() as u64));
    }
}

pub fn key(positions: &[[f32; 3]], normals: &[[f32; 3]], uvs: &[[f32; 2]], indices: &[u32]) -> String {
    let mut d = Digest::new();
    d.bytes(CODE.as_bytes());
    d.floats(positions.iter().flatten().copied());
    d.floats(normals.iter().flatten().copied());
    d.floats(uvs.iter().flatten().copied());
    d.word(indices.len() as u64);
    indices.iter().for_each(|i| d.word(*i as u64));
    format!("lod_{:016x}{:016x}.bin", d.0, d.1)
}

fn sum(b: &[u8]) -> u64 {
    let mut d = Digest::new();
    d.bytes(b);
    d.0 ^ d.1.rotate_left(17)
}

pub fn read(dir: &Path, key: &str, n: usize) -> Option<Vec<(Vec<u32>, f32)>> {
    let b = crate::cachedir::read(&dir.join(key))?;
    let body = b.len().checked_sub(8)?;
    if b.get(..4)? != b"ELOD" || sum(&b[..body]) != u64::from_le_bytes(b[body..].try_into().ok()?) {
        return None;
    }
    let u = |at: usize| b.get(at..at + 4).map(|s| u32::from_le_bytes(s.try_into().unwrap()));
    let levels = u(4)? as usize;
    let mut at = 8 + levels * 8;
    let mut out = Vec::with_capacity(levels);
    for k in 0..levels {
        let (count, err) = (u(8 + k * 8)? as usize, f32::from_bits(u(12 + k * 8)?));
        let idx: Vec<u32> = (0..count).map(|j| u(at + j * 4)).collect::<Option<_>>()?;
        if idx.iter().any(|i| *i as usize >= n) {
            return None;
        }
        at += count * 4;
        out.push((idx, err));
    }
    (at == body).then_some(out)
}

pub fn write(dir: &Path, key: &str, levels: &[(Vec<u32>, f32)]) {
    let mut b = Vec::with_capacity(8 + levels.iter().map(|l| 8 + l.0.len() * 4).sum::<usize>() + 8);
    b.extend_from_slice(b"ELOD");
    b.extend_from_slice(&(levels.len() as u32).to_le_bytes());
    for (idx, err) in levels {
        b.extend_from_slice(&(idx.len() as u32).to_le_bytes());
        b.extend_from_slice(&err.to_bits().to_le_bytes());
    }
    levels.iter().flat_map(|l| &l.0).for_each(|i| b.extend_from_slice(&i.to_le_bytes()));
    let s = sum(&b);
    b.extend_from_slice(&s.to_le_bytes());
    crate::cachedir::write(dir, key, &b, "lod_", 256 << 20);
}

pub type Levels = Vec<(Vec<u32>, f32)>;

pub enum Got {
    Hit(Levels),
    Miss(Option<String>),
}

pub fn peek(dir: Option<&Path>, positions: &[[f32; 3]], normals: &[[f32; 3]], uvs: &[[f32; 2]], indices: &[u32]) -> Got {
    let Some(dir) = dir.filter(|_| indices.len() / 3 >= crate::lod::MIN_TRIANGLES) else { return Got::Miss(None) };
    let k = key(positions, normals, uvs, indices);
    match read(dir, &k, positions.len()) {
        Some(levels) => Got::Hit(levels),
        None => Got::Miss(Some(k)),
    }
}

pub fn make(dir: Option<&Path>, key: Option<String>, positions: &[[f32; 3]], normals: &[[f32; 3]], uvs: &[[f32; 2]], indices: &[u32]) -> Levels {
    let levels = crate::lod::chain(positions, normals, uvs, indices);
    if let Some((dir, k)) = dir.zip(key) {
        write(dir, &k, &levels);
    }
    levels
}

pub fn chain(dir: Option<&Path>, positions: &[[f32; 3]], normals: &[[f32; 3]], uvs: &[[f32; 2]], indices: &[u32]) -> (Levels, bool) {
    match peek(dir, positions, normals, uvs, indices) {
        Got::Hit(levels) => (levels, true),
        Got::Miss(k) => (make(dir, k, positions, normals, uvs, indices), false),
    }
}
