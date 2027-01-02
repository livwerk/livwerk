struct Cam { pos: vec4f, fwd: vec4f, right: vec4f, up: vec4f }
struct U { me: Cam, near: array<Cam, 4>, size: vec4u, w: vec4f }

@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var<storage, read> kinds: array<vec4u>;
@group(0) @binding(2) var<storage, read_write> out_alb: array<vec4f>;
@group(0) @binding(3) var<storage, read_write> out_back: array<vec4f>;
@group(0) @binding(4) var<storage, read> a: array<vec4f>;
@group(0) @binding(5) var<storage, read> b: array<vec4f>;
@group(0) @binding(6) var<storage, read> c: array<vec2u>;
@group(0) @binding(7) var<storage, read> h: array<vec2u>;
@group(0) @binding(8) var<storage, read> a0: array<vec4f>;
@group(0) @binding(9) var<storage, read> b0: array<vec4f>;
@group(0) @binding(10) var<storage, read> c0: array<vec2u>;
@group(0) @binding(11) var<storage, read> h0: array<vec2u>;
@group(0) @binding(12) var<storage, read> a1: array<vec4f>;
@group(0) @binding(13) var<storage, read> b1: array<vec4f>;
@group(0) @binding(14) var<storage, read> c1: array<vec2u>;
@group(0) @binding(15) var<storage, read> h1: array<vec2u>;
@group(0) @binding(16) var<storage, read> a2: array<vec4f>;
@group(0) @binding(17) var<storage, read> b2: array<vec4f>;
@group(0) @binding(18) var<storage, read> c2: array<vec2u>;
@group(0) @binding(19) var<storage, read> h2: array<vec2u>;
@group(0) @binding(20) var<storage, read> a3: array<vec4f>;
@group(0) @binding(21) var<storage, read> b3: array<vec4f>;
@group(0) @binding(22) var<storage, read> c3: array<vec2u>;
@group(0) @binding(23) var<storage, read> h3: array<vec2u>;

struct Px { rgb: vec3f, alpha: f32, tone: f32, id: u32, depth: f32 }

fn four(v: vec2u) -> vec4f {
    return vec4f(unpack2x16float(v.x), unpack2x16float(v.y));
}

fn ids(j: u32, i: u32) -> u32 {
    if j == 0u { return u32(abs(b0[i].w)); }
    if j == 1u { return u32(abs(b1[i].w)); }
    if j == 2u { return u32(abs(b2[i].w)); }
    if j == 3u { return u32(abs(b3[i].w)); }
    return u32(abs(b[i].w));
}

fn px(j: u32, i: u32) -> Px {
    var p = a[i];
    var q = four(c[i]);
    var r = four(h[i]);
    if j == 0u { p = a0[i]; q = four(c0[i]); r = four(h0[i]); }
    if j == 1u { p = a1[i]; q = four(c1[i]); r = four(h1[i]); }
    if j == 2u { p = a2[i]; q = four(c2[i]); r = four(h2[i]); }
    if j == 3u { p = a3[i]; q = four(c3[i]); r = four(h3[i]); }
    return Px(p.xyz * max(q.xyz, vec3f(0.02)) + r.xyz, q.w, dot(q.xyz, vec3f(0.2126, 0.7152, 0.0722)) + max(1.0 - q.w, 0.0), ids(j, i), p.w);
}

fn still(id: u32) -> bool {
    return id == 0u || (kinds[id - 1u].x & 16u) == 0u;
}

fn settled(j: u32, x: i32, y: i32) -> bool {
    for (var yy = max(y - 2, 0); yy <= min(y + 2, i32(u.size.y) - 1); yy++) {
        for (var xx = max(x - 2, 0); xx <= min(x + 2, i32(u.size.x) - 1); xx++) {
            if !still(ids(j, u32(yy) * u.size.x + u32(xx))) {
                return false;
            }
        }
    }
    return true;
}

