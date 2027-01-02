pub fn rows<T: Send>(h: u32, f: &(dyn Fn(u32) -> T + Sync)) -> Vec<T> {
    engine_core_trace::par::rows(h, 0, f)
}

pub fn rows_if<T: Send>(many: bool, h: u32, f: &(dyn Fn(u32) -> T + Sync)) -> Vec<T> {
    if many { rows(h, f) } else { (0..h).map(f).collect() }
}
