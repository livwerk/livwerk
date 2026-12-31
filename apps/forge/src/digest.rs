use crate::shelf::Digest;
use crate::stage::{Mat, Obj, Tex};
use engine_core_mesh::{Attr, Mesh, Morph, Xf};
use std::sync::Arc;

pub trait Sink {
    fn word(&mut self, x: u32);
    fn text(&mut self, s: &str) {
        self.word(s.len() as u32);
        self.bytes(s.as_bytes());
    }
    fn bytes(&mut self, b: &[u8]);
}

pub struct Hash {
    a: u64,
    b: u64,
    half: Option<u32>,
    n: u64,
}

impl Default for Hash {
    fn default() -> Hash {
        Hash { a: 0x9E37_79B9_7F4A_7C15, b: 0xD6E8_FEB8_6659_FD93, half: None, n: 0 }
    }
}

fn mum(x: u64, y: u64) -> u64 {
    let p = x as u128 * y as u128;
    p as u64 ^ (p >> 64) as u64
}

impl Hash {
    #[inline]
    fn push(&mut self, x: u64) {
        self.a = mum(self.a ^ x, 0xA076_1D64_78BD_642F);
        self.b = mum(self.b.rotate_left(23) ^ x, 0xE703_7ED1_A0B4_28DB) ^ self.a;
        self.n += 1;
    }
    pub fn end(mut self) -> u128 {
        if let Some(x) = self.half.take() {
            self.push(x as u64 | 1 << 40);
        }
        let n = self.n;
        self.push(n);
        (self.a as u128) << 64 | self.b as u128
    }
}

impl Sink for Hash {
    #[inline]
    fn word(&mut self, x: u32) {
        match self.half.take() {
            Some(y) => self.push(y as u64 | (x as u64) << 32),
            None => self.half = Some(x),
        }
    }
    fn bytes(&mut self, b: &[u8]) {
        if let Some(x) = self.half.take() {
            self.push(x as u64 | 1 << 41);
        }
        let (c, rest) = b.as_chunks::<8>();
        for x in c {
            self.push(u64::from_le_bytes(*x));
        }
        let mut last = [0u8; 8];
        last[..rest.len()].copy_from_slice(rest);
        self.push(u64::from_le_bytes(last));
    }
}

#[derive(Default)]
pub struct Out(pub Vec<u8>);

impl Sink for Out {
    #[inline]
    fn word(&mut self, x: u32) {
        self.0.extend_from_slice(&x.to_le_bytes());
    }
    fn bytes(&mut self, b: &[u8]) {
        self.0.extend_from_slice(b);
    }
}

pub struct In<'a>(pub &'a [u8]);

