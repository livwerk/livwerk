@group(0) @binding(13) var<storage, read_write> acc_rgb: array<vec4f>;
@group(0) @binding(14) var<storage, read_write> acc_alb: array<vec4f>;
@group(0) @binding(15) var<storage, read_write> acc_nrm: array<vec4f>;
@group(0) @binding(16) var<storage, read_write> acc_dep: array<vec4u>;

var<private> spot: vec2u;

struct Hit { found: bool, t: f32, tri: u32, u: f32, v: f32, who: u32 }

fn who_of(part: u32) -> u32 {
    return max(part, 1u) - 1u;
}

fn tri_of(part: u32, geo: u32, prim: u32) -> u32 {
    if is_fur(who_of(part)) {
        return prim;
    }
    if part > 1u {
        let d = insts[part - 2u].d;
        return prim + select(d.y, d.x, geo == 0u);
    }
    return prim + P.starts[part * 2u + geo];
}

fn closest(o: vec3f, d: vec3f, tmin: f32, tmax: f32, alpha: bool) -> Hit {
    var rq: ray_query;
    let flags = select(RAY_FLAG_FORCE_OPAQUE, RAY_FLAG_NONE, alpha);
    rayQueryInitialize(&rq, tlas, RayDesc(flags, 0xffu, tmin, tmax, o, d));
    while rayQueryProceed(&rq) {
        let c = rayQueryGetCandidateIntersection(&rq);
        if c.kind == RAY_QUERY_INTERSECTION_TRIANGLE && accept(tri_of(c.instance_custom_data, c.geometry_index, c.primitive_index), who_of(c.instance_custom_data), c.barycentrics.x, c.barycentrics.y, 0u, 0u) {
            rayQueryConfirmIntersection(&rq);
        }
    }
    let h = rayQueryGetCommittedIntersection(&rq);
    if h.kind != RAY_QUERY_INTERSECTION_TRIANGLE {
        return Hit(false, 0.0, 0u, 0.0, 0.0, 0u);
    }
    return Hit(true, h.t, tri_of(h.instance_custom_data, h.geometry_index, h.primitive_index), h.barycentrics.x, h.barycentrics.y, who_of(h.instance_custom_data));
}

fn blocked(o: vec3f, d: vec3f, far: f32) -> bool {
    let seed = ray_seed(o, d);
    var rq: ray_query;
    rayQueryInitialize(&rq, tlas, RayDesc(RAY_FLAG_TERMINATE_ON_FIRST_HIT, 0xffu, 1e-4, far, o, d));
    while rayQueryProceed(&rq) {
        let c = rayQueryGetCandidateIntersection(&rq);
        if c.kind == RAY_QUERY_INTERSECTION_TRIANGLE && accept(tri_of(c.instance_custom_data, c.geometry_index, c.primitive_index), who_of(c.instance_custom_data), c.barycentrics.x, c.barycentrics.y, 1u, seed) {
            rayQueryConfirmIntersection(&rq);
        }
    }
    return rayQueryGetCommittedIntersection(&rq).kind == RAY_QUERY_INTERSECTION_TRIANGLE;
}

fn sheds(o: vec3f, d: vec3f, far: f32) -> vec4f {
    let seed = ray_seed(o, d);
    var k = vec3f(1.0);
    var tau = vec3f(0.0);
    var through = 0.0;
    var rq: ray_query;
    rayQueryInitialize(&rq, tlas, RayDesc(RAY_FLAG_TERMINATE_ON_FIRST_HIT, 0xffu, 1e-4, far, o, d));
    while rayQueryProceed(&rq) {
        let c = rayQueryGetCandidateIntersection(&rq);
        if c.kind != RAY_QUERY_INTERSECTION_TRIANGLE {
            continue;
        }
        let who = who_of(c.instance_custom_data);
        let t = tri_of(c.instance_custom_data, c.geometry_index, c.primitive_index);
        if !accept(t, who, c.barycentrics.x, c.barycentrics.y, 1u, seed) {
            continue;
        }
        var own = tmeta[t].x;
        if who != 0u {
            own += insts[who - 1u].d.z;
        }
        let m = mats[own];
        if m.e.x <= 0.0 {
            rayQueryConfirmIntersection(&rq);
            continue;
        }
        let p0 = tri_w(t, 0u, who);
        let n = norm_or(cross(tri_w(t, 1u, who) - p0, tri_w(t, 2u, who) - p0), Y3);
        let f0 = ((1.0 - m.e.y) / (1.0 + m.e.y)) * ((1.0 - m.e.y) / (1.0 + m.e.y));
        k = k * m.base.xyz * m.c.xyz * (m.e.x * (1.0 - m.a.w) * (1.0 - schlick(f0, abs(dot(n, d)))));
        through = 1.0;
        tau += m.g.xyz * select(c.t, -c.t, dot(n, d) < 0.0);
    }
    if rayQueryGetCommittedIntersection(&rq).kind == RAY_QUERY_INTERSECTION_TRIANGLE {
        return vec4f(0.0);
    }
    return vec4f(k * exp(-max(tau, vec3f(0.0))), through);
}

