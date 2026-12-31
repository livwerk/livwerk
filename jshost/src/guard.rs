use std::alloc::Layout;
use std::cell::RefCell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

const OUTSIDE: u64 = u64::MAX;

static ROOM: AtomicUsize = AtomicUsize::new(usize::MAX);
static HELD: AtomicUsize = AtomicUsize::new(0);

unsafe extern "C" fn zeroed(_: &(), len: usize) -> *mut c_void {
    take(len, true)
}

unsafe extern "C" fn plain(_: &(), len: usize) -> *mut c_void {
    take(len, false)
}

unsafe extern "C" fn free(_: &(), data: *mut c_void, len: usize) {
    if !data.is_null() && len > 0 {
        HELD.fetch_sub(len, Relaxed);
        unsafe { std::alloc::dealloc(data as *mut u8, Layout::from_size_align_unchecked(len, 16)) }
    }
}

unsafe extern "C" fn done(_: *const ()) {}

fn take(len: usize, zero: bool) -> *mut c_void {
    let Ok(l) = Layout::from_size_align(len.max(1), 16) else { return std::ptr::null_mut() };
    if HELD.fetch_add(len, Relaxed).saturating_add(len) > ROOM.load(Relaxed) {
        HELD.fetch_sub(len, Relaxed);
        return std::ptr::null_mut();
    }
    let p = unsafe { if zero { std::alloc::alloc_zeroed(l) } else { std::alloc::alloc(l) } };
    if p.is_null() {
        HELD.fetch_sub(len, Relaxed);
    }
    p as *mut c_void
}

pub(crate) fn allocator() -> v8::UniqueRef<v8::Allocator> {
    static TABLE: v8::RustAllocatorVtable<()> = v8::RustAllocatorVtable { allocate: zeroed, allocate_uninitialized: plain, free, drop: done };
    unsafe { v8::new_rust_allocator(std::ptr::NonNull::<()>::dangling().as_ptr(), &TABLE) }
}

#[derive(Clone, Debug, Default)]
pub struct Stuck {
    pub memory: bool,
    pub stack: Vec<(String, usize)>,
}

type Tell = fn(&Stuck) -> String;

pub(crate) struct Watch {
    born: Instant,
    since: AtomicU64,
    spent: AtomicU64,
    limit: u64,
    over: AtomicBool,
    full: AtomicBool,
    tell: Tell,
    why: Mutex<Option<String>>,
    handle: v8::IsolateHandle,
}

pub(crate) struct Home(pub(crate) v8::Global<v8::Context>);

pub(crate) struct Watched(pub(crate) Arc<Watch>);

thread_local! {
    static HERE: RefCell<Weak<Watch>> = const { RefCell::new(Weak::new()) };
}

impl Watch {
    fn now(&self) -> u64 {
        self.born.elapsed().as_millis() as u64
    }

    pub(crate) fn enter(&self) {
        self.spent.store(0, Relaxed);
        self.since.store(self.now(), Relaxed);
    }

    pub(crate) fn leave(&self) {
        self.since.store(OUTSIDE, Relaxed);
    }

    pub(crate) fn pause(&self) {
        let s = self.since.swap(OUTSIDE, Relaxed);
        if s != OUTSIDE {
            self.spent.fetch_add(self.now().saturating_sub(s), Relaxed);
        }
    }

    pub(crate) fn go(&self, real: bool) {
        if real {
            self.spent.store(0, Relaxed);
        }
        self.since.store(self.now(), Relaxed);
    }

    fn late(&self) -> bool {
        let s = self.since.load(Relaxed);
        s != OUTSIDE && self.spent.load(Relaxed) + self.now().saturating_sub(s) > self.limit
    }

    pub(crate) fn why(&self) -> Option<String> {
        self.over.store(false, Relaxed);
        self.full.store(false, Relaxed);
        self.why.lock().unwrap_or_else(|e| e.into_inner()).take()
    }
}

fn stack(raw: v8::UnsafeRawIsolatePtr) -> Vec<(String, usize)> {
    let mut raw = raw;
    let isolate = unsafe { v8::Isolate::ref_from_raw_isolate_ptr_mut(&mut raw) };
    let Some(home) = isolate.get_slot::<Home>().map(|h| h.0.clone()) else { return Vec::new() };
    v8::scope!(let scope, isolate);
    let context = v8::Local::new(scope, home);
    let scope = &mut v8::ContextScope::new(scope, context);
    let Some(l) = v8::StackTrace::current_stack_trace(scope, 40) else { return Vec::new() };
    (0..l.get_frame_count()).filter_map(|i| {
        let f = l.get_frame(scope, i)?;
        Some((f.get_script_name(scope)?.to_rust_string_lossy(scope), f.get_line_number()))
    }).collect()
}

unsafe extern "C" fn stop(raw: v8::UnsafeRawIsolatePtr, data: *mut c_void) {
    let w = unsafe { &*(data as *const Watch) };
    let memory = w.full.load(Relaxed);
    if !memory && !w.late() {
        w.over.store(false, Relaxed);
        return;
    }
    let text = (w.tell)(&Stuck { memory, stack: stack(raw) });
    *w.why.lock().unwrap_or_else(|e| e.into_inner()) = Some(text);
    w.handle.terminate_execution();
}

unsafe extern "C" fn near(data: *mut c_void, now: usize, _: usize) -> usize {
    let w = unsafe { &*(data as *const Watch) };
    if !w.full.swap(true, Relaxed) {
        w.handle.request_interrupt(stop, data);
    }
    now + (512 << 20)
}

unsafe extern "C" fn burst(_: *const std::ffi::c_char, _: &v8::OomDetails) {
    let w = HERE.with(|h| h.try_borrow().ok().and_then(|h| h.upgrade()));
    if let Some(w) = w
        && !w.over.swap(true, Relaxed)
    {
        let raw = RAW.with(|r| r.get());
        let l = raw.map(stack).unwrap_or_default();
        eprintln!("✗ {}", (w.tell)(&Stuck { memory: true, stack: l }));
    }
    std::process::exit(1);
}

thread_local! {
    static RAW: std::cell::Cell<Option<v8::UnsafeRawIsolatePtr>> = const { std::cell::Cell::new(None) };
}

pub(crate) fn guard(isolate: &mut v8::OwnedIsolate, limit: Duration, room: usize, tell: Tell) {
    let w = Arc::new(Watch { born: Instant::now(), since: AtomicU64::new(OUTSIDE), spent: AtomicU64::new(0), limit: limit.as_millis() as u64, over: AtomicBool::new(false), full: AtomicBool::new(false), tell, why: Mutex::new(None), handle: isolate.thread_safe_handle() });
    ROOM.store(room, Relaxed);
    isolate.set_slot(Watched(w.clone()));
    isolate.add_near_heap_limit_callback(near, Arc::as_ptr(&w) as *mut c_void);
    isolate.set_oom_error_handler(burst);
    RAW.with(|r| r.set(Some(unsafe { isolate.as_raw_isolate_ptr() })));
    HERE.with(|h| *h.borrow_mut() = Arc::downgrade(&w));
    let w = Arc::downgrade(&w);
    let _ = std::thread::Builder::new().name("js-guard".into()).spawn(move || {
        loop {
            std::thread::sleep(Duration::from_millis(200));
            let Some(w) = w.upgrade() else { return };
            if w.late() && !w.over.swap(true, Relaxed) {
                w.handle.request_interrupt(stop, Arc::as_ptr(&w) as *mut c_void);
            }
        }
    });
}
