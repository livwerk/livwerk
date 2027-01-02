use std::alloc::{GlobalAlloc, Layout, System};
use std::arch::wasm32::{memory_grow, memory_size};

const PAGE: usize = 65536;

struct Room;

#[global_allocator]
static ROOM: Room = Room;

pub fn reach(p: *mut u8, n: usize) {
    if !p.is_null() && n > 0 && (p as usize + (n - 1)) / PAGE >= memory_size::<0>() {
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
}
