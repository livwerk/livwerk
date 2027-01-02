use super::{BlockKind, Blocks, family};
use crate::img::Rgba;
use basisu::{DecodeFlags, TargetFormat, Transcoder};

fn bad(e: basisu::Error) -> String {
    format!("Cannot convert Basis Universal: {e:?}")
}

fn open(b: &[u8]) -> Result<Transcoder<'_>, String> {
    let t = Transcoder::new(b).map_err(bad)?;
    if t.is_video() || t.face_count() > 1 {
        return Err("Basis Universal is supported only for flat textures (no video or cube maps)".into());
    }
    Ok(t)
}

pub(super) fn check(b: &[u8]) -> Result<(), String> {
    open(b).map(|_| ())
}

pub(super) fn decode(b: &[u8]) -> Result<Rgba, String> {
    let t = open(b)?;
    let (width, height) = t.base_dimensions();
    let data = t.transcode(0, TargetFormat::Rgba32, DecodeFlags::NONE).map_err(bad)?;
    if data.len() != (width * height * 4) as usize {
        return Err(format!("Basis Universal gave {} bytes, expected {}", data.len(), width * height * 4));
    }
    Ok(Rgba { width, height, data })
}

pub(super) fn blocks(b: &[u8]) -> Result<Option<Blocks>, String> {
    let (kind, target) = match family() {
        Some(BlockKind::Bc7) => (BlockKind::Bc7, TargetFormat::Bc7Rgba),
        Some(BlockKind::Astc) => (BlockKind::Astc, TargetFormat::Astc4x4Rgba),
        Some(BlockKind::Etc2) => (BlockKind::Etc2, TargetFormat::Etc2Rgba),
        _ => return Ok(None),
    };
    let t = open(b)?;
    let (width, height) = t.base_dimensions();
    let levels = (0..t.level_count()).map(|l| t.transcode(l, target, DecodeFlags::NONE).map_err(bad)).collect::<Result<Vec<_>, _>>()?;
    Ok(Some(Blocks { kind, width, height, levels }))
}
