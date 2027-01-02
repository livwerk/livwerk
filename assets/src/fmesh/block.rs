use super::Bad;
use super::frame::{ALIGN, Section};
use super::wire::{R, W, hash};
use std::borrow::Cow;

const BLOCK: usize = 64 << 10;
const VERTEX: u32 = 1;
const INDEX: u32 = 2;
const PLAIN: u32 = 0;
const ROW: usize = 16;
const HEAD: usize = 24;
const CROWD: usize = 4 << 20;

fn rows<const N: usize>(b: &[u8]) -> Vec<[u8; N]> {
    b.chunks_exact(N).map(|c| c.try_into().unwrap()).collect()
}

#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
fn squeeze(codec: u32, stride: usize, b: &[u8]) -> Option<Vec<u8>> {
    use meshopt::encode_vertex_buffer_level as enc;
    match (codec, stride) {
        (VERTEX, 4) => enc(&rows::<4>(b), 3, None).ok(),
        (VERTEX, 8) => enc(&rows::<8>(b), 3, None).ok(),
        (VERTEX, 12) => enc(&rows::<12>(b), 3, None).ok(),
        (INDEX, 2) => {
            let ix: Vec<u32> = rows::<2>(b).into_iter().map(|c| u16::from_le_bytes(c) as u32).collect();
            meshopt::encode_index_buffer(&ix, 65_536).ok()
        }
        _ => None,
    }
}

#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
fn squeeze(_: u32, _: usize, b: &[u8]) -> Option<Vec<u8>> {
    drop(rows::<4>(b));
    None
}

#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
fn open(codec: u32, stride: usize, n: usize, b: &[u8]) -> Result<Vec<u8>, String> {
    let bad = |e: meshopt::Error| format!("{e}");
    Ok(match (codec, stride) {
        (VERTEX, 4) => meshopt::decode_vertex_buffer::<[u8; 4]>(b, n).map_err(bad)?.into_flattened(),
        (VERTEX, 8) => meshopt::decode_vertex_buffer::<[u8; 8]>(b, n).map_err(bad)?.into_flattened(),
        (VERTEX, 12) => meshopt::decode_vertex_buffer::<[u8; 12]>(b, n).map_err(bad)?.into_flattened(),
        (INDEX, 2) => {
            let ix = meshopt::decode_index_buffer::<u16>(b, n).map_err(bad)?;
            let mut out = vec![0u8; ix.len() * 2];
            out.chunks_exact_mut(2).zip(ix).for_each(|(o, i)| o.copy_from_slice(&i.to_le_bytes()));
            out
        }
        _ => return Err("unknown compression".into()),
    })
}

#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
fn open(codec: u32, stride: usize, n: usize, b: &[u8]) -> Result<Vec<u8>, String> {
    crate::meshopt_dec::decode(b, n, stride, if codec == INDEX { "TRIANGLES" } else { "ATTRIBUTES" }, "NONE")
}

fn per(codec: u32, stride: usize) -> usize {
    let n = BLOCK / stride;
    if codec == INDEX { n / 3 * 3 } else { n / 16 * 16 }
}

pub fn pack(tag: &[u8; 4], stride: usize, raw: &[u8]) -> Section {
    let codec = if stride == 2 { INDEX } else { VERTEX };
    let per = per(codec, stride);
    let made: Vec<(u32, Vec<u8>)> = raw.chunks(per * stride).map(|b| squeeze(codec, stride, b).filter(|s| s.len() < b.len()).map_or_else(|| (PLAIN, b.to_vec()), |s| (codec, s))).collect();
    let mut w = W::default();
    w.u32(stride as u32);
    w.u32(per as u32);
    w.u64((raw.len() / stride) as u64);
    w.u32(made.len() as u32);
    w.u32(0);
    for (codec, b) in &made {
        w.u32(b.len() as u32);
        w.u32(*codec);
        w.u64(hash(b));
    }
    w.pad(ALIGN);
    let covered = w.0.len();
    made.iter().for_each(|(_, b)| w.0.extend_from_slice(b));
    Section { tag: *tag, version: 1, must: true, covered, data: w.0 }
}

