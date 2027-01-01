#[link(wasm_import_module = "forge_host")]
unsafe extern "C" {
    fn run_script(code: *const u8, len: usize, failed: *mut u32) -> usize;
    fn take_text(to: *mut u8);
    fn send_frame(rgb: *const u8, width: u32, height: u32, fps: f32, count: u32) -> i32;
}

pub fn video_frame(px: &[u8], width: u32, height: u32, fps: f32, count: u32) -> bool {
    px.len() == width as usize * height as usize * 3 && unsafe { send_frame(px.as_ptr(), width, height, fps, count) != 0 }
}

pub fn run(code: &str) -> Result<String, String> {
    let mut failed = 0u32;
    let len = unsafe { run_script(code.as_ptr(), code.len(), &mut failed) };
    let mut out = vec![0u8; len];
    unsafe { take_text(out.as_mut_ptr()) };
    let text = String::from_utf8_lossy(&out).into_owned();
    if failed == 0 { Ok(text) } else { Err(text) }
}
