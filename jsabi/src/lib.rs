use std::ffi::c_void;
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Held {
    pub ptr: *mut c_void,
    pub drop: unsafe extern "C" fn(ptr: *mut c_void),
}

pub const NUMS_NONE: u32 = 0;
pub const NUMS_F32: u32 = 1;
pub const NUMS_F64: u32 = 2;
pub const NUMS_I32: u32 = 3;
