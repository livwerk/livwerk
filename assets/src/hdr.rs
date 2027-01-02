#[derive(Clone, Debug, PartialEq)]
pub struct HdrImage {
    pub width: usize,
    pub height: usize,
    pub rgb: Vec<[f32; 3]>,
}

pub fn is_hdr(bytes: &[u8]) -> bool {
    bytes.starts_with(b"#?RADIANCE") || bytes.starts_with(b"#?RGBE")
}

fn rgbe(p: [u8; 4]) -> [f32; 3] {
    if p[3] == 0 {
        return [0.0; 3];
    }
    let f = 2f32.powi(p[3] as i32 - 136);
    [p[0] as f32 * f, p[1] as f32 * f, p[2] as f32 * f]
}

pub fn parse_hdr(bytes: &[u8]) -> Result<HdrImage, String> {
    if !is_hdr(bytes) {
        return Err("Not a Radiance .hdr file (it does not start with #?RADIANCE)".to_string());
    }
    let mut at = 0;
    let mut line = || -> Option<&[u8]> {
        let end = at + bytes[at..].iter().position(|b| *b == b'\n')?;
        let l = &bytes[at..end];
        at = end + 1;
        Some(l)
    };
    let mut format_ok = false;
    loop {
        let l = line().ok_or("The file ends inside the header")?;
        if l.is_empty() {
            break;
        }
        format_ok |= l == b"FORMAT=32-bit_rle_rgbe";
    }
    if !format_ok {
        return Err("Only .hdr with FORMAT=32-bit_rle_rgbe is supported".to_string());
    }
    let res = String::from_utf8_lossy(line().ok_or("The line with the resolution is missing")?).to_string();
    let w: Vec<&str> = res.split_whitespace().collect();
    let (height, width) = match w[..] {
        ["-Y", h, "+X", x] => (h.parse::<usize>().map_err(|_| format!("Invalid resolution: {res}"))?, x.parse::<usize>().map_err(|_| format!("Invalid resolution: {res}"))?),
        _ => return Err(format!("Only the order \"-Y height +X width\" is supported (top to bottom, left to right), the file has {res:?}")),
    };
    if width == 0 || height == 0 || width > 1 << 15 || height > 1 << 15 {
        return Err(format!("Invalid image size: {width} × {height}"));
    }
    let data = &bytes[at..];
    let mut rgb = Vec::with_capacity(width * height);
    let mut p = 0;
    let short = || "Too little pixel data".to_string();
    let mut row = vec![[0u8; 4]; width];
    for _ in 0..height {
        let head = data.get(p..p + 4).ok_or_else(short)?;
        if (8..1 << 15).contains(&width) && head[0] == 2 && head[1] == 2 && (head[2] as usize) << 8 | head[3] as usize == width {
            p += 4;
            for c in 0..4 {
                let mut x = 0;
                while x < width {
                    let n = *data.get(p).ok_or_else(short)? as usize;
                    p += 1;
                    if n > 128 {
                        let v = *data.get(p).ok_or_else(short)?;
                        p += 1;
                        let end = x + (n - 128);
                        if end > width {
                            return Err("A run goes past the end of a row".to_string());
                        }
                        row[x..end].iter_mut().for_each(|px| px[c] = v);
                        x = end;
                    } else {
                        if n == 0 || x + n > width {
                            return Err("A run goes past the end of a row".to_string());
                        }
                        let src = data.get(p..p + n).ok_or_else(short)?;
                        row[x..x + n].iter_mut().zip(src).for_each(|(px, v)| px[c] = *v);
                        (p, x) = (p + n, x + n);
                    }
                }
            }
        } else {
            let src = data.get(p..p + 4 * width).ok_or_else(short)?;
            row.iter_mut().zip(src.chunks_exact(4)).for_each(|(px, s)| *px = [s[0], s[1], s[2], s[3]]);
            p += 4 * width;
        }
        rgb.extend(row.iter().map(|px| rgbe(*px)));
    }
    Ok(HdrImage { width, height, rgb })
}