fn seen_from(j: u32, p: vec3f) -> vec4f {
    let cam = u.near[j];
    let d = p - cam.pos.xyz;
    let z = dot(d, cam.fwd.xyz);
    if z <= 1e-6 {
        return vec4f(-1.0);
    }
    let size = vec2f(u.size.xy);
    let s = vec2f(dot(d, cam.right.xyz) / (z * cam.pos.w * size.x / size.y), dot(d, cam.up.xyz) / (z * cam.pos.w));
    let q = vec2f((s.x + 1.0) * 0.5, (1.0 - s.y) * 0.5) * size - 0.5;
    if q.x < 0.0 || q.y < 0.0 || q.x > size.x - 1.0 || q.y > size.y - 1.0 {
        return vec4f(-1.0);
    }
    let o = vec2i(q);
    if !settled(j, o.x, o.y) {
        return vec4f(-1.0);
    }
    let f = q - vec2f(o);
    var sum = vec4f(0.0);
    for (var t = 0; t < 4; t++) {
        let e = vec2i(t & 1, t >> 1u);
        let at = min(o + e, vec2i(u.size.xy) - 1);
        let v = px(j, u32(at.y) * u.size.x + u32(at.x));
        sum += vec4f(v.rgb, v.tone) * select(1.0 - f.x, f.x, e.x == 1) * select(1.0 - f.y, f.y, e.y == 1);
    }
    return sum;
}

@compute @workgroup_size(8, 8)
fn calm(@builtin(global_invocation_id) g: vec3u) {
    if g.x >= u.size.x || g.y >= u.size.y {
        return;
    }
    let i = g.y * u.size.x + g.x;
    let own = four(c[i]);
    let fog = (u.size.w & 1u) != 0u;
    out_alb[i] = vec4f(own.xyz, select(0.0, max(1.0 - own.w, 0.0), fog));
    out_back[i] = vec4f(four(h[i]).xyz, 0.0);
    if !fog || u.size.z == 0u {
        return;
    }
    var lo = 1.0;
    var hi = 0.0;
    for (var y = max(i32(g.y) - 1, 0); y <= min(i32(g.y) + 1, i32(u.size.y) - 1); y++) {
        for (var x = max(i32(g.x) - 1, 0); x <= min(i32(g.x) + 1, i32(u.size.x) - 1); x++) {
            let v = four(c[u32(y) * u.size.x + u32(x)]).w;
            lo = min(lo, v);
            hi = max(hi, v);
        }
    }
    if lo >= 1.0 || hi <= 0.0 || !settled(9u, i32(g.x), i32(g.y)) {
        return;
    }
    var hits = vec2f(0.0);
    var m1 = vec3f(0.0);
    var m2 = vec3f(0.0);
    var n = 0.0;
    for (var y = max(i32(g.y) - 2, 0); y <= min(i32(g.y) + 2, i32(u.size.y) - 1); y++) {
        for (var x = max(i32(g.x) - 2, 0); x <= min(i32(g.x) + 2, i32(u.size.x) - 1); x++) {
            let v = px(9u, u32(y) * u.size.x + u32(x));
            if v.id != 0u {
                hits += vec2f(v.depth, 1.0);
            }
            m1 += v.rgb;
            m2 += v.rgb * v.rgb;
            n += 1.0;
        }
    }
    if hits.y == 0.0 {
        return;
    }
    let mean = m1 / n;
    let dev = sqrt(max(m2 / n - mean * mean, vec3f(0.0))) * 1.6 + 0.02 * mean;
    let me = px(9u, i);
    let size = vec2f(u.size.xy);
    let s = (vec2f(g.xy) + 0.5) / size * 2.0 - 1.0;
    let d = normalize(u.me.fwd.xyz + u.me.right.xyz * (s.x * u.me.pos.w * size.x / size.y) - u.me.up.xyz * (s.y * u.me.pos.w));
    let p = u.me.pos.xyz + d * select(hits.x / hits.y, me.depth, me.id != 0u);
    var sum = vec4f(me.rgb, me.tone);
    var all = 1.0;
    for (var j = 0u; j < u.size.z; j++) {
        let v = seen_from(j, p);
        if v.w >= 0.0 {
            sum += vec4f(clamp(v.xyz, mean - dev, mean + dev), v.w) * u.w[j];
            all += u.w[j];
        }
    }
    sum /= all;
    out_alb[i] = vec4f(0.0, 0.0, 0.0, max(sum.w, 0.0));
    out_back[i] = vec4f(sum.xyz, 1.0);
}
