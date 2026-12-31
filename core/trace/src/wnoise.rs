use engine_core_base::fm;
use engine_core_mesh::v::*;

pub fn ihash(a: i32, b: i32, c: i32) -> f32 {
    let mut h = (a as u32).wrapping_mul(0x8da6_b343).wrapping_add((b as u32).wrapping_mul(0xd816_3841)).wrapping_add((c as u32).wrapping_mul(0xcb1a_b31f));
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    (h >> 8) as f32 / 16_777_216.0
}

fn mixf(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn vnoise(p: V3) -> f32 {
    let c = [fm::floorf(p[0]), fm::floorf(p[1]), fm::floorf(p[2])];
    let f = sub(p, c);
    let u = f.map(|x| x * x * x * (x * (x * 6.0 - 15.0) + 10.0));
    let i = [c[0] as i32, c[1] as i32, c[2] as i32];
    let x00 = mixf(ihash(i[0], i[1], i[2]), ihash(i[0] + 1, i[1], i[2]), u[0]);
    let x10 = mixf(ihash(i[0], i[1] + 1, i[2]), ihash(i[0] + 1, i[1] + 1, i[2]), u[0]);
    let x01 = mixf(ihash(i[0], i[1], i[2] + 1), ihash(i[0] + 1, i[1], i[2] + 1), u[0]);
    let x11 = mixf(ihash(i[0], i[1] + 1, i[2] + 1), ihash(i[0] + 1, i[1] + 1, i[2] + 1), u[0]);
    mixf(mixf(x00, x10, u[1]), mixf(x01, x11, u[1]), u[2])
}
