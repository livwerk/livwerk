struct Ask {
    now: vec4f,
    low: vec4f,
    high: vec4f,
    eye: vec4f,
}

@group(0) @binding(0) var<uniform> A: Ask;
@group(0) @binding(1) var<storage, read_write> state: array<vec4f>;
@group(0) @binding(2) var out: texture_storage_2d<rgba32float, write>;

fn hash(i: u32, k: u32) -> f32 {
    var h = i * 1664525u + k * 22695477u + 1013904223u;
    h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
    h = (h ^ (h >> 12u)) * 0x297a2d39u;
    return f32((h ^ (h >> 15u)) >> 8u) / 16777216.0;
}

@compute @workgroup_size(64)
fn begin(@builtin(global_invocation_id) id: vec3u) {
    let n = u32(A.now.z);
    if (id.x >= n) { return; }
    let g = id.x % u32(A.now.w);
    let mid = mix(A.low.xyz, A.high.xyz, vec3f(hash(g, 1u), hash(g, 2u), hash(g, 3u)));
    let p = mid + (vec3f(hash(id.x, 4u), hash(id.x, 5u), hash(id.x, 6u)) - 0.5) * vec3f(4.0, 1.6, 4.0);
    let a = hash(g, 7u) * 6.283;
    state[id.x * 2u] = vec4f(p, hash(id.x, 8u));
    state[id.x * 2u + 1u] = vec4f(vec3f(cos(a), 0.0, sin(a)) * 1.2, 0.0);
}

@compute @workgroup_size(64)
fn swim(@builtin(global_invocation_id) id: vec3u) {
    let n = u32(A.now.z);
    if (id.x >= n) { return; }
    let many = u32(A.now.w);
    let dt = A.now.y;
    let mine = state[id.x * 2u];
    let held = state[id.x * 2u + 1u];
    let p = mine.xyz;
    var v = held.xyz;
    let g = id.x % many;
    var near = vec3f(0.0);
    var along = vec3f(0.0);
    var mid = vec3f(0.0);
    var count = 0.0;
    for (var j = g; j < n; j += many) {
        if (j == id.x) { continue; }
        let d = state[j * 2u].xyz - p;
        let far = dot(d, d);
        if (far < 2.6) {
            mid += d;
            along += state[j * 2u + 1u].xyz;
            count += 1.0;
            if (far < 0.16) { near -= d / max(far, 0.004); }
        }
    }
    let t = A.now.x;
    let f = f32(g);
    let size = A.high.xyz - A.low.xyz;
    let lead = A.low.xyz + size * (0.5 + 0.42 * vec3f(sin(t * (0.07 + 0.013 * f) + f * 2.1), sin(t * 0.11 + f * 1.3) * 0.8, cos(t * (0.061 + 0.011 * f) + f * 4.7)));
    var pull = (lead - p) * 0.16;
    if (count > 0.0) { pull += mid / count * 0.9 + (along / count - v) * 1.5; }
    pull += near * 0.22;
    let away = p - A.eye.xyz;
    let gap = length(away);
    pull += away / max(gap, 0.1) * smoothstep(A.eye.w, 0.3, gap) * 9.0;
    let edge = smoothstep(vec3f(0.0), vec3f(1.5), A.low.xyz - p + 1.5) - smoothstep(vec3f(0.0), vec3f(1.5), p - A.high.xyz + 1.5);
    pull += edge * 5.0;
    pull += (vec3f(hash(id.x, u32(t * 3.0)), hash(id.x + 9u, u32(t * 3.0)), hash(id.x + 17u, u32(t * 3.0))) - 0.5) * 1.2;
    v += pull * dt;
    v.y *= 1.0 - dt * 1.4;
    let pace = length(v);
    v *= clamp(pace, 0.55, 2.6) / max(pace, 1e-3);
    let q = p + v * dt;
    state[id.x * 2u] = vec4f(q, mine.w);
    state[id.x * 2u + 1u] = vec4f(v, held.w + dt * (3.5 + pace * 5.0));
}

@compute @workgroup_size(64)
fn show(@builtin(global_invocation_id) id: vec3u) {
    if (id.x >= u32(A.now.z)) { return; }
    textureStore(out, vec2i(i32(id.x) % 256, (i32(id.x) / 256) * 2), state[id.x * 2u]);
    textureStore(out, vec2i(i32(id.x) % 256, (i32(id.x) / 256) * 2 + 1), state[id.x * 2u + 1u]);
}
