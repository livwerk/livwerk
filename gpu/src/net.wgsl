struct U { w: u32, h: u32, aw: u32, bw: u32 }
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var<storage, read> a: array<vec2u>;
@group(0) @binding(2) var<storage, read> b: array<vec2u>;
@group(0) @binding(3) var<storage, read> k: array<mat4x4f>;
@group(0) @binding(4) var<storage, read_write> out: array<vec2u>;
@group(0) @binding(5) var<storage, read> bias: array<vec4f>;

fn un(v: vec2u) -> vec4f {
    return vec4f(unpack2x16float(v.x), unpack2x16float(v.y));
}

fn put(i: u32, v: vec4f) {
    let q = max(v, vec4f(0.0));
    out[i] = vec2u(pack2x16float(q.xy), pack2x16float(q.zw));
}

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) g: vec3u) {
    if g.x >= u.w || g.y >= u.h {
        return;
    }
$START
    for (var c = 0u; c < 9u; c++) {
        let x = i32(g.x) + i32(c % 3u) - 1;
        let y = i32(g.y) + i32(c / 3u) - 1;
        if x < 0 || y < 0 || x >= i32(u.w) || y >= i32(u.h) {
            continue;
        }
        let q = c * $STRIDEu;
$BODY
    }
    let at = (g.y * u.w + g.x) * $OUTu;
$END
}
