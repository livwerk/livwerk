struct U { size: vec4u, k: vec4f, far: vec4f }

@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var<storage, read> src: array<vec4f>;
@group(0) @binding(2) var<storage, read_write> dst: array<vec4f>;
@group(0) @binding(3) var<storage, read> a: array<vec4f>;
@group(0) @binding(4) var<storage, read> c: array<vec2u>;

fn alpha(i: u32) -> f32 {
    return unpack2x16float(c[i].y).y;
}

@compute @workgroup_size(8, 8)
fn pick(@builtin(global_invocation_id) g: vec3u) {
    if g.x >= u.size.x || g.y >= u.size.y {
        return;
    }
    let i = g.y * u.size.x + g.x;
    dst[i] = vec4f(select(vec3f(0.0), max(src[i].xyz * u.k.x - u.k.y, vec3f(0.0)), alpha(i) > 0.0), 0.0);
}

fn at(line: u32, k: u32) -> u32 {
    return select(k * u.size.x + line, line * u.size.x + k, u.size.w == 0u);
}

@compute @workgroup_size(64)
fn blur(@builtin(global_invocation_id) g: vec3u) {
    let n = select(u.size.y, u.size.x, u.size.w == 0u);
    if g.x >= select(u.size.x, u.size.y, u.size.w == 0u) {
        return;
    }
    let r = u.size.z;
    var sum = vec3f(0.0);
    var many = 0.0;
    for (var k = 0u; k < min(r, n); k++) {
        sum += src[at(g.x, k)].xyz;
        many += 1.0;
    }
    for (var k = 0u; k < n; k++) {
        if k + r < n {
            sum += src[at(g.x, k + r)].xyz;
            many += 1.0;
        }
        if k > r {
            sum -= src[at(g.x, k - r - 1u)].xyz;
            many -= 1.0;
        }
        dst[at(g.x, k)] = vec4f(sum / max(many, 1.0), 0.0);
    }
}

@compute @workgroup_size(8, 8)
fn lay(@builtin(global_invocation_id) g: vec3u) {
    if g.x >= u.size.x || g.y >= u.size.y {
        return;
    }
    let i = g.y * u.size.x + g.x;
    if u.size.z == 0u {
        dst[i] = vec4f(0.0);
    }
    if alpha(i) <= 0.0 {
        return;
    }
    let r = u.far.x * 0.001 * f32(u.size.y) / (2.0 * max(a[i].w, 1e-3) * u.far.y);
    if r < 1.0 {
        return;
    }
    let s = min(log2(max(0.38 * r, 1.0)), 8.0);
    let k = u32(s);
    let t = s - f32(k);
    var w = 0.0;
    if u.size.z == k {
        w += 1.0 - t;
    }
    if u.size.z == min(k + 1u, 8u) {
        w += t;
    }
    dst[i] += vec4f(src[i].xyz * (w / max(u.k.x, 1e-3)), 0.0);
}