impl In<'_> {
    pub fn take(&mut self, n: usize) -> Option<&[u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }
    pub fn word(&mut self) -> Option<u32> {
        self.take(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    pub fn text(&mut self) -> Option<String> {
        let n = self.word()? as usize;
        String::from_utf8(self.take(n)?.to_vec()).ok()
    }
}

pub trait Pack: Sized {
    fn put(&self, s: &mut impl Sink);
    fn get(r: &mut In) -> Option<Self>;
}

impl Pack for u32 {
    #[inline]
    fn put(&self, s: &mut impl Sink) {
        s.word(*self);
    }
    #[inline]
    fn get(r: &mut In) -> Option<u32> {
        r.word()
    }
}

impl Pack for f32 {
    #[inline]
    fn put(&self, s: &mut impl Sink) {
        s.word(self.to_bits());
    }
    #[inline]
    fn get(r: &mut In) -> Option<f32> {
        r.word().map(f32::from_bits)
    }
}

impl Pack for u16 {
    fn put(&self, s: &mut impl Sink) {
        s.word(*self as u32);
    }
    fn get(r: &mut In) -> Option<u16> {
        r.word().map(|x| x as u16)
    }
}

impl Pack for bool {
    fn put(&self, s: &mut impl Sink) {
        s.word(*self as u32);
    }
    fn get(r: &mut In) -> Option<bool> {
        r.word().map(|x| x != 0)
    }
}

impl Pack for [u8; 4] {
    #[inline]
    fn put(&self, s: &mut impl Sink) {
        s.word(u32::from_le_bytes(*self));
    }
    #[inline]
    fn get(r: &mut In) -> Option<[u8; 4]> {
        r.word().map(u32::to_le_bytes)
    }
}

macro_rules! row {
    ($t:ty, $n:literal) => {
        impl Pack for [$t; $n] {
            #[inline]
            fn put(&self, s: &mut impl Sink) {
                self.iter().for_each(|x| x.put(s));
            }
            #[inline]
            fn get(r: &mut In) -> Option<[$t; $n]> {
                let mut o = [<$t>::default(); $n];
                for x in &mut o {
                    *x = <$t>::get(r)?;
                }
                Some(o)
            }
        }
    };
}
row!(f32, 2);
row!(f32, 3);
row!(f32, 4);
row!(u16, 4);

impl Pack for String {
    fn put(&self, s: &mut impl Sink) {
        s.text(self);
    }
    fn get(r: &mut In) -> Option<String> {
        r.text()
    }
}

impl<T: Pack> Pack for Vec<T> {
    fn put(&self, s: &mut impl Sink) {
        s.word(self.len() as u32);
        self.iter().for_each(|x| x.put(s));
    }
    fn get(r: &mut In) -> Option<Vec<T>> {
        let n = r.word()? as usize;
        let mut out = Vec::with_capacity(n.min(r.0.len()));
        for _ in 0..n {
            out.push(T::get(r)?);
        }
        Some(out)
    }
}

impl<T: Pack> Pack for Option<T> {
    fn put(&self, s: &mut impl Sink) {
        s.word(self.is_some() as u32);
        if let Some(x) = self {
            x.put(s);
        }
    }
    fn get(r: &mut In) -> Option<Option<T>> {
        Some(if r.word()? == 0 { None } else { Some(T::get(r)?) })
    }
}

impl<A: Pack, B: Pack> Pack for (A, B) {
    fn put(&self, s: &mut impl Sink) {
        self.0.put(s);
        self.1.put(s);
    }
    fn get(r: &mut In) -> Option<(A, B)> {
        Some((A::get(r)?, B::get(r)?))
    }
}

macro_rules! whole {
    ($t:ty { $($f:ident),* }) => {
        impl Pack for $t {
            fn put(&self, s: &mut impl Sink) {
                $(self.$f.put(s);)*
            }
            fn get(r: &mut In) -> Option<$t> {
                $(let $f = Pack::get(r)?;)*
                Some(Self { $($f),* })
            }
        }
    };
}
whole!(Xf { x, y, z, t });
whole!(Morph { name, dpos, dnrm, weight });
whole!(Mesh { pos, nrm, uv, col, idx, tri_mat, mats, joints, weights, uv2, morphs, attrs });
whole!(Obj { mesh, xf, rig, follow, lod, inst, proto });

impl Pack for Attr {
    fn put(&self, s: &mut impl Sink) {
        self.name.put(s);
        s.word(self.dim as u32);
        self.dir.put(s);
        self.vals.put(s);
    }
    fn get(r: &mut In) -> Option<Attr> {
        Some(Attr { name: r.text()?, dim: r.word()? as u8, dir: bool::get(r)?, vals: Pack::get(r)? })
    }
}

impl Pack for Mat {
    fn put(&self, s: &mut impl Sink) {
        self.kind.put(s);
        self.base.put(s);
        [&self.base_tex, &self.normal_tex, &self.data_tex, &self.emit_tex, &self.ao_tex].iter().for_each(|t| t.put(s));
        self.ao_uv2.put(s);
        crate::keep::alpha_out(self.alpha).put(s);
        self.two_sided.put(s);
        s.word(self.params.len() as u32);
        for (k, v) in &self.params {
            k.put(s);
            v.put(s);
        }
        self.recipe.put(s);
    }
    fn get(r: &mut In) -> Option<Mat> {
        let (kind, base) = (r.text()?, Pack::get(r)?);
        let mut t = || Option::<String>::get(r);
        let (base_tex, normal_tex, data_tex, emit_tex, ao_tex) = (t()?, t()?, t()?, t()?, t()?);
        let (ao_uv2, alpha, two_sided) = (bool::get(r)?, crate::keep::alpha_in(Pack::get(r)?)?, bool::get(r)?);
        let n = r.word()?;
        let params = (0..n).map(|_| Some((r.text()?, Vec::get(r)?))).collect::<Option<_>>()?;
        Some(Mat { kind, base, base_tex, normal_tex, data_tex, emit_tex, ao_tex, ao_uv2, alpha, two_sided, params, recipe: Pack::get(r)? })
    }
}

impl Pack for Arc<Tex> {
    fn put(&self, s: &mut impl Sink) {
        s.word(self.w);
        s.word(self.h);
        self.srgb.put(s);
        s.word(self.px.len() as u32);
        s.bytes(&self.px);
    }
    fn get(r: &mut In) -> Option<Arc<Tex>> {
        let (w, h, srgb, n) = (r.word()?, r.word()?, bool::get(r)?, r.word()? as usize);
        Some(Arc::new(Tex { w, h, px: r.take(n)?.to_vec(), srgb }))
    }
}

macro_rules! digest {
    ($($t:ty),*) => {
        $(impl Digest for $t {
            fn digest(&self) -> u128 {
                let mut h = Hash::default();
                self.put(&mut h);
                h.end()
            }
        })*
    };
}
digest!(Obj, Mat, Arc<Tex>, [f32; 2]);

macro_rules! told {
    ($($t:ty),*) => {
        $(impl Digest for $t {
            fn digest(&self) -> u128 {
                let mut h = Hash::default();
                h.text(&format!("{self:?}"));
                h.end()
            }
        })*
    };
}
told!(crate::rig::Rig, crate::clip::Clip);
