use super::Soup;
use super::live::Live;
use engine_core_trace::{Frame, Scene, Shot};
use std::sync::OnceLock;

static DEV: OnceLock<Result<crate::Gpu, String>> = OnceLock::new();

pub(super) fn device() -> Result<&'static crate::Gpu, String> {
    DEV.get_or_init(||pollster::block_on(crate::Gpu::headless())).as_ref().map_err(Clone::clone)
}

pub fn describe() -> Result<String, String> {
    device().map(|g| format!("{} [{:?}] 驱动 {}", g.info.name, g.info.backend, g.info.driver_info))
}

pub fn render(shot: &Shot, soup: &Soup, sc: &Scene, w: u32, h: u32, spp: u32) -> Result<(Frame, u64), String> {
    let spp = spp.max(1);
    let mut live = Live::new(shot, soup, sc, w, h)?;
    live.gather(spp)?;
    Ok((live.finish()?, (w * h) as u64 * spp as u64))
}
