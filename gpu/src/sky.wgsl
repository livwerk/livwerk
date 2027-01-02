struct Ask { size: vec4u, sun: vec4f, beam: vec4f }

@group(0) @binding(0) var<uniform> ask: Ask;
@group(0) @binding(1) var clear: texture_2d<f32>;
@group(0) @binding(2) var clouds: texture_2d<f32>;
@group(0) @binding(3) var around: sampler;
@group(0) @binding(4) var<storage, read_write> out: array<vec4f>;

@compute @workgroup_size(8, 8)
fn picture(@builtin(global_invocation_id) id: vec3u) {
    if any(id.xy >= ask.size.xy) {
        return;
    }
    let u = ((f32(id.x) + 0.5) / f32(ask.size.x) - 0.5) * 6.2831853;
    let e = (0.5 - (f32(id.y) + 0.5) / f32(ask.size.y)) * 3.14159265;
    let d = vec3f(sin(u) * cos(e), sin(e), cos(u) * cos(e));
    let up = normalize(vec3f(d.x, max(d.y, 0.0005), d.z));
    var ring = air_clear(vec3f(0.0, 1.0, 0.0), clear, around);
    for (var k = 0u; k < 4u; k++) {
        let side = select(-0.9, 0.9, k % 2u == 0u);
        ring += air_clear(select(vec3f(side, 0.436, 0.0), vec3f(0.0, 0.436, side), k > 1u), clear, around);
    }
    let ground = (ask.beam.xyz * max(ask.sun.y, 0.02) / 3.14159265 + ring * 0.25) * ask.beam.w;
    let cloud = air_cloud(up, clouds, clouds, around, vec3f(0.0, 0.0, 1000.0), vec4f(f32(ask.size.z) - 1.0, 1.0, 0.0, 0.0));
    let sky = air_clear(up, clear, around) + air_star(d) * ask.sun.w;
    out[id.y * ask.size.x + id.x] = vec4f(mix(ground, sky * cloud.a + cloud.rgb, smoothstep(-0.02, 0.0, d.y)), 1.0);
}
