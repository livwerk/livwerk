pub struct Rgba {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

pub fn decode(bytes: &[u8]) -> Result<Rgba, String> {
    if crate::ktx2::is_ktx2(bytes) {
        return crate::ktx2::decode(bytes).map_err(|e| format!("KTX2 解不开:{e}"));
    }
    if crate::datamix::is(bytes) {
        return crate::datamix::decode(bytes);
    }
    let im = image::load_from_memory(bytes).map_err(|e| format!("图片解码失败:{e}"))?.to_rgba8();
    Ok(Rgba { width: im.width(), height: im.height(), data: im.into_raw() })
}

pub fn size(bytes: &[u8]) -> Result<(u32, u32), String> {
    if crate::ktx2::is_ktx2(bytes) {
        return crate::ktx2::size(bytes);
    }
    if crate::datamix::is(bytes) {
        return crate::datamix::size(bytes);
    }
    image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().map_err(|e| e.to_string())?.into_dimensions().map_err(|e| format!("图片解码失败:{e}"))
}

pub fn encode_png(im: &Rgba) -> Result<Vec<u8>, String> {
    let buf = image::RgbaImage::from_raw(im.width, im.height, im.data.clone()).ok_or("图片数据长度不对")?;
    let mut out = std::io::Cursor::new(Vec::new());
    buf.write_to(&mut out, image::ImageFormat::Png).map_err(|e| format!("PNG 编码失败:{e}"))?;
    Ok(out.into_inner())
}

pub fn encode_for(path: &str, im: &Rgba) -> Result<Vec<u8>, String> {
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    if ext != "jpg" && ext != "jpeg" {
        return encode_png(im);
    }
    let rgb: Vec<u8> = im.data.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 92).encode(&rgb, im.width, im.height, image::ExtendedColorType::Rgb8).map_err(|e| format!("JPG 编码失败:{e}"))?;
    Ok(out)
}

pub fn mip_chain(base: Rgba) -> Vec<Rgba> {
    let mut out = vec![base];
    loop {
        let p = out.last().unwrap();
        if p.width <= 1 && p.height <= 1 {
            break;
        }
        let (w, h) = ((p.width / 2).max(1), (p.height / 2).max(1));
        let mut d = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            let (y0, y1) = ((y * 2).min(p.height - 1), (y * 2 + 1).min(p.height - 1));
            for x in 0..w {
                let (x0, x1) = ((x * 2).min(p.width - 1), (x * 2 + 1).min(p.width - 1));
                let at = |xx: u32, yy: u32| ((yy * p.width + xx) * 4) as usize;
                let (a, b, c, e) = (at(x0, y0), at(x1, y0), at(x0, y1), at(x1, y1));
                let o = ((y * w + x) * 4) as usize;
                for k in 0..4 {
                    d[o + k] = ((p.data[a + k] as u32 + p.data[b + k] as u32 + p.data[c + k] as u32 + p.data[e + k] as u32 + 2) / 4) as u8;
                }
            }
        }
        out.push(Rgba { width: w, height: h, data: d });
    }
    out
}
