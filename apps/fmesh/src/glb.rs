use engine_assets::{crew, load_glb, scenery_from, shared};
use std::path::Path;
use std::time::Instant;

pub fn lend(dir: &Path) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        shared::put_path(&e.file_name().to_string_lossy(), e.path());
    }
}

pub fn run(files: &[&Path], pictures: &Path, cache: &Path, own: bool, times: usize) -> Result<(), String> {
    for f in files {
        let (mut read, mut best) = (f64::MAX, f64::MAX);
        let mut len = 0;
        for _ in 0..times {
            lend(pictures);
            let t = Instant::now();
            let bytes = std::fs::read(f).map_err(|e| format!("{}:{e}", f.display()))?;
            read = read.min(t.elapsed().as_secs_f64() * 1e3);
            len = bytes.len();
            let t = Instant::now();
            let go = || load_glb(&bytes).and_then(|m| scenery_from::base_leveled(&m.spread(false), !own, own, None, scenery_from::CAP_ERR, Some(cache), || 0.0).map(drop));
            if len >= 64 << 20 { go()? } else { crew::solo(go)? }
            best = best.min(t.elapsed().as_secs_f64() * 1e3);
        }
        println!("GLB {} {} KB 读盘 {read:.1} 解析 {best:.1} ms", f.file_stem().unwrap_or_default().to_string_lossy(), len >> 10);
    }
    Ok(())
}
