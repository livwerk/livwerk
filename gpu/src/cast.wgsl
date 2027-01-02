enable wgpu_ray_query;

struct U { many: u32, rays: u32, apart: u32, first: u32 }
struct Probe { o: vec3f, reach: f32, n: vec3f, phase: f32, who: u32, a: u32, b: u32, c: u32 }

@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var tlas: acceleration_structure;
@group(0) @binding(2) var<storage, read> probes: array<Probe>;
@group(0) @binding(3) var<storage, read> owners: array<u32>;
@group(0) @binding(4) var<storage, read> insts: array<u32>;
@group(0) @binding(5) var<storage, read_write> open: array<f32>;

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

fn owner(inst: u32, tri: u32) -> u32 {
    if inst == 0u {
        return owners[tri];
    }
    return insts[inst - 1u];
}

fn near(o: vec3f, d: vec3f, reach: f32, who: u32) -> f32 {
    var rq: ray_query;
    rayQueryInitialize(&rq, tlas, RayDesc(select(RAY_FLAG_FORCE_OPAQUE, RAY_FLAG_FORCE_NO_OPAQUE, u.apart != 0u), 0xffu, 0.0, reach, o, d));
    while rayQueryProceed(&rq) {
        let c = rayQueryGetCandidateIntersection(&rq);
        if c.kind == RAY_QUERY_INTERSECTION_TRIANGLE && owner(c.instance_custom_data, c.primitive_index) != who {
            rayQueryConfirmIntersection(&rq);
        }
    }
    let h = rayQueryGetCommittedIntersection(&rq);
    if h.kind != RAY_QUERY_INTERSECTION_TRIANGLE {
        return 1.0;
    }
    return min(h.t / reach, 1.0) * 0.8;
}

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x + u.first;
    if id.x >= u.many {
        return;
    }
    let p = probes[i];
    let t = perp(p.n);
    let b = cross(p.n, t);
    var sum = 0.0;
    for (var s = 0u; s < u.rays; s++) {
        let k = (f32(s) + 0.5) / f32(u.rays);
        let a = 2.399963 * f32(s) + p.phase;
        let r = sqrt(k);
        sum += near(p.o, norm_or(t * (r * cos(a)) + b * (r * sin(a)) + p.n * sqrt(1.0 - k), p.n), p.reach, p.who);
    }
    open[i] = sum / f32(u.rays);
}
