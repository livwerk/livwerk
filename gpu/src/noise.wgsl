fn ihash(a: i32, b: i32, c: i32) -> f32 {
    var h = u32(a) * 0x8da6b343u + u32(b) * 0xd8163841u + u32(c) * 0xcb1ab31fu;
    h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
    h = (h ^ (h >> 12u)) * 0x297a2d39u;
    h = h ^ (h >> 15u);
    return f32(h >> 8u) / 16777216.0;
}

fn vnoise(p: vec3f) -> f32 {
    let c = floor(p);
    let f = p - c;
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let i = vec3i(c);
    let x00 = mix(ihash(i.x, i.y, i.z), ihash(i.x + 1, i.y, i.z), u.x);
    let x10 = mix(ihash(i.x, i.y + 1, i.z), ihash(i.x + 1, i.y + 1, i.z), u.x);
    let x01 = mix(ihash(i.x, i.y, i.z + 1), ihash(i.x + 1, i.y, i.z + 1), u.x);
    let x11 = mix(ihash(i.x, i.y + 1, i.z + 1), ihash(i.x + 1, i.y + 1, i.z + 1), u.x);
    return mix(mix(x00, x10, u.y), mix(x01, x11, u.y), u.z);
}
