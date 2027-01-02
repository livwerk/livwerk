struct Cam { pos: vec4f, fwd: vec4f, right: vec4f, up: vec4f }
struct U { me: Cam, was: Cam, size: vec4u, k: vec4f }

@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var<storage, read> a: array<vec4f>;
@group(0) @binding(2) var<storage, read> b: array<vec4f>;
@group(0) @binding(3) var<storage, read> c: array<vec2u>;
@group(0) @binding(4) var<storage, read> h: array<vec2u>;
@group(0) @binding(5) var<storage, read> rel: array<vec4f>;
@group(0) @binding(6) var<storage, read> moves: array<vec4f>;
@group(0) @binding(7) var<storage, read> a0: array<vec4f>;
@group(0) @binding(8) var<storage, read> b0: array<vec4f>;
@group(0) @binding(9) var<storage, read> c0: array<vec2u>;
@group(0) @binding(10) var<storage, read> h0: array<vec2u>;
@group(0) @binding(11) var<storage, read_write> a1: array<vec4f>;
@group(0) @binding(12) var<storage, read_write> b1: array<vec4f>;
@group(0) @binding(13) var<storage, read_write> c1: array<vec2u>;
@group(0) @binding(14) var<storage, read_write> h1: array<vec2u>;
@group(0) @binding(15) var<storage, read> kinds: array<vec4u>;

struct Px { rgb: vec3f, alb: vec4f, nrm: vec3f, back: vec4f }

fn four(v: vec2u) -> vec4f {
    return vec4f(unpack2x16float(v.x), unpack2x16float(v.y));
}

fn two(v: vec4f) -> vec2u {
    return vec2u(pack2x16float(v.xy), pack2x16float(v.zw));
}

fn mine(i: u32) -> Px {
    let q = four(c[i]);
    return Px(a[i].xyz * max(q.xyz, vec3f(0.02)), q, b[i].xyz, four(h[i]));
}

fn past(i: u32) -> Px {
    let q = four(c0[i]);
    return Px(a0[i].xyz * max(q.xyz, vec3f(0.02)), q, b0[i].xyz, four(h0[i]));
}

fn ray(at: vec2f) -> vec3f {
    let size = vec2f(u.size.xy);
    let s = (at + 0.5) / size * 2.0 - 1.0;
    return normalize(u.me.fwd.xyz + u.me.right.xyz * (s.x * u.me.pos.w * size.x / size.y) - u.me.up.xyz * (s.y * u.me.pos.w));
}

fn keep(i: u32, p: Px, n: f32) {
    a1[i] = vec4f(p.rgb / max(p.alb.xyz, vec3f(0.02)), a[i].w);
    b1[i] = vec4f(p.nrm, b[i].w);
    c1[i] = two(p.alb);
    h1[i] = two(vec4f(p.back.xyz, n));
}

