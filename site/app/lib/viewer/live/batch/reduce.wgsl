@group(0) @binding(0) var depth: texture_depth_2d;
@group(0) @binding(1) var<storage, read_write> far: array<f32>;

const W: u32 = 96u;
const H: u32 = 54u;

@compute @workgroup_size(8, 6)
fn main(@builtin(global_invocation_id) id: vec3u) {
    let size = vec2f(textureDimensions(depth));
    let a = vec2i(floor(vec2f(id.xy) / vec2f(f32(W), f32(H)) * size));
    let b = vec2i(ceil((vec2f(id.xy) + 1.0) / vec2f(f32(W), f32(H)) * size));
    var d = 1.0;
    for (var y = a.y; y < b.y; y++) {
        for (var x = a.x; x < b.x; x++) {
            d = min(d, textureLoad(depth, vec2i(x, y), 0));
        }
    }
    far[id.y * W + id.x] = d;
}
