use crate::img::Rgba;
use std::sync::atomic::{AtomicU8, Ordering};

#[path = "ktx2_basis.rs"]
mod basis;

const MAGIC: [u8; 12] = [0xAB, 0x4B, 0x54, 0x58, 0x20, 0x32, 0x30, 0xBB, 0x0D, 0x0A, 0x1A, 0x0A];

pub fn is_ktx2(b: &[u8]) -> bool {
    b.starts_with(&MAGIC)
}

fn u32_at(b: &[u8], o: usize) -> Result<u32, String> {
    b.get(o..o + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]])).ok_or_else(|| "The file is too short (incomplete header)".to_string())
}

fn u64_at(b: &[u8], o: usize) -> Result<u64, String> {
    Ok(u32_at(b, o)? as u64 | (u32_at(b, o + 4)? as u64) << 32)
}

type BlockFn = fn(&[u8], usize, usize, &mut [u32]) -> Result<(), &'static str>;

fn block_format(vk: u32) -> Option<(usize, BlockFn)> {
    use texture2ddecoder as t;
    Some(match vk {
        131 | 132 => (8, t::decode_bc1),
        133 | 134 => (8, t::decode_bc1a),
        135 | 136 => (16, t::decode_bc2),
        137 | 138 => (16, t::decode_bc3),
        139 => (8, t::decode_bc4),
        141 => (16, t::decode_bc5),
        143 => (16, t::decode_bc6_unsigned),
        145 | 146 => (16, t::decode_bc7),
        _ => return None,
    })
}

struct Head {
    vk: u32,
    w: u32,
    h: u32,
    layers: u32,
    levels: u32,
    scheme: u32,
}

fn head(b: &[u8]) -> Result<Head, String> {
    if !is_ktx2(b) {
        return Err("Not a KTX2 file".into());
    }
    let (vk, w, h, depth, layers, faces, levels, scheme) = (u32_at(b, 12)?, u32_at(b, 20)?, u32_at(b, 24)?, u32_at(b, 28)?, u32_at(b, 32)?.max(1), u32_at(b, 36)?, u32_at(b, 40)?.max(1), u32_at(b, 44)?);
    if w == 0 || h == 0 || depth > 1 || faces > 1 {
        return Err(format!("Only flat textures are supported (width {w}, height {h}, depth {depth}, faces {faces})"));
    }
    Ok(Head { vk, w, h, layers, levels, scheme })
}

pub fn size(b: &[u8]) -> Result<(u32, u32), String> {
    head(b).map(|h| (h.w, h.h))
}