@compute @workgroup_size(8, 8)
fn settle(@builtin(global_invocation_id) g: vec3u) {
    let size = vec2i(u.size.xy);
    let at = vec2i(g.xy);
    if any(at >= size) {
        return;
    }
    let i = g.y * u.size.x + g.x;
    let own = mine(i);
    keep(i, own, u.k.w);
    let edge = b[i].w <= 0.0;
    var lead = i;
    var furry = false;
    var deep = vec2f(1e30, 0.0);
    for (var y = max(at.y - 1, 0); y <= min(at.y + 1, size.y - 1); y++) {
        for (var x = max(at.x - 1, 0); x <= min(at.x + 1, size.x - 1); x++) {
            let j = u32(y * size.x + x);
            let who = u32(abs(b[j].w));
            if who == 0u {
                continue;
            }
            if (kinds[who - 1u].x & 7u) == 2u {
                furry = true;
                deep = vec2f(min(deep.x, a[j].w), max(deep.y, a[j].w));
            }
            if edge && (b[lead].w == 0.0 || a[j].w < a[lead].w) {
                lead = j;
            }
        }
    }
    let id = u32(abs(b[lead].w));
    if u.size.z == 0u || id == 0u {
        return;
    }
    let from_ = vec2f(f32(lead % u.size.x), f32(lead / u.size.x));
    let p = u.me.pos.xyz + ray(from_) * a[lead].w;
    var to = vec4f(0.0);
    if u.k.x > 0.5 {
        to = moves[lead];
    }
    let r = (id - 1u) * 4u;
    if to.w < 0.0 || (to.w == 0.0 && rel[r].w == 0.0) {
        return;
    }
    let reach = (deep.y - deep.x) + 0.01 * a[lead].w;
    var nn = own.nrm;
    if to.w == 0.0 {
        to = vec4f(rel[r].xyz * p.x + rel[r + 1u].xyz * p.y + rel[r + 2u].xyz * p.z + rel[r + 3u].xyz, 0.0);
        nn = normalize(rel[r].xyz * nn.x + rel[r + 1u].xyz * nn.y + rel[r + 2u].xyz * nn.z + vec3f(1e-20));
    }
    let q = to.xyz - p + u.me.pos.xyz + ray(vec2f(at)) * a[lead].w - u.was.pos.xyz;
    let z = dot(q, u.was.fwd.xyz);
    if z < 1e-6 {
        return;
    }
    let wide = vec2f(size);
    let s = vec2f(dot(q, u.was.right.xyz) / (z * u.was.pos.w * wide.x / wide.y), -dot(q, u.was.up.xyz) / (z * u.was.pos.w));
    var spot = (s + 1.0) * 0.5 * wide - 0.5;
    spot = select(spot, round(spot), abs(spot - round(spot)) < vec2f(0.01));
    let base = floor(spot);
    let f = spot - base;
    let far = length(q);
    var sum = Px(vec3f(0.0), vec4f(0.0), vec3f(0.0), vec4f(0.0));
    var whole = 0.0;
    var count = 1e9;
    for (var t = 0u; t < 4u; t++) {
        let o = vec2i(i32(t & 1u), i32(t >> 1u));
        let e = vec2i(base) + o;
        let w = select(1.0 - f.x, f.x, o.x == 1) * select(1.0 - f.y, f.y, o.y == 1);
        if w < 1e-3 || any(e < vec2i(0)) || any(e >= size) {
            continue;
        }
        let j = u32(e.y * size.x + e.x);
        let v = b0[j];
        let gap = abs(a0[j].w - far);
        let same = edge || (furry && gap < reach) || (!furry && u32(abs(v.w)) == id && v.w > 0.0 && gap < 0.02 * far + 1e-3 && dot(v.xyz, nn) > 0.6);
        if !same {
            continue;
        }
        let x = past(j);
        sum = Px(sum.rgb + x.rgb * w, sum.alb + x.alb * w, sum.nrm + x.nrm * w, sum.back + x.back * w);
        whole += w;
        count = min(count, x.back.w);
    }
    if whole < 0.3 {
        return;
    }
    var m1 = vec3f(0.0);
    var m2 = vec3f(0.0);
    var n = 0.0;
    for (var y = max(at.y - 2, 0); y <= min(at.y + 2, size.y - 1); y++) {
        for (var x = max(at.x - 2, 0); x <= min(at.x + 2, size.x - 1); x++) {
            let j = u32(y * size.x + x);
            if edge || (furry && abs(a[j].w - a[i].w) < reach) || u32(abs(b[j].w)) == id {
                let v = mine(j).rgb;
                m1 += v;
                m2 += v * v;
                n += 1.0;
            }
        }
    }
    var old = vec3f(0.0);
    var held = 0.0;
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            let e = vec2i(round(spot)) + vec2i(x, y);
            if all(e >= vec2i(0)) && all(e < size) {
                let j = u32(e.y * size.x + e.x);
                if edge || (furry && abs(a0[j].w - far) < reach) || u32(abs(b0[j].w)) == id {
                    old += past(j).rgb;
                    held += 1.0;
                }
            }
        }
    }
    let mean = m1 / max(n, 1.0);
    let dev = sqrt(max(m2 / max(n, 1.0) - mean * mean, vec3f(0.0))) * 1.6 + mean * 0.02;
    let was = clamp(sum.rgb / whole, mean - dev, mean + dev);
    let speed = length(spot - vec2f(at));
    let shift = length(mean - old / max(held, 1.0)) / (length(dev) * 0.125 + 0.02 * length(mean) + 1e-6);
    let most = mix(mix(mix(u.k.y, u.k.z, smoothstep(0.02, 1.0, speed)), 1.0, smoothstep(3.0, 9.0, speed)), 3.0, smoothstep(2.0, 4.0, shift));
    let k = 1.0 / min(count + 1.0, most);
    keep(i, Px(mix(was, own.rgb, k), mix(sum.alb / whole, own.alb, k), normalize(mix(sum.nrm / whole, own.nrm, k) + vec3f(1e-20)), mix(sum.back / whole, own.back, k)), 1.0 / k);
}
