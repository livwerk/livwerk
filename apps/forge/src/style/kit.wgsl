struct Frame { size: vec4f, key: vec4f, eye: vec4f, turn: vec4f }
struct Surface { at: vec2f, albedo: vec3f, normal: vec3f, position: vec3f, view: vec3f, key: vec3f, lit: f32, facing: f32, shade: f32, rough: f32, metal: f32, color: vec3f }
@group(0) @binding(0) var<uniform> livwerk_frame: Frame;
@group(0) @binding(2) var<storage, read_write> livwerk_out: array<vec4f>;
fn size() -> vec2f { return livwerk_frame.size.xy; }
fn time() -> f32 { return livwerk_frame.size.z; }
fn seed() -> f32 { return livwerk_frame.size.w; }
fn key() -> vec3f { return livwerk_frame.key.xyz; }
fn luma(c: vec3f) -> f32 { return dot(c, vec3f(0.2126, 0.7152, 0.0722)); }
fn random(p: vec2f) -> f32 {
    var h = (bitcast<u32>(i32(floor(p.x))) * 0x8da6b343u) ^ (bitcast<u32>(i32(floor(p.y))) * 0xd8163841u) ^ (u32(livwerk_frame.size.w) * 0x9e3779b9u);
    h ^= h >> 16u;
    h *= 0x7feb352du;
    h ^= h >> 15u;
    h *= 0x846ca68bu;
    h ^= h >> 16u;
    return f32(h >> 8u) / 16777216.0;
}
fn noise(p: vec2f) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(random(i), random(i + vec2f(1.0, 0.0)), u.x), mix(random(i + vec2f(0.0, 1.0)), random(i + vec2f(1.0, 1.0)), u.x), u.y);
}
