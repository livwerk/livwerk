use engine_core_base::srgb;

pub fn srgb8(c: f32) -> u8 {
    srgb::to_byte(c)
}

pub fn linear(b: u8) -> f32 {
    srgb::to_linear(b)
}

pub fn unorm8(x: f32) -> u8 {
    let x = if x.is_nan() || x <= 0.0 { 0.0 } else if x >= 1.0 { 1.0 } else { x };
    let v = x * 255.0 + 0.5;
    if v >= 255.0 { 255 } else { v as u8 }
}

pub fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

pub fn hex(c: u32) -> [f32; 3] {
    [linear((c >> 16) as u8), linear((c >> 8) as u8), linear(c as u8)]
}
