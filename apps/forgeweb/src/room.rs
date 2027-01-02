use std::alloc::{GlobalAlloc, Layout, System};
use std::arch::wasm32::{memory_grow, memory_size};

const PAGE: usize = 65536;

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

unsafe impl GlobalAlloc for Room {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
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
