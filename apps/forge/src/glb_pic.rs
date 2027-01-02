use crate::digest::{Hash, Sink};
use crate::glb_out::{Out, Save, reuse};
use std::sync::Arc;
use crate::ktx::{Format, write_cover};
use crate::stage::{Alpha, Stage, Tex};
use engine_api::{ApiError, Value, json};
use std::collections::BTreeSet;

pub const BAKED: &str = ".baked.";

#[derive(Clone, Copy, PartialEq)]
pub enum Pic {
    Png,
    Jpg,
    Ktx2,
}

fn bad(e: String) -> ApiError {
    ApiError::new("internal", e)
}

fn png(t: &Tex) -> Result<Vec<u8>, ApiError> {
    engine_assets::img::encode_png(&engine_assets::img::Rgba { width: t.w, height: t.h, data: t.px.clone() }).map_err(bad)
}

fn jpeg(t: &Tex, quality: u8) -> Result<Vec<u8>, ApiError> {
    let rgb: Vec<u8> = t.px.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
    let mut out = Vec::new();
    let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality);
    image::ImageEncoder::write_image(enc, &rgb, t.w, t.h, image::ExtendedColorType::Rgb8).map_err(|e| bad(format!("Cannot encode JPEG: {e}")))?;
    Ok(out)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Own,
    Orm,
    Way,
}

fn plain(name: &str) -> (&str, Kind) {
    name.strip_suffix("#orm").map(|n| (n, Kind::Orm)).or_else(|| name.strip_suffix("#way").map(|n| (n, Kind::Way))).unwrap_or((name, Kind::Own))
}

pub fn source(name: &str) -> &str {
    plain(name).0
}

fn across(g: u8) -> [u8; 4] {
    let x = g as f32 / 127.5 - 1.0;
    [g, ((1.0 - (1.0 - x * x).max(0.0).sqrt()) * 127.5 + 0.5) as u8, 255, 255]
}

struct Job {
    tex: std::sync::Arc<Tex>,
    sum: u128,
    as_: Kind,
    cut: Option<f32>,
    normal: bool,
    loose: bool,
}

fn job(st: &Stage, name: &str, Save { cover, loose, .. }: &Save) -> Result<Job, ApiError> {
    let (own, as_) = plain(name);
    st.tex(own)?;
    let cut = if !*cover { None } else { st.mats.values().find_map(|m| match m.alpha { Alpha::Mask(c) if m.base_tex.as_deref() == Some(name) => Some(c), _ => None }) };
    Ok(Job { tex: st.texs[own].clone(), sum: st.texs.digest_of(own).unwrap_or_default(), as_, cut, normal: st.mats.values().any(|m| m.normal_tex.as_deref() == Some(name)), loose: *loose && name.contains(BAKED) })
}

type Made = (Arc<Vec<u8>>, &'static str, Option<&'static str>);

fn kept(j: &Job, pic: Pic, store: Option<&crate::keep::Keep>) -> Result<Made, ApiError> {
    let Some(k) = store else { return made(j, pic) };
    let mut h = Hash::default();
    k.stamp(&mut h);
    h.text(&format!("{}{}{}{}", match j.as_ { Kind::Own => "false", Kind::Orm => "true", Kind::Way => "way2" }, j.normal, pic == Pic::Jpg, if j.loose { "loose" } else { "" }));
    if matches!(pic, Pic::Ktx2) {
        h.text(&format!("{} {:?}", false, j.cut));
    }
    h.bytes(&j.sum.to_le_bytes());
    let key = h.end();
    if let Some(b) = reuse::load(k, ("p", key)) {
        let (mime, ext) = if b.starts_with(&[0xab, b'K', b'T', b'X']) { ("image/ktx2", Some("KHR_texture_basisu")) } else { (if b.starts_with(&[0xff, 0xd8]) { "image/jpeg" } else { "image/png" }, None) };
        return Ok((b, mime, ext));
    }
    let x = made(j, pic)?;
    reuse::save(k, ("p", key), x.0.clone());
    Ok(x)
}

