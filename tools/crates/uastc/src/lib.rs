use basis_universal::BasisTextureFormat;
use basis_universal::encoding::{ColorSpace, Compressor, CompressorParams};

pub struct Level<'a> {
    pub w: u32,
    pub h: u32,
    pub px: &'a [u8],
}

fn le(b: &[u8], at: usize, n: usize) -> usize {
    b[at..at + n].iter().rev().fold(0, |a, x| a << 8 | *x as usize)
}

pub fn encode(levels: &[Level], srgb: bool, quality: u32, rdo: Option<f32>, threads: u32) -> Result<Vec<Vec<u8>>, String> {
    if levels.is_empty() || levels.iter().any(|l| l.w == 0 || l.h == 0 || l.px.len() != l.w as usize * l.h as usize * 4) {
        return Err("图的宽高和像素对不上".into());
    }
    let mut p = CompressorParams::new();
    p.set_basis_format(BasisTextureFormat::UASTC4x4);
    p.set_uastc_quality_level(quality.min(basis_universal::UASTC_QUALITY_MAX));
    p.set_color_space(if srgb { ColorSpace::Srgb } else { ColorSpace::Linear });
    p.set_generate_mipmaps(false);
    p.set_rdo_uastc(rdo);
    p.set_print_status_to_stdout(false);
    for (i, l) in levels.iter().enumerate() {
        p.source_image_mut(i as u32).init(l.px, l.w, l.h, 4);
    }
    let mut c = Compressor::new(threads.max(1));
    unsafe {
        if !c.init(&p) {
            return Err("UASTC 编码器起不来".into());
        }
        c.process().map_err(|e| format!("UASTC 压不了:{e:?}"))?;
    }
    let b = c.basis_file();
    if b.len() < 77 {
        return Err("UASTC 编码器没给东西".into());
    }
    let (slices, at) = (le(b, 14, 3), le(b, 65, 4));
    let mut out = vec![Vec::new(); levels.len()];
    for k in 0..slices {
        let d = at + k * 23;
        let (image, off, len) = (le(b, d, 3), le(b, d + 13, 4), le(b, d + 17, 4));
        if let Some(o) = out.get_mut(image) {
            *o = b.get(off..off + len).ok_or("UASTC 的切片越界")?.to_vec();
        }
    }
    let whole = levels.iter().zip(&out).all(|(l, o)| o.len() == l.w.div_ceil(4) as usize * l.h.div_ceil(4) as usize * 16);
    if whole { Ok(out) } else { Err("UASTC 压出来的大小不对".into()) }
}
