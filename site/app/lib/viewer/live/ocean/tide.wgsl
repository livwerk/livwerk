const N: u32 = 256u;
const TAU: f32 = 6.28318530718;

struct TideU {
    size: vec4f,
    now: vec4f,
}

@group(0) @binding(0) var<uniform> U: TideU;
@group(0) @binding(1) var<storage, read> still: array<vec4f>;
@group(0) @binding(2) var<storage, read_write> field: array<vec4f>;
@group(0) @binding(3) var<storage, read_write> froth: array<f32>;
@group(0) @binding(4) var out_map: texture_storage_2d_array<rgba16float, write>;
@group(0) @binding(5) var in_map: texture_2d_array<f32>;

const CELLS: u32 = 65536u;

fn mul(a: vec2f, b: vec2f) -> vec2f {
    return vec2f(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
}

@compute @workgroup_size(8, 8)
fn evolve(@builtin(global_invocation_id) id: vec3u) {
    let b = id.z;
    let at = b * CELLS + id.y * N + id.x;
    let k = (vec2f(id.xy) - f32(N) * 0.5) * TAU / U.size[b];
    let len = max(length(k), 1e-6);
    let turn = sqrt(9.81 * len) * U.now.x;
    let e = vec2f(cos(turn), sin(turn));
    let s = still[at];
    let h = mul(s.xy, vec2f(e.x, -e.y)) + mul(s.zw, e);
    let ih = vec2f(-h.y, h.x);
    let n = k / len;
    let dx = ih * n.x;
    let dz = ih * n.y;
    let sx = ih * k.x;
    let sz = ih * k.y;
    let xx = -h * k.x * n.x;
    let zz = -h * k.y * n.y;
    let xz = -h * k.x * n.y;
    field[at] = vec4f(dx.x - dz.y, dx.y + dz.x, h.x - xz.y, h.y + xz.x);
    field[3u * CELLS + at] = vec4f(sx.x - sz.y, sx.y + sz.x, xx.x - zz.y, xx.y + zz.x);
}

var<workgroup> lane: array<array<vec4f, 256>, 2>;
var<workgroup> spare: array<array<vec4f, 256>, 2>;

fn slot(row: u32, col: u32, layer: u32, along: bool) -> u32 {
    return layer * CELLS + select(col * N + row, row * N + col, along);
}

fn spin(v: vec4f, w: vec2f) -> vec4f {
    return vec4f(mul(v.xy, w), mul(v.zw, w));
}

fn pass_fft(i: u32, row: u32, layer: u32, along: bool) {
    lane[0][i] = field[slot(row, i, layer, along)];
    lane[1][i] = field[slot(row, i, layer + 3u, along)];
    workgroupBarrier();
    var n = N;
    var s = 1u;
    for (var stage = 0u; stage < 8u; stage++) {
        if (i < 128u) {
            let m = n / 2u;
            let p = i / s;
            let q = i % s;
            let a = q + s * p;
            let b = q + s * (p + m);
            let angle = TAU * f32(p) / f32(n);
            let w = vec2f(cos(angle), sin(angle));
            let c = q + s * 2u * p;
            for (var t = 0u; t < 2u; t++) {
                if ((stage & 1u) == 0u) {
                    let x = lane[t][a];
                    let y = lane[t][b];
                    spare[t][c] = x + y;
                    spare[t][c + s] = spin(x - y, w);
                } else {
                    let x = spare[t][a];
                    let y = spare[t][b];
                    lane[t][c] = x + y;
                    lane[t][c + s] = spin(x - y, w);
                }
            }
        }
        n = n / 2u;
        s = s * 2u;
        workgroupBarrier();
    }
    field[slot(row, i, layer, along)] = lane[0][i];
    field[slot(row, i, layer + 3u, along)] = lane[1][i];
}

@compute @workgroup_size(256)
fn rows(@builtin(local_invocation_index) i: u32, @builtin(workgroup_id) g: vec3u) {
    pass_fft(i, g.x, g.y, true);
}

@compute @workgroup_size(256)
fn columns(@builtin(local_invocation_index) i: u32, @builtin(workgroup_id) g: vec3u) {
    pass_fft(i, g.x, g.y, false);
}

@compute @workgroup_size(8, 8)
fn finish(@builtin(global_invocation_id) id: vec3u) {
    let at = id.z * CELLS + id.y * N + id.x;
    let sign = select(1.0, -1.0, ((id.x + id.y) & 1u) == 1u);
    let a = field[at] * sign;
    let b = field[3u * CELLS + at] * sign;
    let chop = U.now.y;
    let fold = (1.0 + chop * b.z) * (1.0 + chop * b.w) - chop * chop * a.w * a.w;
    let fresh = clamp((U.now.z - fold) * 1.6, 0.0, 1.0);
    let f = max(froth[at] * U.now.w, fresh);
    froth[at] = f;
    let slope = b.xy / max(vec2f(1.0) + chop * b.zw, vec2f(0.35));
    textureStore(out_map, vec2i(id.xy), i32(id.z), vec4f(a.x * chop, a.z, a.y * chop, f));
    textureStore(out_map, vec2i(id.xy), i32(id.z) + 3, vec4f(slope, dot(slope, slope), a.z * a.z));
}

@compute @workgroup_size(8, 8)
fn shrink(@builtin(global_invocation_id) id: vec3u) {
    let size = textureDimensions(out_map);
    if (any(id.xy >= size)) {
        return;
    }
    var sum = vec4f(0.0);
    for (var k = 0u; k < 4u; k++) {
        sum += textureLoad(in_map, vec2i(id.xy * 2u + vec2u(k & 1u, k >> 1u)), i32(id.z), 0);
    }
    textureStore(out_map, vec2i(id.xy), i32(id.z), sum * 0.25);
}
