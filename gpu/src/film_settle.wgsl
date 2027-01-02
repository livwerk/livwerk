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

fn seek(j: u32) -> vec4f {
    let p = u.me.pos.xyz + ray(vec2f(f32(j % u.size.x), f32(j / u.size.x))) * select(a[j].w, 1e4, b[j].w == 0.0);
    if b[j].w == 0.0 {
        return vec4f(p, 1.0);
    }
    let r = (u32(abs(b[j].w)) - 1u) * 4u;
    if u.k.x > 0.5 && moves[j].w != 0.0 {
        return vec4f(moves[j].xyz, max(moves[j].w, 0.0));
    }
    return vec4f(rel[r].xyz * p.x + rel[r + 1u].xyz * p.y + rel[r + 2u].xyz * p.z + rel[r + 3u].xyz, abs(rel[r].w));
}

fn land(to: vec3f) -> vec3f {
    let q = to - u.was.pos.xyz;
    let z = max(dot(q, u.was.fwd.xyz), 1e-6);
    let wide = vec2f(u.size.xy);
    let s = vec2f(dot(q, u.was.right.xyz) / (z * u.was.pos.w * wide.x / wide.y), -dot(q, u.was.up.xyz) / (z * u.was.pos.w));
    return vec3f((s + 1.0) * 0.5 * wide - 0.5, length(q));
}