fn level(b: &[u8], hd: &Head, i: u32) -> Result<Vec<u8>, String> {
    let at = 80 + 24 * i as usize;
    let (off, len) = (u64_at(b, at)? as usize, u64_at(b, at + 8)? as usize);
    let raw = b.get(off..off.checked_add(len).ok_or("A level is out of range")?).ok_or_else(|| format!("Level {i} is out of range"))?;
    Ok(match hd.scheme {
        0 => raw.to_vec(),
        2 => {
            use std::io::Read;
            let mut src = raw;
            let mut d = ruzstd::decoding::StreamingDecoder::new(&mut src).map_err(|e| format!("Cannot decompress zstd: {e}"))?;
            let mut out = Vec::new();
            d.read_to_end(&mut out).map_err(|e| format!("Cannot decompress zstd: {e}"))?;
            out
        }
        3 => miniz_oxide::inflate::decompress_to_vec_zlib(raw).map_err(|e| format!("Cannot decompress zlib: {e:?}"))?,
        s => return Err(format!("Supercompression {s} is not supported")),
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockKind {
    Bc3,
    Bc5,
    Bc6h,
    Bc7,
    Astc,
    Etc2,
}

static FAMILY: AtomicU8 = AtomicU8::new(1);

pub fn prefer(kind: Option<BlockKind>) {
    FAMILY.store(match kind { None => 0, Some(BlockKind::Astc) => 2, Some(BlockKind::Etc2) => 3, Some(_) => 1 }, Ordering::Relaxed);
}

pub fn family() -> Option<BlockKind> {
    [None, Some(BlockKind::Bc7), Some(BlockKind::Astc), Some(BlockKind::Etc2)][FAMILY.load(Ordering::Relaxed) as usize]
}

pub fn is_basis(b: &[u8]) -> bool {
    is_ktx2(b) && (u32_at(b, 12) == Ok(0) || u32_at(b, 44) == Ok(1))
}

pub fn check(b: &[u8]) -> Result<(), String> {
    if is_basis(b) {
        return basis::check(b);
    }
    let hd = head(b)?;
    if block_format(hd.vk).is_none() && !matches!(hd.vk, 9 | 15 | 16 | 22 | 23 | 29 | 37 | 43 | 44 | 50) {
        return Err(format!("Pixel format vkFormat {} is not supported. Supported: Basis Universal, RGBA8 / BGRA8 / RGB8 / RG8 / R8, BC1–5, BC7", hd.vk));
    }
    level(b, &hd, hd.levels - 1).map(|_| ())
}

pub struct Blocks {
    pub kind: BlockKind,
    pub width: u32,
    pub height: u32,
    pub levels: Vec<Vec<u8>>,
}

pub fn blocks(b: &[u8]) -> Result<Option<Blocks>, String> {
    if is_basis(b) {
        return basis::blocks(b);
    }
    let hd = head(b)?;
    let kind = match hd.vk {
        137 | 138 => BlockKind::Bc3,
        141 => BlockKind::Bc5,
        143 => BlockKind::Bc6h,
        145 | 146 => BlockKind::Bc7,
        _ => return Ok(None),
    };
    if hd.layers > 1 {
        return Ok(None);
    }
    let mut levels = Vec::with_capacity(hd.levels as usize);
    for i in 0..hd.levels {
        let (w, h) = ((hd.w >> i).max(1), (hd.h >> i).max(1));
        let want = (w.div_ceil(4) * h.div_ceil(4) * 16) as usize;
        let mut d = level(b, &hd, i)?;
        if d.len() < want {
            return Err(format!("Level {i} has too little data ({} bytes, needs {want})", d.len()));
        }
        d.truncate(want);
        levels.push(d);
        if w == 1 && h == 1 {
            break;
        }
    }
    Ok(Some(Blocks { kind, width: hd.w, height: hd.h, levels }))
}

pub fn decode_blocks(vk: u32, w: u32, h: u32, data: &[u8]) -> Result<Rgba, String> {
    let (bs, f) = block_format(vk).ok_or_else(|| format!("Compressed format vkFormat {vk} is not supported. Supported: BC1–5, BC7"))?;
    let (wu, hu) = (w as usize, h as usize);
    let need = wu.div_ceil(4) * hu.div_ceil(4) * bs;
    if data.len() < need {
        return Err(format!("Too little block data ({} bytes, needs {need})", data.len()));
    }
    let mut px = vec![0u32; wu * hu];
    f(&data[..need], wu, hu, &mut px).map_err(|e| format!("Cannot decode blocks: {e}"))?;
    let mut out = Vec::with_capacity(wu * hu * 4);
    for p in px {
        let [bb, g, r, a] = p.to_le_bytes();
        out.extend([r, g, bb, a]);
    }
    Ok(Rgba { width: w, height: h, data: out })
}

pub fn decode(b: &[u8]) -> Result<Rgba, String> {
    if is_basis(b) {
        return basis::decode(b);
    }
    let hd = head(b)?;
    let (vk, w, h, layers) = (hd.vk, hd.w, hd.h, hd.layers);
    let level: Vec<u8> = level(b, &hd, 0)?;
    let (wu, hu) = (w as usize, h as usize);
    let n = wu * hu;
    let mut out = Vec::with_capacity(n * 4);
    if let Some((bs, f)) = block_format(vk) {
        let per_layer = wu.div_ceil(4) * hu.div_ceil(4) * bs;
        if level.len() < per_layer * layers as usize {
            return Err(format!("Level 0 has too little data ({} bytes, needs {})", level.len(), per_layer * layers as usize));
        }
        let mut px = vec![0u32; n];
        f(&level[..per_layer], wu, hu, &mut px).map_err(|e| format!("Cannot decode blocks: {e}"))?;
        for p in px {
            let [bb, g, r, a] = p.to_le_bytes();
            out.extend([r, g, bb, a]);
        }
        return Ok(Rgba { width: w, height: h, data: out });
    }
    let per = match vk {
        37 | 43 | 44 | 50 => 4,
        23 | 29 => 3,
        16 | 22 => 2,
        9 | 15 => 1,
        _ => return Err(format!("Pixel format vkFormat {vk} is not supported. Supported: RGBA8 / BGRA8 / RGB8 / RG8 / R8, BC1–5, BC7")),
    };
    if level.len() < n * per {
        return Err(format!("Level 0 has too little data ({} bytes, needs {})", level.len(), n * per));
    }
    for p in level[..n * per].chunks_exact(per) {
        out.extend(match (vk, per) {
            (44 | 50, _) => [p[2], p[1], p[0], p[3]],
            (_, 4) => [p[0], p[1], p[2], p[3]],
            (_, 3) => [p[0], p[1], p[2], 255],
            (_, 2) => [p[0], p[1], 0, 255],
            _ => [p[0], p[0], p[0], 255],
        });
    }
    Ok(Rgba { width: w, height: h, data: out })
}
