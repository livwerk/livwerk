fn pat_hash3(x: i32, y: i32, z: i32, seed: u32) -> u32 {
    var h = (bitcast<u32>(x) * 0x8da6b343u) ^ (bitcast<u32>(y) * 0xd8163841u) ^ (bitcast<u32>(z) * 0xcb1ab31fu) ^ (seed * 0x9e3779b9u);
    h ^= h >> 16u;
    h *= 0x7feb352du;
    h ^= h >> 15u;
    h *= 0x846ca68bu;
    return h ^ (h >> 16u);
}

fn pat_unit(h: u32) -> f32 {
    return f32(h >> 8u) * (1.0 / 16777216.0);
}

fn pat_fade(t: f32) -> f32 {
    return t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
}

fn pat_grad(ix: i32, iy: i32, iz: i32, dx: i32, dy: i32, dz: i32, f: vec3f, seed: u32) -> f32 {
    let h = pat_hash3(ix + dx, iy + dy, iz + dz, seed);
    let gx = f.x - f32(dx);
    let gy = f.y - f32(dy);
    let gz = f.z - f32(dz);
    switch h % 12u {
        case 0u: { return gx + gy; }
        case 1u: { return -gx + gy; }
        case 2u: { return gx - gy; }
        case 3u: { return -gx - gy; }
        case 4u: { return gx + gz; }
        case 5u: { return -gx + gz; }
        case 6u: { return gx - gz; }
        case 7u: { return -gx - gz; }
        case 8u: { return gy + gz; }
        case 9u: { return -gy + gz; }
        case 10u: { return gy - gz; }
        default: { return -gy - gz; }
    }
}

fn pat_perlin(p: vec3f, seed: u32) -> f32 {
    let fl = floor(p);
    let ix = i32(fl.x);
    let iy = i32(fl.y);
    let iz = i32(fl.z);
    let f = p - fl;
    let u = pat_fade(f.x);
    let v = pat_fade(f.y);
    let w = pat_fade(f.z);
    let x00 = mix(pat_grad(ix, iy, iz, 0, 0, 0, f, seed), pat_grad(ix, iy, iz, 1, 0, 0, f, seed), u);
    let x10 = mix(pat_grad(ix, iy, iz, 0, 1, 0, f, seed), pat_grad(ix, iy, iz, 1, 1, 0, f, seed), u);
    let x01 = mix(pat_grad(ix, iy, iz, 0, 0, 1, f, seed), pat_grad(ix, iy, iz, 1, 0, 1, f, seed), u);
    let x11 = mix(pat_grad(ix, iy, iz, 0, 1, 1, f, seed), pat_grad(ix, iy, iz, 1, 1, 1, f, seed), u);
    return mix(mix(x00, x10, v), mix(x01, x11, v), w);
}

fn pat_fbm(p: vec3f, octaves: u32, lacunarity: f32, gain: f32, seed: u32) -> f32 {
    var sum = 0.0;
    var amp = 1.0;
    var nrm = 0.0;
    var q = p;
    for (var o = 0u; o < max(octaves, 1u); o++) {
        sum += amp * pat_perlin(q, seed + o * 0x632be5abu);
        nrm += amp;
        amp *= gain;
        q = q * lacunarity;
    }
    return sum / nrm;
}

fn pat_cells(p: vec3f, seed: u32) -> f32 {
    let fl = floor(p);
    var d1 = 3.0e38;
    for (var dz = -1; dz <= 1; dz++) {
        for (var dy = -1; dy <= 1; dy++) {
            for (var dx = -1; dx <= 1; dx++) {
                let c = vec3i(i32(fl.x) + dx, i32(fl.y) + dy, i32(fl.z) + dz);
                let q = vec3f(f32(c.x) + pat_unit(pat_hash3(c.x, c.y, c.z, seed)), f32(c.y) + pat_unit(pat_hash3(c.x, c.y, c.z, seed ^ 0x5bd1e995u)), f32(c.z) + pat_unit(pat_hash3(c.x, c.y, c.z, seed ^ 0x27d4eb2fu)));
                d1 = min(d1, length(p - q));
            }
        }
    }
    return d1;
}

fn pat_mask(kind: u32, scale: f32, seed: u32, lo: f32, hi: f32, p: vec3f, n: vec3f) -> f32 {
    if (kind == 4u || kind == 5u) {
        let x = select(p.y, n.y, kind == 4u);
        let s = clamp((x - lo) / max(hi - lo, 1e-6), 0.0, 1.0);
        return s * s * (3.0 - 2.0 * s);
    }
    let q = p * scale;
    var k = 0.0;
    if (kind == 1u) {
        k = 1.0 - min(pat_cells(q, seed) * 1.6, 1.0);
    } else if (kind == 2u) {
        k = max(1.0 - abs(pat_fbm(q, 4u, 2.0, 0.5, seed)) * 24.0, 0.0);
    } else if (kind == 3u) {
        k = 0.5 + 0.5 * sin(q.y * 6.2831855 + 2.0 * pat_fbm(q, 3u, 2.0, 0.5, seed));
    } else {
        k = 0.5 + 0.5 * pat_fbm(q, 5u, 2.0, 0.5, seed);
    }
    return clamp(k, 0.0, 1.0);
}