fn cubic(f: f32) -> vec4f {
    let g = f * f;
    return vec4f(f * (-0.5 + f) - 0.5 * f * g, 1.0 - 2.5 * g + 1.5 * f * g, f * 0.5 + 2.0 * g - 1.5 * f * g, 0.5 * (f * g - g));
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
    let to = seek(lead);
    if to.w == 0.0 {
        return;
    }
    let way = land(to.xyz);
    let away = way.xy - vec2f(f32(lead % u.size.x), f32(lead / u.size.x));
    var apart = 0.0;
    var strain = 0.0;
    for (var t = 0u; t < 24u; t++) {
        let ring = t / 8u;
        let turn = f32(t % 8u) * 0.7853982;
        let e = at + vec2i(round(vec2f(cos(turn), sin(turn)) * vec3f(1.0, 3.5, 7.0)[ring]));
        if (ring > 0u && own.back.w > 0.99) || any(e < vec2i(0)) || any(e >= size) {
            continue;
        }
        let j = u32(e.y * size.x + e.x);
        let other = seek(j);
        if other.w != 0.0 {
            let close = b[j].w != 0.0 && abs(a[j].w - a[lead].w) < 0.02 * a[lead].w;
            let gone = length(land(other.xyz).xy - vec2f(e) - away);
            apart = max(apart, gone * select(1.0, 0.2, close));
            strain = max(strain, select(0.0, gone, close && ring == 0u));
        }
    }
    let loose = smoothstep(0.15, 0.6, apart);
    let reach = (deep.y - deep.x) + 0.01 * a[lead].w;
    var nn = own.nrm;
    if u.k.x < 0.5 || moves[lead].w == 0.0 {
        let r = (id - 1u) * 4u;
        nn = normalize(rel[r].xyz * nn.x + rel[r + 1u].xyz * nn.y + rel[r + 2u].xyz * nn.z + vec3f(1e-20));
    }
    let far = way.z;
    var spot = vec2f(at) + away;
    spot = select(spot, round(spot), abs(away - round(away)) < vec2f(0.01));
    let base = floor(spot);
    let f = spot - base;
    let wx = cubic(f.x);
    let wy = cubic(f.y);
    var sum = Px(vec3f(0.0), vec4f(0.0), vec3f(0.0), vec4f(0.0));
    var fine = sum;
    var lo = array(vec4f(1e30), vec4f(1e30));
    var hi = array(vec4f(0.0), vec4f(0.0));
    var whole = 0.0;
    var full = 0.0;
    var count = 1e9;
    for (var t = 0u; t < 16u; t++) {
        let o = vec2i(i32(t & 3u), i32(t >> 2u));
        let e = vec2i(base) + o - 1;
        let cw = wx[o.x] * wy[o.y];
        let mid = all(o >= vec2i(1)) && all(o <= vec2i(2));
        let w = select(0.0, select(1.0 - f.x, f.x, o.x == 2) * select(1.0 - f.y, f.y, o.y == 2), mid);
        if (w < 1e-3 && abs(cw) < 1e-4) || any(e < vec2i(0)) || any(e >= size) {
            continue;
        }
        let j = u32(e.y * size.x + e.x);
        let v = b0[j];
        let gap = abs(a0[j].w - far);
        let same = edge || (furry && gap < reach) || (!furry && u32(abs(v.w)) == id && v.w > 0.0 && gap < 0.02 * far + 1e-3 && dot(v.xyz, nn) > 0.6);
        let x = past(j);
        if !same || x.back.w == 0.0 || (x.back.w < 0.0 && loose < 0.5) {
            continue;
        }
        fine = Px(fine.rgb + x.rgb * cw, fine.alb + x.alb * cw, fine.nrm + x.nrm * cw, fine.back + x.back * cw);
        full += cw;
        lo = array(min(lo[0], x.alb), min(lo[1], vec4f(x.rgb, 0.0)));
        hi = array(max(hi[0], x.alb), max(hi[1], vec4f(x.rgb, 0.0)));
        if w >= 1e-3 {
            sum = Px(sum.rgb + x.rgb * w, sum.alb + x.alb * w, sum.nrm + x.nrm * w, sum.back + x.back * w);
            whole += w;
            count = min(count, abs(x.back.w));
        }
    }
    if whole < 0.3 {
        keep(i, own, u.k.w * (1.0 - loose));
        return;
    }
    if !edge && full > 0.98 && full < 1.02 {
        sum = Px(clamp(fine.rgb, lo[1].xyz * full, hi[1].xyz * full), clamp(fine.alb, lo[0] * full, hi[0] * full), fine.nrm, max(fine.back, vec4f(0.0)));
        whole = full;
    }
    var m1 = vec3f(0.0);
    var m2 = vec3f(0.0);
    var d1 = vec3f(0.0);
    var d2 = vec3f(0.0);
    var old = vec3f(0.0);
    var n = 0.0;
    var held = 0.0;
    var twice = 0.0;
    for (var t = 0; t < 121; t++) {
        let e = at + vec2i(t % 11, t / 11) - 5;
        if any(e < vec2i(0)) || any(e >= size) {
            continue;
        }
        let j = u32(e.y * size.x + e.x);
        if !(edge || (furry && abs(a[j].w - a[i].w) < reach) || u32(abs(b[j].w)) == id) {
            continue;
        }
        let v = mine(j).rgb;
        if all(abs(e - at) <= vec2i(2)) {
            m1 += v;
            m2 += v * v;
            n += 1.0;
        }
        let p0 = e + vec2i(round(spot)) - at;
        if any(p0 < vec2i(0)) || any(p0 >= size) {
            continue;
        }
        let o = u32(p0.y * size.x + p0.x);
        if edge || (furry && abs(a0[o].w - far) < reach) || u32(abs(b0[o].w)) == id {
            let was = past(o).rgb;
            let w = f32((6 - abs(e.x - at.x)) * (6 - abs(e.y - at.y)));
            d1 += (v - was) * w;
            d2 += (v - was) * (v - was) * w;
            old += was * w;
            held += w;
            twice += w * w;
        }
    }
    let mean = m1 / max(n, 1.0);
    let dev = sqrt(max(m2 / max(n, 1.0) - mean * mean, vec3f(0.0))) * mix(1.6, 0.8, loose) + mean * 0.02;
    let then = old / max(held, 1.0);
    let step = d1 / max(held, 1.0);
    let noise = sqrt(max(d2 / max(held, 1.0) - step * step, vec3f(0.0)) * twice) / max(held, 1.0);
    let shift = length(step) / (length(noise) + 0.01 * length(then) + 1e-6);
    let was = clamp(sum.rgb / whole * mix(vec3f(1.0), clamp((then + step + 1e-4) / (then + 1e-4), vec3f(0.25), vec3f(4.0)), smoothstep(1.5, 3.5, shift)), mean - dev, mean + dev);
    let speed = length(away);
    let drop = loose * smoothstep(1.0, 2.5, shift);
    let most = mix(mix(mix(u.k.y, u.k.z, smoothstep(0.02, 0.3, speed)), 1.0, smoothstep(3.0, 9.0, speed)), 3.0, smoothstep(2.0, 4.0, shift)) * (1.0 - drop) + drop;
    let k = 1.0 / min(count + 1.0, mix(most, min(most, 1.5), smoothstep(0.04, 0.25, strain)));
    keep(i, Px(mix(was, own.rgb, k), mix(sum.alb / whole, own.alb, k), normalize(mix(sum.nrm / whole, own.nrm, k) + vec3f(1e-20)), mix(sum.back / whole, own.back, k)), (1.0 / k) * (1.0 - drop) * select(1.0, -1.0, loose > 0.5));
}
