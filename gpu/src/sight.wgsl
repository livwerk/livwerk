struct Ask { size: vec4u, want: vec4f, more: vec4f, key: vec4f }

@group(0) @binding(30) var<uniform> ask: Ask;
@group(0) @binding(31) var<storage, read> flats: array<vec4u>;
@group(0) @binding(32) var<storage, read> flat_px: array<vec4f>;
@group(0) @binding(33) var<storage, read_write> dots: array<u32>;

struct Dot { alb: vec3f, z: f32, n: vec3f, id: u32, p: vec3f, veil: u32, stain: vec3f, lit: f32, glow: f32, shine: f32, rough: f32, metal: f32, wet: f32, hair: u32, shut: f32, gone: f32 }

fn stair(lo: f32, hi: f32, x: f32) -> f32 {
    let t = clamp((x - lo) / (hi - lo), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

fn unit(x: u32, y: u32, k: u32) -> f32 {
    return f32(hash3(i32(x), i32(y), 77, k) >> 8u) / 16777216.0;
}

fn lab(c: vec3f) -> vec3f {
    let q = pow(max(vec3f(dot(c, vec3f(0.41222147, 0.53633254, 0.051445995)), dot(c, vec3f(0.2119035, 0.68069955, 0.10739696)), dot(c, vec3f(0.08830246, 0.28171884, 0.6299787))), vec3f(0.0)), vec3f(1.0 / 3.0));
    return vec3f(dot(q, vec3f(0.21045426, 0.7936178, -0.004072047)), dot(q, vec3f(1.9779985, -2.4285922, 0.4505937)), dot(q, vec3f(0.025904037, 0.78277177, -0.80867577)));
}

fn unlab(l: vec3f) -> vec3f {
    let r = vec3f(l.x + 0.39633778 * l.y + 0.21580376 * l.z, l.x - 0.105561346 * l.y - 0.06385417 * l.z, l.x - 0.08948418 * l.y - 1.2914855 * l.z);
    let q = r * r * r;
    return max(vec3f(dot(q, vec3f(4.0767417, -3.3077116, 0.23096994)), dot(q, vec3f(-1.268438, 2.6097574, -0.3413194)), dot(q, vec3f(-0.0041960863, -0.7034186, 1.7076147))), vec3f(0.0));
}

fn mip(at: u32, uv: vec2f) -> vec3f {
    let m = flats[at];
    let x = uv.x * f32(m.y) - 0.5;
    let y = uv.y * f32(m.z) - 0.5;
    let i = vec2u(wrapi(floor(x), m.y), wrapi(floor(x) + 1.0, m.y));
    let j = vec2u(wrapi(floor(y), m.z), wrapi(floor(y) + 1.0, m.z));
    let a = mix(flat_px[m.x + j.x * m.y + i.x].xyz, flat_px[m.x + j.x * m.y + i.y].xyz, x - floor(x));
    let b = mix(flat_px[m.x + j.y * m.y + i.x].xyz, flat_px[m.x + j.y * m.y + i.y].xyz, x - floor(x));
    return mix(a, b, y - floor(y));
}

fn flat_at(t: u32, uv: vec2f, dense: f32) -> vec3f {
    let f = flats[t * 2u];
    let first = flats[f.x];
    let full = bitcast<f32>(flats[t * 2u + 1u].x);
    let l = min(log2(max(dense * sqrt(f32(first.y * first.z)) / full, 1.0)), f32(f.y) - 1.0);
    let k = u32(l);
    let c = mix(mip(f.x + k, uv), mip(f.x + min(k + 1u, f.y - 1u), uv), l - f32(k));
    if f.w == 0u {
        return c;
    }
    let q = lab(c);
    var best = q;
    var far = 1e30;
    for (var i = 0u; i < f.w; i++) {
        let d = flat_px[f.z + i].xyz - q;
        if dot(d, d) < far {
            far = dot(d, d);
            best = flat_px[f.z + i].xyz;
        }
    }
    return unlab(best);
}

fn simple(s: Surf, base: vec3f, z: f32) -> vec3f {
    let m = mats[s.mat];
    if m.tex.x < 0 || is_fur(s.who) || flats[u32(max(m.tex.x, 0)) * 2u].y == 0u {
        return base;
    }
    let t = u32(m.tex.x);
    let p = tri_w(s.tri, 0u, s.who);
    let area = length(cross(tri_w(s.tri, 1u, s.who) - p, tri_w(s.tri, 2u, s.who) - p));
    let a = uvs[s.tri * 3u + 1u] - uvs[s.tri * 3u];
    let b = uvs[s.tri * 3u + 2u] - uvs[s.tri * 3u];
    let full = bitcast<f32>(flats[t * 2u + 1u].x);
    let dense = sqrt(abs(a.x * b.y - a.y * b.x) / max(area, 1e-16)) * full;
    var c = flat_at(t, s.uv, dense * select(z, 1.0, P.cam_fwd.w >= 0.0) * ask.more.y * ask.want.x) * m.base.xyz * s.col.xyz * m.c.xyz;
    for (var i = 0u; i < m.info.y; i++) {
        c += (pats[u32(m.h.y) + i].a.xyz - c) * layer_k(m, i, s);
    }
    return c;
}

fn dark(o: vec3f, d: vec3f, far: f32) -> f32 {
    let seed = ray_seed(o, d);
    var clear = 0.0;
    var rq: ray_query;
    rayQueryInitialize(&rq, tlas, RayDesc(RAY_FLAG_TERMINATE_ON_FIRST_HIT, 0xffu, 1e-4, far, o, d));
    while rayQueryProceed(&rq) {
        let c = rayQueryGetCandidateIntersection(&rq);
        let who = who_of(c.instance_custom_data);
        let t = tri_of(c.instance_custom_data, c.geometry_index, c.primitive_index);
        if c.kind != RAY_QUERY_INTERSECTION_TRIANGLE || !accept(t, who, c.barycentrics.x, c.barycentrics.y, 1u, seed) {
            continue;
        }
        var own = tmeta[t].x;
        if who != 0u {
            own += insts[who - 1u].d.z;
        }
        if mats[own].e.x < 0.35 {
            rayQueryConfirmIntersection(&rq);
        } else {
            clear += 0.1;
        }
    }
    return select(min(clear, 0.34), 1.0, rayQueryGetCommittedIntersection(&rq).kind == RAY_QUERY_INTERSECTION_TRIANGLE);
}

fn side_of(n: vec3f) -> vec3f {
    return norm_or(cross(select(Y3, X3, abs(n.y) > 0.9), n), X3);
}

fn open_to(p: vec3f, n: vec3f, at: vec2u) -> f32 {
    let key = ask.key.xyz;
    if dot(n, key) <= 0.02 {
        return 0.0;
    }
    let many = select(1u, 6u, ask.want.y > 0.0);
    let t = side_of(key);
    let b = cross(key, t);
    let own = unit(at.x, at.y, ask.size.w + 3u);
    var hit = 0.0;
    for (var k = 0u; k < many; k++) {
        let a = (f32(k) + own) / f32(many) * 2.0 * PI;
        let r = ask.want.y * sqrt((f32(k) + 0.5) / f32(many));
        hit += dark(p, normalize(key + t * (r * cos(a)) + b * (r * sin(a))), 1e9);
    }
    return 1.0 - hit / f32(many);
}

fn shut_in(p: vec3f, n: vec3f, at: vec2u) -> f32 {
    let t = side_of(n);
    let b = cross(n, t);
    let o = p + n * (2e-4 * (1.0 + length(p)));
    let own = unit(at.x, at.y, ask.size.w + 11u);
    let off = unit(at.x, at.y, ask.size.w + 12u);
    let rays = u32(ask.more.x);
    var hit = 0.0;
    for (var k = 0u; k < rays; k++) {
        let a = fract(f32(k) * 0.618034 + own) * 2.0 * PI;
        let r2 = (f32(k) + off) / f32(rays);
        let r = sqrt(r2);
        hit += f32(dark(o, t * (r * cos(a)) + b * (r * sin(a)) + n * sqrt(1.0 - r2), ask.want.z) >= 1.0);
    }
    return hit / f32(rays);
}

fn glint(n: vec3f, d: vec3f) -> f32 {
    let half = normalize(ask.key.xyz - d);
    let h = norm_or(vec3f(half.x, 0.0, half.z), Y3);
    let m = norm_or(vec3f(n.x, 0.0, n.z), Y3);
    let turn = vec2f(sin(radians(17.0)), cos(radians(17.0)));
    let wall = 1.0 - stair(0.45, 0.6, abs(n.y));
    let bar = max(stair(0.986, 0.989, dot(m, h)), stair(0.9975, 0.9982, dot(m, vec3f(h.x * turn.y + h.z * turn.x, 0.0, h.z * turn.y - h.x * turn.x))));
    return max(stair(0.985, 0.99, dot(n, half)), bar * wall * 0.92);
}

fn see(o0: vec3f, d: vec3f, far: f32, at: vec2u) -> Dot {
    var out = Dot();
    out.z = far;
    out.stain = vec3f(1.0);
    var o = o0;
    var gone = 0.0;
    var inside = vec3f(0.0);
    var held = false;
    var next: Surf;
    for (var i = 0u; i < upto(16u); i++) {
        var s = next;
        if !held {
            let h = closest(o, d, 1e-4, far, true);
            if !h.found {
                break;
            }
            s = surf_at(h.tri, h.u, h.v, h.who);
        }
        held = false;
        let m = mats[s.mat];
        let long = distance(s.p, o0) - gone;
        gone += long;
        out.stain *= max(exp(-inside * long), vec3f(0.04));
        var n = select(s.n, -s.n, dot(s.n, d) > 0.0);
        let base = base_at(s);
        let blend = m.info.x == 2u;
        let sheer = select(select(0.0, 1.0 - base.w, blend), 1.0, m.e.x > 0.35);
        let past = 1e-4 * (1.0 + length(s.p));
        if sheer > 0.02 && !(blend && base.w > 0.9) {
            let front = dot(s.ng, d) < 0.0;
            inside = select(vec3f(0.0), m.g.xyz, front);
            if out.veil == 0u {
                out.veil = s.obj + 1u;
                out.z = gone;
            }
            let edge = 1.0 - max(dot(n, -d), 0.0);
            let dyed = max(max(max(m.g.x, m.g.y), m.g.z), 0.0);
            let body = ask.want.w * select(0.35, 1.0, front) * (1.0 - 0.85 * stair(1.0, 12.0, dyed));
            let hue = mix(vec3f(0.8, 0.91, 0.94), vec3f(0.42, 0.6, 0.7), stair(0.6, 0.78, edge));
            out.stain *= (1.0 - body * (1.0 - hue)) * (1.0 - 0.7 * (1.0 - min(base.xyz, vec3f(1.0))));
            o = s.p + d * past;
            if front {
                out.shine = max(max(out.shine, glint(n, d)), stair(0.86, 0.93, edge) * 0.7);
                continue;
            }
            var start = 0.0;
            for (var k = 0u; k < upto(4u); k++) {
                let h = closest(s.p - d * (2.0 * past), d, start, 4.0 * past, true);
                if !h.found {
                    break;
                }
                next = surf_at(h.tri, h.u, h.v, h.who);
                if dot(next.ng, d) < 0.0 && mats[next.mat].e.x < 0.35 {
                    held = true;
                    break;
                }
                start = h.t + past * 1e-3;
            }
            continue;
        }
        var p = s.p + s.ng * select(past, -past, dot(s.ng, d) > 0.0);
        let r = rmc(s);
        let e = emit_at(s, base);
        let peak = max(max(e.x, e.y), e.z);
        let furry = is_fur(s.who);
        var strand = 1.0;
        if furry {
            n = norm_or(n * 0.35 + fur_way(), n);
            p += ask.key.xyz * ask.more.z;
            strand = 0.74 + 0.34 * clamp(s.uv.y, 0.0, 1.0);
        }
        if peak > 0.02 {
            out.alb = e / peak * strand;
        } else {
            out.alb = simple(s, base.xyz, gone) * strand;
        }
        out.n = n;
        out.p = s.p;
        out.gone = gone;
        if out.veil == 0u {
            out.z = gone;
        }
        out.id = s.obj + 1u;
        out.lit = open_to(p, n, at);
        out.glow = peak;
        out.rough = select(r.x, min(r.x, 0.2 + 0.3 * m.b.z), r.z > 0.3);
        out.metal = r.y;
        out.wet = r.z;
        out.hair = u32(furry || m.h.w > 0.0);
        break;
    }
    return out;
}

fn fold(n: vec3f) -> vec2f {
    let p = n.xy / max(abs(n.x) + abs(n.y) + abs(n.z), 1e-9);
    return select((1.0 - abs(p.yx)) * select(vec2f(-1.0), vec2f(1.0), p >= vec2f(0.0)), p, n.z >= 0.0);
}

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
    let aa = u32(ask.more.w);
    let size = P.dims.xy * aa;
    let at = vec2u(id.x, id.y + ask.size.x);
    if at.x >= size.x || id.y >= ask.size.y || at.y >= size.y {
        return;
    }
    let sx = (f32(at.x) + 0.5) / f32(size.x) * 2.0 - 1.0 - P.lens.x;
    let sy = 1.0 - (f32(at.y) + 0.5) / f32(size.y) * 2.0 - P.lens.y;
    var o = P.cam_pos.xyz;
    var d = P.cam_fwd.xyz;
    if P.cam_fwd.w >= 0.0 {
        o += P.cam_right.xyz * (sx * P.cam_fwd.w * P.cam_right.w) + P.cam_up.xyz * (sy * P.cam_fwd.w);
    } else {
        d = normalize(d + P.cam_right.xyz * (sx * P.cam_pos.w * P.cam_right.w) + P.cam_up.xyz * (sy * P.cam_pos.w));
    }
    var dot_ = see(o, d, P.lens.w, at);
    if all(at % aa == vec2u(aa / 2u)) && dot_.id != 0u && dot_.hair == 0u && ask.more.x > 0.0 {
        dot_.shut = shut_in(dot_.p, dot_.n, at / aa);
    }
    let to = (id.y * size.x + at.x) * 9u;
    dots[to] = pack2x16float(min(dot_.alb.xy, vec2f(65000.0)));
    dots[to + 1u] = pack2x16float(min(vec2f(dot_.alb.z, dot_.glow), vec2f(65000.0)));
    dots[to + 2u] = pack2x16snorm(fold(dot_.n));
    dots[to + 3u] = bitcast<u32>(dot_.z);
    dots[to + 4u] = bitcast<u32>(dot_.gone);
    dots[to + 5u] = dot_.id | dot_.hair << 31u;
    dots[to + 6u] = dot_.veil | u32(dot_.shut * 255.0 + 0.5) << 24u;
    dots[to + 7u] = pack4x8unorm(vec4f(dot_.stain, dot_.shine));
    dots[to + 8u] = pack4x8unorm(vec4f(dot_.lit, dot_.rough, dot_.metal, dot_.wet));
}
