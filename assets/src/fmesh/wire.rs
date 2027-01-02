use super::Bad;

pub const LANES: [u64; 4] = [0x9e37_79b9_7f4a_7c15, 0xc2b2_ae3d_27d4_eb4f, 0x1656_67b1_9e37_79f9, 0x27d4_eb2f_1656_67c5];

fn stir(h: u64, w: u64, k: u64) -> u64 {
    let h = (h ^ w).wrapping_mul(k);
    h ^ (h >> 29)
}

pub fn digest(b: &[u8]) -> [u64; 2] {
    let mut h = LANES.map(|k| k ^ b.len() as u64);
    let mut rows = b.chunks_exact(32);
    for r in &mut rows {
        for (k, h) in h.iter_mut().enumerate() {
            *h = stir(*h, u64::from_le_bytes(r[k * 8..k * 8 + 8].try_into().unwrap()), LANES[k]);
        }
    }
    for (i, c) in rows.remainder().chunks(8).enumerate() {
        let mut w = [0u8; 8];
        w[..c.len()].copy_from_slice(c);
        h[i] = stir(h[i], u64::from_le_bytes(w), LANES[i]);
    }
    let fold = |from: usize| (0..4).fold(LANES[from], |a, k| stir(a, h[(from + k) & 3].rotate_left(23), LANES[k]));
    [fold(0), fold(2)]
}

pub fn hash(b: &[u8]) -> u64 {
    digest(b)[0]
}

pub fn hex(id: [u64; 2]) -> String {
    format!("{:016x}{:016x}", id[0], id[1])
}

#[derive(Default)]
pub struct W(pub Vec<u8>);

impl W {
    pub fn u8(&mut self, x: u8) {
        self.0.push(x);
    }
    pub fn u16(&mut self, x: u16) {
        self.0.extend_from_slice(&x.to_le_bytes());
    }
    pub fn u32(&mut self, x: u32) {
        self.0.extend_from_slice(&x.to_le_bytes());
    }
    pub fn u64(&mut self, x: u64) {
        self.0.extend_from_slice(&x.to_le_bytes());
    }
    pub fn f32(&mut self, x: f32) {
        self.u32(x.to_bits());
    }
    pub fn f64(&mut self, x: f64) {
        self.u64(x.to_bits());
    }
    pub fn f32s(&mut self, l: &[f32]) {
        l.iter().for_each(|x| self.f32(*x));
    }
    pub fn str(&mut self, s: &str) {
        self.u32(s.len() as u32);
        self.0.extend_from_slice(s.as_bytes());
    }
    pub fn pad(&mut self, to: usize) {
        self.0.resize(self.0.len().next_multiple_of(to), 0);
    }
}

pub struct R<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> R<'a> {
    pub fn new(b: &'a [u8]) -> R<'a> {
        R { b, at: 0 }
    }
    pub fn take(&mut self, n: usize) -> Result<&'a [u8], Bad> {
        let s = self.at.checked_add(n).and_then(|e| self.b.get(self.at..e)).ok_or_else(|| Bad::broken("too little data"))?;
        self.at += n;
        Ok(s)
    }
    pub fn u8(&mut self) -> Result<u8, Bad> {
        Ok(self.take(1)?[0])
    }
    pub fn u16(&mut self) -> Result<u16, Bad> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    pub fn u32(&mut self) -> Result<u32, Bad> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    pub fn u64(&mut self) -> Result<u64, Bad> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    pub fn size(&mut self) -> Result<usize, Bad> {
        usize::try_from(self.u64()?).map_err(|_| Bad::broken("length too large"))
    }
    pub fn f32(&mut self) -> Result<f32, Bad> {
        Ok(f32::from_bits(self.u32()?))
    }
    pub fn f64(&mut self) -> Result<f64, Bad> {
        Ok(f64::from_bits(self.u64()?))
    }
    pub fn real(&mut self) -> Result<f32, Bad> {
        Some(self.f32()?).filter(|x| x.is_finite()).ok_or_else(|| Bad::broken("a number is not finite"))
    }
    pub fn reals<const N: usize>(&mut self) -> Result<[f32; N], Bad> {
        let mut out = [0.0; N];
        for x in &mut out {
            *x = self.real()?;
        }
        Ok(out)
    }
    pub fn str(&mut self) -> Result<String, Bad> {
        let n = self.u32()? as usize;
        String::from_utf8(self.take(n)?.to_vec()).map_err(|_| Bad::broken("a name is not UTF-8"))
    }
    pub fn many<T>(&mut self, least: usize, mut f: impl FnMut(&mut Self) -> Result<T, Bad>) -> Result<Vec<T>, Bad> {
        let n = self.u32()? as usize;
        if n.saturating_mul(least) > self.b.len() - self.at {
            return Err(Bad::broken("a count is larger than the data left"));
        }
        (0..n).map(|_| f(self)).collect()
    }
    pub fn end(&self) -> Result<(), Bad> {
        if self.at == self.b.len() { Ok(()) } else { Err(Bad::broken("extra data at the end of a section")) }
    }
}
