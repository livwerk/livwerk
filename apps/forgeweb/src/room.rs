use std::alloc::{GlobalAlloc, Layout, System};
use std::arch::wasm32::{memory_grow, memory_size};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

const PAGE: usize = 65536;
const SPARE: usize = 32 << 20;

static SEEN: AtomicUsize = AtomicUsize::new(0);

struct Room;

#[global_allocator]
static ROOM: Room = Room;

pub fn reach(p: *mut u8, n: usize) {
    if p.is_null() || n == 0 {
        return;
    }
    let last = (p as usize + (n - 1)) / PAGE;
    for _ in 0..64 {
        if last < memory_size::<0>() {
            return;
        }
        memory_grow::<0>(0);
    }
}

fn ahead() {
    let (now, seen) = (memory_size::<0>(), SEEN.load(Relaxed));
    if now > seen && SEEN.compare_exchange(seen, now, Relaxed, Relaxed).is_ok() {
        let l = unsafe { Layout::from_size_align_unchecked(SPARE, 8) };
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            unsafe { System.dealloc(p, l) };
        }
        SEEN.fetch_max(memory_size::<0>(), Relaxed);
    }
}

unsafe impl GlobalAlloc for Room {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        ahead();
        reach(p, l.size());
        p
    }

    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }

    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        let p = unsafe { self.alloc(l) };
        if !p.is_null() {
            unsafe { p.write_bytes(0, l.size()) };
        }
        p
    }

    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let to = unsafe { self.alloc(Layout::from_size_align_unchecked(n, l.align())) };
        if !to.is_null() {
            unsafe {
                to.copy_from_nonoverlapping(p, l.size().min(n));
                self.dealloc(p, l);
            }
        }
        to
    }
}
