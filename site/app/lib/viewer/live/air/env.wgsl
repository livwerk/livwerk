@group(0) @binding(4) var out_flat: texture_storage_2d<rgba16float, write>;
@group(0) @binding(5) var air_tex: texture_2d<f32>;
@group(0) @binding(6) var dome: texture_2d<f32>;
@group(0) @binding(7) var wrap: sampler;

fn dir_at(uv: vec2f) -> vec3f {
    let a = (uv.x - 0.5) * 2.0 * PI;
    let e = (uv.y - 0.5) * PI;
    return vec3f(cos(e) * cos(a), sin(e), cos(e) * sin(a));
}

fn spot(d: vec3f) -> vec2f {
    let e = asin(clamp(d.y, 0.0, 1.0)) / (0.5 * PI);
    return vec2f(atan2(d.x, d.z) / (2.0 * PI) + 0.5, clamp((-0.3 + sqrt(0.09 + 2.8 * e)) / 1.4, 0.002, 0.998));
}

fn seen(d: vec3f) -> vec3f {
    let uv = spot(d);
    var c = textureSampleLevel(dome, wrap, uv, 0.0);
    if (U.glow.z < 0.75) { c = vec4f(0.0, 0.0, 0.0, 1.0); }
    return textureSampleLevel(air_tex, wrap, uv, 0.0).rgb * c.a + c.rgb;
}

@compute @workgroup_size(8, 8)
fn bake(@builtin(global_invocation_id) id: vec3u) {
    let size = vec2f(textureDimensions(out_flat));
    if (any(vec2f(id.xy) >= size)) { return; }
    let d = dir_at((vec2f(id.xy) + 0.5) / size);
    var c = vec3f(0.0);
    if (d.y > 0.0) { c = seen(d); }
    if (d.y < 0.02) {
        var around = vec3f(0.0);
        for (var k = 0; k < 16; k++) {
            let y = (f32(k) + 0.5) / 16.0;
            let a = f32(k) * 2.39996323;
            around += seen(vec3f(cos(a) * sqrt(1.0 - y * y), y, sin(a) * sqrt(1.0 - y * y))) * y;
        }
        let sun = normalize(U.sun.xyz);
        let below = U.air.z * (around / 8.0 + trans_at(RG + 0.01, sun.y) * U.sun.w * U.hue.rgb * max(sun.y, 0.0) * U.glow.y / PI);
        c = mix(below, seen(normalize(vec3f(d.x, 0.004, d.z))), smoothstep(-0.06, 0.0, d.y));
    }
    if (id.y == 0u) {
        c = vec3f(0.0);
        for (var k = 0; k < 64; k++) {
            let y = (f32(k) + 0.5) / 64.0;
            let a = f32(k) * 2.39996323;
            c += seen(vec3f(cos(a) * sqrt(1.0 - y * y), y, sin(a) * sqrt(1.0 - y * y))) * y / 32.0;
        }
    }
    textureStore(out_flat, vec2i(id.xy), vec4f(min(c, vec3f(6e4)), 1.0));
}
