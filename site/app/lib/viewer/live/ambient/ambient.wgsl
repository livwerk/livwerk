struct Ask {
    low: vec4f,
    cell: vec4f,
    dir: vec4f,
    sun: vec4f,
    view: mat4x4f,
    ground: vec4f,
    wall: vec4f,
}

struct Probe {
    red: vec4f,
    green: vec4f,
    blue: vec4f,
    sight: vec4f,
}

@group(0) @binding(0) var<uniform> A: Ask;
@group(0) @binding(1) var<storage, read_write> probes: array<Probe>;
@group(0) @binding(2) var shade: texture_depth_2d;
@group(0) @binding(3) var sky: texture_2d<f32>;
@group(0) @binding(4) var lin: sampler;
@group(0) @binding(5) var paint: texture_2d<f32>;
@group(0) @binding(6) var facing: texture_2d<f32>;
@group(0) @binding(7) var spot: texture_2d<f32>;
@group(0) @binding(8) var out: texture_storage_3d<rgba16float, write>;

const Y0: f32 = 0.2820948;
const Y1: f32 = 0.4886025;

fn count() -> vec3u { return vec3u(A.cell.yzw); }
fn slot(id: vec3u) -> u32 { let n = count(); return id.x + n.x * (id.y + n.y * id.z); }
fn place(id: vec3u) -> vec3f { return A.low.xyz + (vec3f(id) + 0.5) * A.cell.x; }

fn add(i: u32, light: vec3f, d: vec3f, seen: f32, w: f32) {
    let y = vec4f(Y0, d * Y1) * w;
    probes[i].red += y * light.r;
    probes[i].green += y * light.g;
    probes[i].blue += y * light.b;
    probes[i].sight += y * seen;
}

@compute @workgroup_size(4, 4, 4)
fn wipe(@builtin(global_invocation_id) id: vec3u) {
    if (any(id >= count())) { return; }
    probes[slot(id)] = Probe(vec4f(0.0), vec4f(0.0), vec4f(0.0), vec4f(0.0));
}

@compute @workgroup_size(4, 4, 4)
fn look(@builtin(global_invocation_id) id: vec3u) {
    if (any(id >= count())) { return; }
    let q = A.view * vec4f(place(id), 1.0);
    let uv = vec2f(q.x, -q.y) * 0.5 + 0.5;
    let size = vec2f(textureDimensions(shade));
    var open = 0.0;
    for (var k = 0; k < 5; k++) {
        let o = vec2f(f32(k % 2) * 2.0 - 1.0, f32(k / 2) * 2.0 - 1.0) * select(1.5, 0.0, k == 4);
        let d = textureLoad(shade, clamp(vec2i(uv * size + o), vec2i(0), vec2i(size) - 1), 0);
        open += select(0.0, 0.2, q.z + 0.0005 >= d);
    }
    let d = A.dir.xyz;
    var light = vec3f(0.0);
    for (var k = 0; k < 4; k++) {
        let e = normalize(d + vec3f(f32(k % 2) - 0.5, f32(k / 2) - 0.5, f32((k + 1) % 2) - 0.5) * 0.3);
        light += textureSampleLevel(sky, lin, vec2f(atan2(e.z, e.x) * 0.15915494 + 0.5, asin(clamp(e.y, -1.0, 1.0)) * 0.31830989 + 0.5), 0.0).rgb * 0.25;
    }
    add(slot(id), min(light, vec3f(40.0)) * open, d, open, A.dir.w);
}

@compute @workgroup_size(4, 4, 4)
fn bounce(@builtin(global_invocation_id) id: vec3u) {
    if (any(id >= count())) { return; }
    let p = place(id);
    let i = slot(id);
    let size = vec2i(textureDimensions(spot));
    let area = A.sun.w;
    for (var y = 0; y < size.y; y += 2) {
        for (var x = (y / 2) % 2; x < size.x; x += 2) {
            let at = textureLoad(spot, vec2i(x, y), 0);
            if (at.w < 0.5) { continue; }
            let v = at.xyz - p;
            let far = max(dot(v, v), 0.2);
            let d = v / sqrt(far);
            let n = textureLoad(facing, vec2i(x, y), 0).xyz;
            let give = max(-dot(d, n), 0.0);
            if (give <= 0.0) { continue; }
            add(i, textureLoad(paint, vec2i(x, y), 0).rgb * A.sun.rgb, d, 0.0, give * area * 4.0 / (3.14159265 * far));
        }
    }
}

@compute @workgroup_size(4, 4, 4)
fn settle(@builtin(global_invocation_id) id: vec3u) {
    let n = count();
    if (any(id >= n)) { return; }
    let mine = probes[slot(id)];
    var sum = mine;
    var weight = 1.0;
    let held = mine.sight.x;
    for (var k = 0u; k < 6u; k++) {
        var q = vec3i(id);
        q[k / 2u] += i32(k % 2u) * 2 - 1;
        if (any(q < vec3i(0)) || any(q >= vec3i(n))) { continue; }
        let near = probes[slot(vec3u(q))];
        let w = 0.12 + 0.9 * smoothstep(0.02, 0.0, held) * step(0.03, near.sight.x);
        sum.red += near.red * w;
        sum.green += near.green * w;
        sum.blue += near.blue * w;
        sum.sight += near.sight * w;
        weight += w;
    }
    let sight = sum.sight / weight;
    let open = clamp(sight.x * Y0 * 2.0, 0.0, 1.0);
    let again = 1.0 / weight;
    let more = vec4f(1.0 / (1.0 - 0.86 * (1.0 - open)) - 1.0, 0.0, 0.0, 0.0);
    let low = vec4f(Y0 * 6.2831853, 0.0, -Y1 * 3.14159265, 0.0) * smoothstep(0.1, 0.9, open) * 0.75;
    sum.red += low * A.ground.r * weight;
    sum.green += low * A.ground.g * weight;
    sum.blue += low * A.ground.b * weight;
    let at = vec3i(id);
    let z = vec3i(0, 0, i32(n.z));
    textureStore(out, at, (sum.red + more * sum.red.x * A.wall.r) * again);
    textureStore(out, at + z, (sum.green + more * sum.green.x * A.wall.g) * again);
    textureStore(out, at + z * 2, (sum.blue + more * sum.blue.x * A.wall.b) * again);
    textureStore(out, at + z * 3, sight);
}
