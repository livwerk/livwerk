use crate::stage::Tex;
use std::path::Path;

pub struct Img {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>,
    pub two_channel: bool,
}

fn u32_at(b: &[u8], o: usize) -> u32 {
    b.get(o..o + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]])).unwrap_or(0)
}

pub fn decode(bytes: &[u8], path: &Path) -> Result<Img, String> {
    if bytes.starts_with(b"DDS ") {
        return dds(bytes);
    }
    if path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("tga")) {
        return tga(bytes);
    }
    let im = engine_assets::img::decode(bytes)?;
    Ok(Img { w: im.width, h: im.height, px: im.data, two_channel: false })
}

fn dds(b: &[u8]) -> Result<Img, String> {
    if b.len() < 128 || u32_at(b, 4) != 124 {
        return Err("Incomplete DDS header".into());
    }
    let (h, w) = (u32_at(b, 12), u32_at(b, 16));
    if w == 0 || h == 0 || w > 16384 || h > 16384 {
        return Err(format!("Invalid DDS size ({w} × {h})"));
    }
    let (flags, bits) = (u32_at(b, 80), u32_at(b, 88));
    let alpha = if flags & 1 != 0 { u32_at(b, 104) } else { 0 };
    let (vk, data, two) = match &b[84..88] {
        b"DXT1" => (if flags & 1 != 0 { 133 } else { 131 }, &b[128..], false),
        b"DXT2" | b"DXT3" => (135, &b[128..], false),
        b"DXT4" | b"DXT5" => (137, &b[128..], false),
        b"ATI1" | b"BC4U" => (139, &b[128..], false),
        b"ATI2" | b"BC5U" => (141, &b[128..], true),
        b"DX10" => {
            let d = b.get(148..).ok_or("Incomplete DX10 header in the DDS")?;
            match u32_at(b, 128) {
                71 | 72 => (131, d, false),
                74 | 75 => (135, d, false),
                77 | 78 => (137, d, false),
                80 => (139, d, false),
                83 => (141, d, true),
                98 | 99 => (145, d, false),
                28 | 29 => return raw(d, w, h, 32, [0xff, 0xff00, 0xff_0000, 0xff00_0000]),
                87 | 91 => return raw(d, w, h, 32, [0xff_0000, 0xff00, 0xff, 0xff00_0000]),
                88 | 93 => return raw(d, w, h, 32, [0xff_0000, 0xff00, 0xff, 0]),
                f => return Err(format!("DDS pixel format DXGI {f} is not supported. Supported: BC1–5, BC7, RGBA8 / BGRA8")),
            }
        }
        _ if flags & 0x40 != 0 => return raw(&b[128..], w, h, bits, [u32_at(b, 92), u32_at(b, 96), u32_at(b, 100), alpha]),
        _ if flags & 0x2_0000 != 0 => return raw(&b[128..], w, h, bits, [u32_at(b, 92), u32_at(b, 92), u32_at(b, 92), alpha]),
        cc => return Err(format!("DDS compression {} is not supported. Supported: DXT1 / 3 / 5, ATI1 / ATI2, BC1–5 / BC7 with a DX10 header, uncompressed RGB(A)", String::from_utf8_lossy(cc))),
    };
    let im = engine_assets::ktx2::decode_blocks(vk, w, h, data)?;
    Ok(Img { w, h, px: im.data, two_channel: two })
}

fn raw(d: &[u8], w: u32, h: u32, bits: u32, m: [u32; 4]) -> Result<Img, String> {
    let (bpp, n) = ((bits / 8) as usize, (w * h) as usize);
    if !(1..=4).contains(&bpp) || d.len() < n * bpp {
        return Err(format!("Too little DDS data, or unsupported depth ({bits} bits)"));
    }
    let ch = |v: u32, mask: u32, none: u8| -> u8 {
        if mask == 0 {
            return none;
        }
        let sh = mask.trailing_zeros();
        (((v & mask) >> sh) as u64 * 255 / (mask >> sh) as u64) as u8
    };
    let mut px = Vec::with_capacity(n * 4);
    for p in d[..n * bpp].chunks_exact(bpp) {
        let v = p.iter().enumerate().fold(0u32, |v, (k, x)| v | (*x as u32) << (8 * k));
        px.extend([ch(v, m[0], 0), ch(v, m[1], 0), ch(v, m[2], 0), ch(v, m[3], 255)]);
    }
    Ok(Img { w, h, px, two_channel: false })
}

