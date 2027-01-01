struct Q { first: u32, strands: u32, segs: u32, vert: u32 }
@group(0) @binding(0) var<uniform> q: Q;
@group(0) @binding(1) var<storage, read> pts: array<vec4f>;
@group(0) @binding(2) var<storage, read_write> verts: array<vec4f>;

const PI = 3.1415927;

fn norm_or(v: vec3f, d: vec3f) -> vec3f {
    let l = length(v);
    if l > 1e-20 {
        return v / l;
    }
    return d;
}

fn perp(n: vec3f) -> vec3f {
    let a = select(vec3f(1.0, 0.0, 0.0), vec3f(0.0, 1.0, 0.0), abs(n.y) < 0.9);
    return norm_or(cross(a, n), vec3f(0.0));
}

fn along(base: u32, i: u32) -> vec3f {
    return norm_or(pts[base + min(i + 1u, q.segs)].xyz - pts[base + max(i, 1u) - 1u].xyz, vec3f(0.0, 1.0, 0.0));
}

@compute @workgroup_size(256)
fn main(@builtin(global_invocation_id) id: vec3u, @builtin(num_workgroups) n: vec3u) {
    let strand = id.x + id.y * n.x * 256u;
    if strand >= q.strands {
        return;
    }
    let base = q.first + strand * (q.segs + 1u);
    let t0 = along(base, 0u);
    let a = f32((strand * 0x9e3779b9u) >> 16u) * (PI / 65536.0);
    let p = perp(t0);
    let to = p * cos(a) + cross(t0, p) * sin(a);
    for (var i = 0u; i <= q.segs; i++) {
        let t = along(base, i);
        let flat = to - t * dot(to, t);
        let s = select(norm_or(flat, vec3f(1.0, 0.0, 0.0)), perp(t), length(flat) < 0.05);
        let c = cross(t, s);
        let o = pts[base + i];
        let at = q.vert + (strand * (q.segs + 1u) + i) * 4u;
        verts[at] = vec4f(o.xyz - s * o.w, 0.0);
        verts[at + 1u] = vec4f(o.xyz + s * o.w, 0.0);
        verts[at + 2u] = vec4f(o.xyz - c * o.w, 0.0);
        verts[at + 3u] = vec4f(o.xyz + c * o.w, 0.0);
    }
}