pub fn one(st: &Stage, name: &str, save: &Save) -> Result<(Arc<Vec<u8>>, &'static str, Option<&'static str>), ApiError> {
    kept(&job(st, name, save)?, save.pic, crate::keep::shared().as_ref())
}

fn made(j: &Job, pic: Pic) -> Result<Made, ApiError> {
    let other;
    let t = match j.as_ {
        Kind::Own => j.tex.as_ref(),
        _ => {
            let read = |p: &[u8]| if j.as_ == Kind::Orm { engine_assets::datamap::to_mr([p[0], p[1], p[2], p[3]]) } else { across(p[1]) };
            other = Tex { w: j.tex.w, h: j.tex.h, px: j.tex.px.chunks_exact(4).flat_map(read).collect(), srgb: false };
            &other
        }
    };
    let block = match pic {
        Pic::Ktx2 => Some((Format::Uastc, "KHR_texture_basisu")),
        _ => None,
    };
    if let Some((f, ext)) = block.filter(|_| t.w % 4 == 0 && t.h % 4 == 0) {
        return Ok((Arc::new(write_cover(t, f, true, true, j.cut).map_err(bad)?), "image/ktx2", Some(ext)));
    }
    let loose = j.loose && pic == Pic::Png;
    let lossy = (pic == Pic::Jpg || loose) && j.as_ != Kind::Way && t.w * t.h >= 256 * 256 && t.px.chunks_exact(4).all(|p| p[3] == 255);
    if lossy {
        let small = jpeg(t, if j.normal { 94 } else { 88 })?;
        let exact = if loose { Some(png(t)?).filter(|b| b.len() < small.len() * 3 / 2) } else { None };
        return Ok(exact.map_or((Arc::new(small), "image/jpeg", None), |b| (Arc::new(b), "image/png", None)));
    }
    Ok((Arc::new(png(t)?), "image/png", None))
}

pub struct Pictures {
    pub textures: Vec<Value>,
    pub images: Vec<Value>,
    pub end: usize,
    pub data: Vec<Arc<Vec<u8>>>,
}

pub fn write(st: &Stage, o: &mut Out, names: &[String], save: &Save, used: &mut BTreeSet<&'static str>) -> Result<Pictures, ApiError> {
    let mut end = o.bin.len();
    let mut data = Vec::with_capacity(names.len());
    let (mut textures, mut images) = (Vec::new(), Vec::new());
    let store = if names.is_empty() { None } else { crate::keep::shared() };
    let at_once = if matches!(save.pic, Pic::Png | Pic::Jpg) { 12 } else { 1 };
    for (k, some) in names.chunks(at_once).enumerate() {
        let jobs = some.iter().map(|n| job(st, n, save)).collect::<Result<Vec<_>, _>>()?;
        let done = if at_once > 1 { crate::par::rows(jobs.len() as u32, &|i| kept(&jobs[i as usize], save.pic, store.as_ref())) } else { jobs.iter().map(|j| kept(j, save.pic, store.as_ref())).collect() };
        for (i, x) in done.into_iter().enumerate() {
            let (bytes, mime, ext) = x?;
            let view = o.views.len();
            end = end.next_multiple_of(4);
            o.views.push(json!({"buffer": 0, "byteOffset": end, "byteLength": bytes.len()}));
            end += bytes.len();
            data.push(bytes);
            images.push(json!({"name": some[i], "bufferView": view, "mimeType": mime}));
            let at = k * at_once + i;
            textures.push(match ext {
                Some(e) => json!({"sampler": 0, "extensions": {e: {"source": at}}}),
                None => json!({"source": at, "sampler": 0}),
            });
            used.extend(ext);
        }
    }
    Ok(Pictures { textures, images, end, data })
}
