struct U { size: vec4u, tone: vec4f, look: vec4f, more: vec4f, extra: vec4f }

@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var<storage, read> rgb: array<vec4f>;
@group(0) @binding(2) var<storage, read> glow: array<vec4f>;
@group(0) @binding(3) var<storage, read> a: array<vec4f>;
@group(0) @binding(4) var<storage, read> b: array<vec4f>;
@group(0) @binding(5) var<storage, read_write> shown: array<u32>;
@group(0) @binding(6) var<storage, read_write> seen: array<vec2u>;

fn luma(c: vec3f) -> f32 {
    return dot(c, vec3f(0.2126, 0.7152, 0.0722));
}

fn curve(x: vec3f) -> vec3f {
    let x2 = x * x;
    let x4 = x2 * x2;
    return 15.5 * x4 * x2 - 40.14 * x4 * x + 31.96 * x4 - 6.868 * x2 * x + 0.4298 * x2 + 0.1191 * x - 0.00232;
}

fn agx(c: vec3f, white: f32, contrast: f32) -> vec3f {
    let inset = mat3x3f(0.84247906, 0.042328242, 0.042375655, 0.0784336, 0.87846864, 0.0784336, 0.079223745, 0.079166127, 0.87914297);
    let outset = mat3x3f(1.196879, -0.052896852, -0.052971636, -0.09802088, 1.1519031, -0.09804345, -0.099029744, -0.09896118, 1.1510737);
    let lo = -12.47393;
    let hi = log2(max(white, 1.01));
    let pivot = (log2(0.18) - lo) / (hi - lo);
    let t = (clamp(log2(max(inset * max(c, vec3f(1e-10)), vec3f(1e-10))), vec3f(lo), vec3f(hi)) - lo) / (hi - lo);
    return pow(clamp(outset * curve(clamp(pivot + (t - pivot) * (contrast / 1.25), vec3f(0.0), vec3f(1.0))), vec3f(0.0), vec3f(1.0)), vec3f(2.2));
}

fn toned(lit: vec3f) -> vec3f {
    let exposure = u.tone.x;
    let contrast = u.tone.y;
    var c = lit;
    if u.look.x != 0.0 || u.look.y != 0.0 {
        let g = vec3f(1.0 + 0.3 * u.look.x, 1.0 - 0.15 * u.look.y, 1.0 - 0.3 * u.look.x);
        c = c * g / luma(g);
    }
    var y: vec3f;
    if u.more.w > 0.5 {
        y = agx(max(c * exposure, vec3f(0.0)), u.tone.w, contrast);
    } else {
        let k = clamp(u.tone.z, 0.05, 0.98);
        let w = max(u.tone.w, 1.0);
        let x = 0.18 * pow(max(c * exposure, vec3f(0.0)) / 0.18, vec3f(contrast));
        let v = clamp((x - k) / (w - k), vec3f(0.0), vec3f(1.0));
        y = min(x, vec3f(k)) + (1.0 - k) * (1.0 - pow(1.0 - v, vec3f((w - k) / (1.0 - k))));
    }
    if u.look.z > 0.0 {
        let d = 1.0 - clamp(y, vec3f(0.0), vec3f(1.0));
        y += 0.2 * u.look.z * d * d * d;
    }
    let grey = luma(y);
    return clamp(grey + (y - grey) * u.look.w, vec3f(0.0), vec3f(1.0));
}

fn ihash(x: u32, y: u32, z: u32) -> f32 {
    var h = x * 0x8da6b343u + y * 0xd8163841u + z * 0xcb1ab31fu;
    h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
    h = (h ^ (h >> 12u)) * 0x297a2d39u;
    h ^= h >> 15u;
    return f32(h >> 8u) / 16777216.0;
}

fn hash3(x: u32, y: u32, z: u32, seed: u32) -> u32 {
    var h = (x * 0x8da6b343u) ^ (y * 0xd8163841u) ^ (z * 0xcb1ab31fu) ^ (seed * 0x9e3779b9u);
    h ^= h >> 16u;
    h *= 0x7feb352du;
    h ^= h >> 15u;
    h *= 0x846ca68bu;
    return h ^ (h >> 16u);
}

fn srgb(c: vec3f) -> vec3f {
    return select(1.055 * pow(max(c, vec3f(1e-8)), vec3f(1.0 / 2.4)) - 0.055, c * 12.92, c <= vec3f(0.0031308));
}

@compute @workgroup_size(8, 8)
fn show(@builtin(global_invocation_id) g: vec3u) {
    if g.x >= u.size.x || g.y >= u.size.y {
        return;
    }
    let i = g.y * u.size.x + g.x;
    let size = vec2f(u.size.xy);
    var c = rgb[i].xyz * u.extra.x;
    if u.extra.y > 0.0 {
        c += glow[i].xyz * u.extra.y;
    }
    if u.more.x > 0.0 {
        let q = ((vec2f(g.xy) + 0.5) * 2.0 - size) / min(size.x, size.y);
        let t = clamp((length(q) - 0.33) / (1.6 - 0.33), 0.0, 1.0);
        c *= 1.0 - u.more.x * t * t * (3.0 - 2.0 * t);
    }
    var o = toned(c);
    if u.more.y > 0.0 {
        let l = clamp(luma(o), 0.0, 1.0);
        o = clamp(o + 0.12 * u.more.y * (ihash(g.x, g.y, 17u) + ihash(g.x, g.y, 91u) - 1.0) * (0.25 + 3.0 * l * (1.0 - l)), vec3f(0.0), vec3f(1.0));
    }
    let h = hash3(g.x, g.y, 77u, 5u);
    let n = (f32(h & 255u) + f32((h >> 8u) & 255u)) / 255.0 - 1.0;
    let q = vec3u(clamp(srgb(o) * 255.0 + 0.5 + n * 0.9, vec3f(0.0), vec3f(255.0)));
    shown[i] = q.x | q.y << 8u | q.z << 16u | 0xff000000u;
    seen[i] = vec2u(u32(abs(b[i].w)), bitcast<u32>(a[i].w));
}
