use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const KEEP: usize = 384 << 20;

struct Store {
    cache: wgpu::PipelineCache,
    file: PathBuf,
}

static STORE: OnceLock<Store> = OnceLock::new();

pub fn open(device: &wgpu::Device, info: &wgpu::AdapterInfo, dir: &Path) {
    let Some(key) = wgpu::util::pipeline_cache_key(info).filter(|_| device.features().contains(wgpu::Features::PIPELINE_CACHE)) else { return };
    let file = dir.join(format!("trace_{key}"));
    let data = std::fs::read(&file).ok().filter(|d| d.len() < KEEP);
    let cache = unsafe { device.create_pipeline_cache(&wgpu::PipelineCacheDescriptor { label: Some("pipelines"), data: data.as_deref(), fallback: true }) };
    let _ = STORE.set(Store { cache, file });
}

pub fn get() -> Option<&'static wgpu::PipelineCache> {
    STORE.get().map(|s| &s.cache)
}

pub fn flush() {
    let Some(s) = STORE.get() else { return };
    let Some(data) = s.cache.get_data() else { return };
    let tmp = s.file.with_extension(format!("{}.tmp", std::process::id()));
    let done = s.file.parent().is_none_or(|d| std::fs::create_dir_all(d).is_ok()) && std::fs::write(&tmp, data).is_ok() && std::fs::rename(&tmp, &s.file).is_ok();
    if !done {
        let _ = std::fs::remove_file(tmp);
    }
}
