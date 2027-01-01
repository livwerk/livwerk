@group(0) @binding(0) var out_body: texture_storage_3d<rgba8unorm, write>;

fn seed3(c: vec3i, n: i32, k: u32) -> vec3f {
    let m = vec3u(((c % n) + n) % n);
    var v = m * vec3u(1664525u, 22695477u, 48271u) + vec3u(1013904223u + k * 7919u);
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    v ^= v >> vec3u(16u);
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    return vec3f(v >> vec3u(8u)) / 16777216.0;
}

fn cells(p: vec3f, n: i32, k: u32) -> f32 {
    let q = p * f32(n);
    let c = vec3i(floor(q));
    let f = fract(q);
    var best = 1.0;
    for (var i = 0; i < 27; i++) {
        let o = vec3i(i % 3, (i / 3) % 3, i / 9) - 1;
        let d = vec3f(o) + seed3(c + o, n, k) - f;
        best = min(best, dot(d, d));
    }
    return 1.0 - sqrt(best);
}

fn waves(p: vec3f, n: i32, k: u32) -> f32 {
    let q = p * f32(n);
    let c = vec3i(floor(q));
    let f = fract(q);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    var sum = 0.0;
    for (var i = 0; i < 8; i++) {
        let o = vec3i(i & 1, (i >> 1u) & 1, i >> 2u);
        let g = seed3(c + o, n, k) * 2.0 - 1.0;
        let w = mix(vec3f(1.0) - u, u, vec3f(o));
        sum += dot(g, f - vec3f(o)) * w.x * w.y * w.z;
    }
    return sum;
}

fn puffs(p: vec3f, n: i32, k: u32) -> f32 {
    return cells(p, n, k) * 0.625 + cells(p, n * 2, k + 1u) * 0.25 + cells(p, n * 4, k + 2u) * 0.125;
}

@compute @workgroup_size(4, 4, 4)
fn body(@builtin(global_invocation_id) id: vec3u) {
    let p = (vec3f(id) + 0.5) / vec3f(textureDimensions(out_body));
    var w = 0.0;
    var a = 1.0;
    var n = 4;
    for (var i = 0u; i < 6u; i++) {
        w += waves(p, n, i) * a;
        a *= 0.55;
        n *= 2;
    }
    let soft = clamp(w * 0.75 + 0.5, 0.0, 1.0);
    let low = puffs(p, 4, 11u);
    let mixed = clamp((soft - (low - 1.0) * 0.6 - 0.0) / (1.0 + 0.6 * (1.0 - low)), 0.0, 1.0);
    textureStore(out_body, vec3i(id), vec4f(mix(mixed, soft * low * 1.6, 0.5), puffs(p, 6, 23u), puffs(p, 12, 37u), soft));
}
