use crate::fm;

pub fn to_linear(c: u8) -> f32 {
    let x = c as f32 / 255.0;
    if x <= 0.04045 { x / 12.92 } else { fm::powf((x + 0.055) / 1.055, 2.4) }
}

pub fn to_srgb(x: f32) -> f32 {
    let x = fm::clampf(x, 0.0, 1.0);
    if x <= 0.003_130_8 { x * 12.92 } else { 1.055 * fm::powf(x, 1.0 / 2.4) - 0.055 }
}

pub fn to_byte_slow(x: f32) -> u8 {
    if x.is_nan() { return 0; }
    (to_srgb(x) * 255.0 + 0.5) as u8
}

const FIRST: u32 = 0x3b4d_8000;
const SHIFT: u32 = 15;
const CELLS: usize = ((0x3f80_0000 - FIRST) >> SHIFT) as usize;

#[derive(Clone, Copy)]
struct Step {
    lo: f32,
    hi: f32,
    below: u8,
    above: u8,
}

fn steps() -> &'static [Step; CELLS] {
    static STEPS: std::sync::OnceLock<Box<[Step; CELLS]>> = std::sync::OnceLock::new();
    STEPS.get_or_init(|| Box::new(core::array::from_fn(|i| {
        let (a, b) = (FIRST + ((i as u32) << SHIFT), FIRST + ((i as u32 + 1) << SHIFT));
        let at = |k: u32| to_byte_slow(f32::from_bits(k));
        let (below, above) = (at(a - 8), at(b + 8));
        if below == above {
            return Step { lo: 2.0, hi: 2.0, below, above };
        }
        let (mut l, mut h) = (a - 8, b + 8);
        while h - l > 1 {
            let m = (l + h) / 2;
            if at(m) == below { l = m } else { h = m }
        }
        let edge = f32::from_bits(h);
        Step { lo: edge * 0.999_99, hi: edge * 1.000_01, below, above }
    })))
}

pub fn to_byte(x: f32) -> u8 {
    let k = x.to_bits();
    if !(FIRST..0x3f7f_f000).contains(&k) {
        return to_byte_slow(x);
    }
    let s = &steps()[((k - FIRST) >> SHIFT) as usize];
    if x < s.lo { s.below } else if x > s.hi { s.above } else { to_byte_slow(x) }
}

pub fn lut() -> &'static [f32; 256] {
    static LUT: std::sync::OnceLock<[f32; 256]> = std::sync::OnceLock::new();
    LUT.get_or_init(|| core::array::from_fn(|i| to_linear(i as u8)))
}