struct Row<'a> {
    codec: u32,
    n: usize,
    sum: u64,
    b: &'a [u8],
}

pub struct Blocks<'a> {
    stride: usize,
    pub count: usize,
    rows: Vec<Row<'a>>,
}

impl<'a> Blocks<'a> {
    pub fn read(s: &'a [u8], want: usize) -> Result<Blocks<'a>, Bad> {
        let mut r = R::new(s);
        let (stride, per, count, blocks) = (r.u32()? as usize, r.u32()? as usize, r.size()?, r.u32()? as usize);
        r.u32()?;
        if stride != want || per == 0 || per * stride > 2 * BLOCK || count > u32::MAX as usize || blocks != count.div_ceil(per) {
            return Err(Bad::broken("invalid block table"));
        }
        let mut at = blocks.checked_mul(ROW).map(|n| (HEAD + n).next_multiple_of(ALIGN)).filter(|n| *n <= s.len()).ok_or_else(|| Bad::broken("block table out of range"))?;
        let mut rows = Vec::with_capacity(blocks);
        for k in 0..blocks {
            let (len, codec, sum) = (r.u32()? as usize, r.u32()?, r.u64()?);
            let n = per.min(count - k * per);
            let b = s.get(at..at.saturating_add(len)).ok_or_else(|| Bad::broken("a block is out of range"))?;
            if codec == PLAIN && len != n * stride || codec > INDEX || (codec == INDEX) != (codec != PLAIN && stride == 2) {
                return Err(Bad::broken("a block has an unknown compression"));
            }
            rows.push(Row { codec, n, sum, b });
            at += len;
        }
        Ok(Blocks { stride, count, rows })
    }

    fn one(&self, k: usize) -> Result<Cow<'a, [u8]>, Bad> {
        let r = &self.rows[k];
        if hash(r.b) != r.sum {
            return Err(Bad::broken(format!("block {k}: checksum mismatch")));
        }
        let out = if r.codec == PLAIN {
            Cow::Borrowed(r.b)
        } else {
            Cow::Owned(open(r.codec, self.stride, r.n, r.b).map_err(|e| Bad::broken(format!("block {k}: cannot decompress ({e})")))?)
        };
        if out.len() == r.n * self.stride { Ok(out) } else { Err(Bad::broken(format!("block {k}: wrong length"))) }
    }

    fn decoded(&self) -> impl Iterator<Item = Result<Cow<'a, [u8]>, Bad>> + '_ {
        let n = self.rows.len();
        let (serial, parallel) = if self.count * self.stride < CROWD {
            (n, Vec::new())
        } else {
            (0, crate::crew::ordered(n, |k| self.one(k)))
        };
        (0..serial).map(move |k| self.one(k)).chain(parallel)
    }

    pub(super) fn fill<'b>(&self, mut targets: impl Iterator<Item = &'b mut [u8]>) -> Result<(), Bad> {
        let mut dst: &mut [u8] = &mut [];
        for block in self.decoded() {
            let block = block?;
            let mut src = &block[..];
            while !src.is_empty() {
                if dst.is_empty() {
                    dst = targets.find(|s| !s.is_empty()).ok_or_else(|| Bad::broken("block data too long"))?;
                }
                let n = src.len().min(dst.len());
                let (part, rest) = std::mem::take(&mut dst).split_at_mut(n);
                part.copy_from_slice(&src[..n]);
                dst = rest;
                src = &src[n..];
            }
        }
        if !dst.is_empty() || targets.any(|s| !s.is_empty()) {
            return Err(Bad::broken("block data too short"));
        }
        Ok(())
    }

    pub fn all(&self) -> Result<Vec<u8>, Bad> {
        let mut out = Vec::with_capacity(self.count * self.stride);
        for block in self.decoded() {
            out.extend_from_slice(&block?);
        }
        Ok(out)
    }

    pub fn stored(&self) -> usize {
        self.rows.iter().map(|r| r.b.len()).sum()
    }
}
