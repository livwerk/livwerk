use crate::datamap::DataPacker;
use crate::img::{self, Rgba};
use crate::load_tex::{self as lt, Xf};
use std::rc::Rc;

const MAGIC: [u8; 8] = *b"LIVWKDM1";
const SLOT: usize = 32;
const SLOTS: usize = 28;
const BLOBS: usize = SLOTS + 3 * SLOT;
const NONE: u32 = u32::MAX;

pub struct Slot<'a> {
    pub bytes: &'a [u8],
    pub same: bool,
    pub warp: Xf,
}

pub fn is(b: &[u8]) -> bool {
    b.starts_with(&MAGIC)
}

pub fn pack(size: (u32, u32), rough: f32, metal: f32, strength: f32, slots: &[Option<Slot>; 3]) -> Vec<u8> {
    let mut blobs: Vec<&[u8]> = Vec::new();
    let mut out = MAGIC.to_vec();
    let put = |out: &mut Vec<u8>, x: u32| out.extend_from_slice(&x.to_le_bytes());
    for x in [size.0, size.1, rough.to_bits(), metal.to_bits(), strength.to_bits()] {
        put(&mut out, x);
    }
    for s in slots {
        let Some(s) = s else {
            put(&mut out, NONE);
            out.extend_from_slice(&[0; SLOT - 4]);
            continue;
        };
        let at = blobs.iter().position(|b| std::ptr::eq(*b, s.bytes)).unwrap_or_else(|| {
            blobs.push(s.bytes);
            blobs.len() - 1
        });
        for x in [at as u32, s.same as u32].into_iter().chain(s.warp.iter().map(|x| x.to_bits())) {
            put(&mut out, x);
        }
    }
    put(&mut out, blobs.len() as u32);
    blobs.iter().for_each(|b| put(&mut out, b.len() as u32));
    out.reserve(blobs.iter().map(|b| b.len()).sum());
    blobs.iter().for_each(|b| out.extend_from_slice(b));
    out
}

fn word(b: &[u8], at: usize) -> Result<u32, String> {
    b.get(at..at + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]])).ok_or_else(|| "Incomplete data texture recipe".to_string())
}

pub struct Open<'a> {
    pub size: (u32, u32),
    pub nums: [f32; 3],
    pub slots: [Option<Slot<'a>>; 3],
}

pub fn open(b: &[u8]) -> Result<Open<'_>, String> {
    let f = |at: usize| word(b, at).map(f32::from_bits);
    let n = word(b, BLOBS)? as usize;
    let mut at = BLOBS + 4 + n * 4;
    let mut blobs = Vec::new();
    for k in 0..n {
        let len = word(b, BLOBS + 4 + k * 4)? as usize;
        blobs.push(b.get(at..at + len).ok_or("Incomplete data texture recipe")?);
        at += len;
    }
    let mut slots = [None, None, None];
    for (k, s) in slots.iter_mut().enumerate() {
        let o = SLOTS + k * SLOT;
        let Some(bytes) = blobs.get(word(b, o)? as usize).copied() else { continue };
        let mut warp = lt::IDENTITY;
        for (j, x) in warp.iter_mut().enumerate() {
            *x = f(o + 8 + j * 4)?;
        }
        *s = Some(Slot { bytes, same: word(b, o + 4)? == 1, warp });
    }
    Ok(Open { size: size(b)?, nums: [f(16)?, f(20)?, f(24)?], slots })
}

pub fn size(b: &[u8]) -> Result<(u32, u32), String> {
    Ok((word(b, 8)?, word(b, 12)?))
}

pub fn decode(b: &[u8]) -> Result<Rgba, String> {
    let (w, h) = size(b)?;
    let f = |at: usize| word(b, at).map(f32::from_bits);
    let pack = DataPacker::new(f(16)?, f(20)?, f(24)?);
    let n = word(b, BLOBS)? as usize;
    let mut at = BLOBS + 4 + n * 4;
    let mut raw = Vec::with_capacity(n);
    for k in 0..n {
        let len = word(b, BLOBS + 4 + k * 4)? as usize;
        raw.push(img::decode(b.get(at..at + len).ok_or("Incomplete data texture recipe")?).ok().map(Rc::new));
        at += len;
    }
    let mut got: [Option<Rc<Rgba>>; 3] = [None, None, None];
    for (k, slot) in got.iter_mut().enumerate() {
        let o = SLOTS + k * SLOT;
        let Some(im) = raw.get(word(b, o)? as usize).cloned().flatten() else { continue };
        if word(b, o + 4)? == 1 && (im.width, im.height) == (w, h) {
            *slot = Some(im);
            continue;
        }
        let mut warp = lt::IDENTITY;
        for (j, x) in warp.iter_mut().enumerate() {
            *x = f(o + 8 + j * 4)?;
        }
        *slot = Some(Rc::new(lt::resample(&im, &warp, w, h)));
    }
    let mut data = vec![0u8; w as usize * h as usize * 4];
    for (i, d) in data.chunks_exact_mut(4).enumerate() {
        let mr = got[0].as_ref().map(|m| [m.data[i * 4], m.data[i * 4 + 1], m.data[i * 4 + 2], m.data[i * 4 + 3]]);
        d.copy_from_slice(&pack.texel(mr, got[1].as_ref().map(|o| o.data[i * 4]), got[2].as_ref().map(|c| c.data[i * 4])));
    }
    Ok(Rgba { width: w, height: h, data })
}
