use super::Soup;
use super::live::Live;
use engine_core_trace::{Frame, Scene, Shot};
use std::sync::OnceLock;

static KEEP: OnceLock<std::path::PathBuf> = OnceLock::new();
static SOFT: OnceLock<()> = OnceLock::new();

type Found = OnceLock<Result<crate::Gpu, String>>;

fn open(soft: bool) -> Result<&'static crate::Gpu, String> {
    static CARD: Found = OnceLock::new();
    static PLAIN: Found = OnceLock::new();
    let cell = if soft { &PLAIN } else { &CARD };
    cell.get_or_init(|| {
        let g = pollster::block_on(crate::Gpu::open(soft))?;
        if let Some(d) = KEEP.get().filter(|_| !soft) {
            crate::pipecache::open(&g.device, &g.info, d);
        }
        Ok(g)
    })
    .as_ref()
    .map_err(Clone::clone)
}

pub(super) fn device() -> Result<&'static crate::Gpu, String> {
    if SOFT.get().is_some() {
        return open(true);
    }
    open(false).or_else(|_| open(true))
}

pub(super) fn traced() -> Result<&'static crate::Gpu, String> {
    let g = device()?;
    if !g.rays || g.info.device_type == wgpu::DeviceType::Cpu && SOFT.get().is_none() {
        return Err(format!("{} cannot trace rays fast enough", g.info.name));
    }
    Ok(g)
}

pub fn keep(dir: std::path::PathBuf) {
    let _ = KEEP.set(dir);
}

pub fn software() {
    let _ = SOFT.set(());
}

pub fn describe() -> Result<String, String> {
    device().map(|g| format!("{} [{:?}] driver {}", g.info.name, g.info.backend, g.info.driver_info))
}

pub fn render(shot: &Shot, soup: &Soup, sc: &Scene, w: u32, h: u32, spp: u32) -> Result<(Frame, u64), String> {
    let spp = spp.max(1);
    let mut live = Live::new(shot, soup, sc, w, h)?;
    live.gather(spp)?;
    Ok((live.finish()?, (w * h) as u64 * spp as u64))
}