fn tga(b: &[u8]) -> Result<Img, String> {
    if b.len() < 18 {
        return Err("Incomplete TGA header".into());
    }
    let (idlen, cmap, kind, bits, desc) = (b[0] as usize, b[1], b[2], b[16], b[17]);
    let (w, h) = (u16::from_le_bytes([b[12], b[13]]) as usize, u16::from_le_bytes([b[14], b[15]]) as usize);
    let (bpp, gray) = ((bits / 8) as usize, matches!(kind, 3 | 11));
    if cmap != 0 || !matches!(kind, 2 | 3 | 10 | 11) || w == 0 || h == 0 || bits % 8 != 0 || !(if gray { bpp == 1 } else { bpp == 3 || bpp == 4 }) {
        return Err(format!("This TGA is not supported (type {kind}, {bits} bits, palette {cmap}). Supported: 24 / 32-bit true color and 8-bit gray, with or without RLE"));
    }
    let n = w * h;
    let mut src = b.get(18 + idlen..).ok_or("Too little TGA data")?;
    let mut raw: Vec<u8> = Vec::with_capacity(n * bpp);
    if kind >= 10 {
        while raw.len() < n * bpp {
            let (&c, rest) = src.split_first().ok_or("Too little TGA data")?;
            let cnt = (c & 0x7f) as usize + 1;
            if c & 0x80 != 0 {
                let p = rest.get(..bpp).ok_or("Too little TGA data")?;
                for _ in 0..cnt {
                    raw.extend_from_slice(p);
                }
                src = &rest[bpp..];
            } else {
                raw.extend_from_slice(rest.get(..cnt * bpp).ok_or("Too little TGA data")?);
                src = &rest[cnt * bpp..];
            }
        }
        raw.truncate(n * bpp);
    } else {
        raw.extend_from_slice(src.get(..n * bpp).ok_or("Too little TGA data")?);
    }
    let (top, mirror, has_a) = (desc & 0x20 != 0, desc & 0x10 != 0, bpp == 4 && desc & 0x0f != 0);
    let mut px = vec![0u8; n * 4];
    for y in 0..h {
        let sy = if top { y } else { h - 1 - y };
        for x in 0..w {
            let sx = if mirror { w - 1 - x } else { x };
            let p = &raw[(sy * w + sx) * bpp..][..bpp];
            let c = if gray { [p[0], p[0], p[0], 255] } else { [p[2], p[1], p[0], if has_a { p[3] } else { 255 }] };
            px[(y * w + x) * 4..][..4].copy_from_slice(&c);
        }
    }
    Ok(Img { w: w as u32, h: h as u32, px, two_channel: false })
}

pub fn fix_normal(px: &mut [u8], flip_g: bool, rebuild_b: bool) {
    for p in px.chunks_exact_mut(4) {
        if flip_g {
            p[1] = 255 - p[1];
        }
        if rebuild_b {
            let (x, y) = (p[0] as f32 / 127.5 - 1.0, p[1] as f32 / 127.5 - 1.0);
            p[2] = ((1.0 - x * x - y * y).max(0.0).sqrt() * 127.5 + 128.0).clamp(0.0, 255.0) as u8;
            p[3] = 255;
        }
    }
}

pub fn shrink(mut t: Tex, max: u32) -> Tex {
    while max > 0 && t.w.max(t.h) > max {
        t = crate::ktx::half(&t);
    }
    t
}
