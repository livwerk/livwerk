use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant, SystemTime};

const KEEP: usize = 384 << 20;
const AGE: Duration = Duration::from_secs(45 * 86_400);

struct Store {
    dir: PathBuf,
    tail: String,
    small: Option<wgpu::PipelineCache>,
}

static STORE: OnceLock<Store> = OnceLock::new();
static SPENT: AtomicU64 = AtomicU64::new(0);
static TELL: OnceLock<fn(&str)> = OnceLock::new();

pub fn notify(f: fn(&str)) {
    let _ = TELL.set(f);
}

pub fn spent() -> u64 {
    SPENT.load(Relaxed)
}

fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

fn read(file: &Path) -> Option<Vec<u8>> {
    let data = std::fs::read(file).ok().filter(|d| !d.is_empty() && d.len() < KEEP)?;
    let _ = std::fs::File::options().append(true).open(file).and_then(|f| f.set_modified(SystemTime::now()));
    Some(data)
}

fn write(file: &Path, data: &[u8]) {
    let tmp = file.with_extension(format!("{}.tmp", std::process::id()));
    if std::fs::create_dir_all(file.parent().unwrap_or(Path::new("."))).is_err() || std::fs::write(&tmp, data).is_err() || std::fs::rename(&tmp, file).is_err() {
        let _ = std::fs::remove_file(tmp);
    }
}

fn store(device: &wgpu::Device, data: Option<&[u8]>) -> wgpu::PipelineCache {
    unsafe { device.create_pipeline_cache(&wgpu::PipelineCacheDescriptor { label: Some("pipelines"), data, fallback: true }) }
}

pub fn open(device: &wgpu::Device, info: &wgpu::AdapterInfo, dir: &Path) {
    let Some(key) = wgpu::util::pipeline_cache_key(info).filter(|_| device.features().contains(wgpu::Features::PIPELINE_CACHE)) else { return };
    let driver: String = info.driver_info.chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' { c } else { '-' }).collect();
    let tail = format!("{key}_{driver}");
    for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if f.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|a| a > AGE)) {
            let _ = std::fs::remove_file(f.path());
        }
    }
    let small = store(device, read(&dir.join(format!("small_{tail}"))).as_deref());
    let _ = STORE.set(Store { dir: dir.into(), tail, small: Some(small) });
}

pub fn get() -> Option<&'static wgpu::PipelineCache> {
    STORE.get().and_then(|s| s.small.as_ref())
}

pub fn flush() {
    if let Some(s) = STORE.get()
        && let Some(data) = s.small.as_ref().and_then(|c| c.get_data())
    {
        let file = s.dir.join(format!("small_{}", s.tail));
        if std::fs::metadata(&file).map_or(0, |m| m.len()) != data.len() as u64 {
            write(&file, &data);
        }
    }
}

pub fn kernel(dev: &wgpu::Device, source: String) -> wgpu::ComputePipeline {
    let file = STORE.get().map(|s| s.dir.join(format!("trace_{:016x}_{}", hash(&source), s.tail)));
    let data = file.as_deref().and_then(read);
    if data.is_none()
        && let Some(f) = TELL.get()
    {
        f("Preparing the graphics card for this kind of picture. This happens once and can take half a minute");
    }
    let t = Instant::now();
    let cache = file.as_ref().map(|_| store(dev, data.as_deref()));
    let module = dev.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("gpu_trace"), source: wgpu::ShaderSource::Wgsl(source.into()) });
    let pipe = dev.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: Some("gpu_trace"), layout: None, module: &module, entry_point: Some("main"), compilation_options: Default::default(), cache: cache.as_ref() });
    if let (Some(file), None, Some(made)) = (&file, &data, cache.and_then(|c| c.get_data())) {
        write(file, &made);
    }
    SPENT.fetch_add(t.elapsed().as_millis() as u64, Relaxed);
    pipe
}