fn ray_seed(o: vec3f, d: vec3f) -> u32 {
    var h = 0x811c9dc5u;
    h = (h ^ bitcast<u32>(o.x)) * 0x01000193u;
    h = (h ^ bitcast<u32>(o.y)) * 0x01000193u;
    h = (h ^ bitcast<u32>(o.z)) * 0x01000193u;
    h = (h ^ bitcast<u32>(d.x)) * 0x01000193u;
    h = (h ^ bitcast<u32>(d.y)) * 0x01000193u;
    h = (h ^ bitcast<u32>(d.z)) * 0x01000193u;
    return h;
}

fn hash01(x0: u32) -> f32 {
    var x = x0;
    x = x ^ (x >> 16u);
    x = x * 0x7feb352du;
    x = x ^ (x >> 15u);
    x = x * 0x846ca68bu;
    x = x ^ (x >> 16u);
    return f32(x >> 8u) / 16777216.0;
}

fn perp(n: vec3f) -> vec3f {
    let a = select(X3, Y3, abs(n.y) < 0.9);
    return norm_or(cross(a, n), vec3f(0.0));
}

fn cosine(n: vec3f) -> vec3f {
    let u = rnd();
    let v = rnd();
    let rad = sqrt(u);
    let phi = 2.0 * PI * v;
    let t = perp(n);
    let b = cross(n, t);
    return norm_or(t * (rad * cos(phi)) + b * (rad * sin(phi)) + n * sqrt(max(1.0 - u, 0.0)), vec3f(0.0));
}

fn in_cone_cos(d: vec3f, omc: f32) -> vec3f {
    let cz = 1.0 - rnd() * omc;
    let phi = 2.0 * PI * rnd();
    let sz = sqrt(max(1.0 - cz * cz, 0.0));
    let t = perp(d);
    let b = cross(d, t);
    return norm_or(t * (sz * cos(phi)) + b * (sz * sin(phi)) + d * cz, vec3f(0.0));
}

fn refl(d: vec3f, n: vec3f) -> vec3f {
    return d + n * (-2.0 * dot(d, n));
}

fn ggx_normal(n: vec3f, rough: f32) -> vec3f {
    let a = max(rough * rough, MIN_ALPHA);
    let u = rnd();
    let phi = 2.0 * PI * rnd();
    let ct = sqrt(max((1.0 - u) / (1.0 + (a * a - 1.0) * u), 0.0));
    let st = sqrt(max(1.0 - ct * ct, 0.0));
    let t = perp(n);
    let b = cross(n, t);
    return norm_or(t * (st * cos(phi)) + b * (st * sin(phi)) + n * ct, vec3f(0.0));
}

fn schlick(f0: f32, c: f32) -> f32 {
    let k = clamp(1.0 - c, 0.0, 1.0);
    return f0 + (1.0 - f0) * k * k * k * k * k;
}

struct Under { ok: bool, p: vec3f, n: vec3f, k: vec3f }

fn walk_under(s: Surf, n: vec3f, radius: f32, tint: vec3f) -> Under {
    var p = s.p + n * (-1e-4 * (1.0 + length(s.p)));
    var d = cosine(-n);
    var k = vec3f(1.0);
    for (var i = 0u; i < upto(24u); i++) {
        let step = -log(max(1.0 - rnd(), 1e-6)) * radius;
        let h = closest(p, d, 0.0, step, false);
        if h.found {
            let o = surf_at(h.tri, h.u, h.v, h.who);
            let on = select(-o.ng, o.ng, dot(o.ng, d) > 0.0);
            return Under(true, o.p + on * (1e-4 * (1.0 + length(o.p))), on, k);
        }
        p = p + d * step;
        d = rnd_dir();
        k = k * tint;
    }
    return Under(false, vec3f(0.0), vec3f(0.0), vec3f(0.0));
}
