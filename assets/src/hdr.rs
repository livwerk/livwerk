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
        return Err("不是 Radiance 的 .hdr(开头不是 #?RADIANCE)".to_string());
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
        let l = line().ok_or("文件头没完就断了")?;
        if l.is_empty() {
            break;
        }
        format_ok |= l == b"FORMAT=32-bit_rle_rgbe";
    }
    if !format_ok {
        return Err("只认 FORMAT=32-bit_rle_rgbe 的 .hdr".to_string());
    }
    let res = String::from_utf8_lossy(line().ok_or("缺分辨率那一行")?).to_string();
    let w: Vec<&str> = res.split_whitespace().collect();
    let (height, width) = match w[..] {
        ["-Y", h, "+X", x] => (h.parse::<usize>().map_err(|_| format!("分辨率不对:{res}"))?, x.parse::<usize>().map_err(|_| format!("分辨率不对:{res}"))?),
        _ => return Err(format!("只认 \"-Y 高 +X 宽\" 这种行序(从上到下、从左到右),文件里是 {res:?}")),
    };
    if width == 0 || height == 0 || width > 1 << 15 || height > 1 << 15 {
        return Err(format!("图的尺寸不对:{width} × {height}"));
    }
    let data = &bytes[at..];
    let mut rgb = Vec::with_capacity(width * height);
    let mut p = 0;
    let short = || "像素数据不够".to_string();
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
                            return Err("游程超出一行".to_string());
                        }
                        row[x..end].iter_mut().for_each(|px| px[c] = v);
                        x = end;
                    } else {
                        if n == 0 || x + n > width {
                            return Err("游程超出一行".to_string());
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

pub fn write_hdr(img: &HdrImage) -> Vec<u8> {
    let mut out = format!("#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y {} +X {}\n", img.height, img.width).into_bytes();
    for c in &img.rgb {
        let m = c[0].max(c[1]).max(c[2]);
        if m < 1e-32 {
            out.extend_from_slice(&[0; 4]);
            continue;
        }
        let e = m.log2().floor() as i32 + 1;
        let f = 2f32.powi(8 - e);
        out.extend_from_slice(&[(c[0] * f).min(255.0) as u8, (c[1] * f).min(255.0) as u8, (c[2] * f).min(255.0) as u8, (e + 128) as u8]);
    }
    out
}
