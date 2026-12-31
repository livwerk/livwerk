struct Q { count: u32, base: u32, a: u32, b: u32 }
@group(0) @binding(0) var<uniform> q: Q;
@group(0) @binding(1) var<storage, read> xf: array<vec4f>;
@group(0) @binding(2) var<storage, read> rest_pos: array<vec4f>;
@group(0) @binding(3) var<storage, read> rest_nrm: array<vec4f>;
@group(0) @binding(4) var<storage, read> tmeta: array<vec2u>;
@group(0) @binding(5) var<storage, read_write> pos: array<vec4f>;
@group(0) @binding(6) var<storage, read_write> nrm: array<vec4f>;

@compute @workgroup_size(256)
fn main(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x + q.base;
    if i >= q.count {
        return;
    }
    let k = tmeta[i / 3u].y * 4u;
    let p = rest_pos[i - q.a].xyz;
    let n = rest_nrm[i - q.a].xyz;
    let x = xf[k].xyz;
    let y = xf[k + 1u].xyz;
    let z = xf[k + 2u].xyz;
    pos[i] = vec4f(x * p.x + y * p.y + z * p.z + xf[k + 3u].xyz, rest_pos[i - q.a].w);
    let m = cross(y, z) * n.x + cross(z, x) * n.y + cross(x, y) * n.z;
    let l = length(m);
    nrm[i] = vec4f(select(n, m / l, l > 1e-20) * select(1.0, -1.0, dot(x, cross(y, z)) < 0.0), rest_nrm[i - q.a].w);
}
