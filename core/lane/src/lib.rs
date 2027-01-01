use std::cell::Cell;
use std::sync::atomic::{AtomicU32, Ordering};

const STEADY: u32 = 90;
const SMOOTH: f64 = 0.06;
const EACH: u64 = 2 << 30;

static BEATS: AtomicU32 = AtomicU32::new(0);
static BUSY: AtomicU32 = AtomicU32::new(0);
thread_local!(static BACK: Cell<bool> = const { Cell::new(false) });

pub fn beat(dt: f64) {
    BEATS.store(if dt < SMOOTH { BEATS.load(Ordering::Relaxed).saturating_add(1) } else { 0 }, Ordering::Relaxed);
}

pub fn steady() -> bool {
    BEATS.load(Ordering::Relaxed) >= STEADY
}

pub fn is_back() -> bool {
    BACK.get()
}

pub fn back() {
    let low = steady();
    if BACK.replace(low) != low {
        os::set(-(low as i32), None);
    }
}

pub fn follow(back_too: bool) {
    if back_too && !BACK.replace(true) {
        os::set(-1, None);
    }
}

pub fn lead() {
    os::set(1, Some(false));
}

pub fn detach_streams() {
    os::detach_streams();
}

pub struct Berth(());

pub fn berth() -> Berth {
    loop {
        let n = BUSY.load(Ordering::Relaxed);
        if n > 0 && os::room() < EACH * (n as u64 + 1) {
            std::thread::sleep(std::time::Duration::from_millis(10));
        } else if BUSY.compare_exchange(n, n + 1, Ordering::Relaxed, Ordering::Relaxed).is_ok() {
            return Berth(());
        }
    }
}

impl Drop for Berth {
    fn drop(&mut self) {
        BUSY.fetch_sub(1, Ordering::Relaxed);
    }
}

pub struct Job(Option<(String, std::time::Instant)>);

pub fn job(name: impl FnOnce() -> String) -> Job {
    back();
    Job((cfg!(not(target_arch = "wasm32")) && std::env::var_os("LIVWERK_SLOW").is_some()).then(|| {
        let name = name();
        eprintln!("SLOW job {name} begin");
        (name, std::time::Instant::now())
    }))
}

impl Drop for Job {
    fn drop(&mut self) {
        if let Some((name, t)) = &self.0 {
            eprintln!("SLOW job {name} {} ms", t.elapsed().as_millis());
        }
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod os {
    #[repr(C)]
    struct Throttle {
        version: u32,
        control: u32,
        state: u32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct Memory {
        length: u32,
        load: u32,
        sizes: [u64; 7],
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThread() -> isize;
        fn GetStdHandle(which: u32) -> isize;
        fn SetHandleInformation(handle: isize, mask: u32, flags: u32) -> i32;
        fn SetThreadPriority(thread: isize, priority: i32) -> i32;
        fn GlobalMemoryStatusEx(info: *mut Memory) -> i32;
        fn SetThreadInformation(thread: isize, class: i32, info: *const Throttle, size: u32) -> i32;
    }

    pub fn detach_streams() {
        for which in [-10i32, -11, -12] {
            unsafe { SetHandleInformation(GetStdHandle(which as u32), 1, 0) };
        }
    }

    pub fn room() -> u64 {
        let mut m = Memory { length: size_of::<Memory>() as u32, ..Default::default() };
        if unsafe { GlobalMemoryStatusEx(&mut m) } == 0 { u64::MAX } else { m.sizes[3] }
    }

    pub fn set(priority: i32, eco: Option<bool>) {
        unsafe {
            let me = GetCurrentThread();
            SetThreadPriority(me, priority);
            if let Some(eco) = eco {
                let t = Throttle { version: 1, control: 1, state: eco as u32 };
                SetThreadInformation(me, 3, &t, size_of::<Throttle>() as u32);
            }
        }
    }
}

#[cfg(not(windows))]
mod os {
    pub fn detach_streams() {}

    pub fn room() -> u64 {
        u64::MAX
    }

    pub fn set(_: i32, _: Option<bool>) {}
}
