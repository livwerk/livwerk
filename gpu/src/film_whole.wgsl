struct Cam { pos: vec4f, fwd: vec4f, right: vec4f, up: vec4f }
struct U { me: Cam, near: array<Cam, 4>, size: vec4u, w: vec4f }

@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var<storage, read> irr: array<vec4f>;
@group(0) @binding(2) var<storage, read> alb: array<vec4f>;
@group(0) @binding(3) var<storage, read> back: array<vec4f>;
@group(0) @binding(4) var<storage, read_write> out: array<vec4f>;

@compute @workgroup_size(8, 8)
fn whole(@builtin(global_invocation_id) g: vec3u) {
    if g.x >= u.size.x || g.y >= u.size.y {
        return;
    }
    let i = g.y * u.size.x + g.x;
    out[i] = vec4f(irr[i].xyz * max(alb[i].xyz, vec3f(0.02)) * (1.0 - back[i].w) + back[i].xyz, 1.0);
}
