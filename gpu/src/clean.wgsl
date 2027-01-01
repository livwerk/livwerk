struct Cam { pos: vec4f, fwd: vec4f, right: vec4f, up: vec4f }
struct U { size: vec4u, k: vec4f, me: Cam, near: array<Cam, 4>, w: vec4f }

@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var<storage, read> a: array<vec4f>;
@group(0) @binding(2) var<storage, read> b: array<vec4f>;
@group(0) @binding(3) var<storage, read> src: array<vec4f>;
@group(0) @binding(4) var<storage, read_write> dst: array<vec4f>;
@group(0) @binding(5) var<storage, read> rel: array<vec4f>;
@group(0) @binding(6) var<storage, read> a0: array<vec4f>;
@group(0) @binding(7) var<storage, read> b0: array<vec4f>;
@group(0) @binding(8) var<storage, read> a1: array<vec4f>;
@group(0) @binding(9) var<storage, read> b1: array<vec4f>;
@group(0) @binding(10) var<storage, read> a2: array<vec4f>;
@group(0) @binding(11) var<storage, read> b2: array<vec4f>;
@group(0) @binding(12) var<storage, read> a3: array<vec4f>;
@group(0) @binding(13) var<storage, read> b3: array<vec4f>;
@group(0) @binding(14) var<storage, read> moves: array<vec4f>;

fn alike(x: f32, y: f32) -> bool {
    return floor(x) == floor(y) && abs(fract(x) - fract(y)) < 0.13;
}

fn lum(c: vec3f) -> f32 {
    return dot(c, vec3f(0.2126, 0.7152, 0.0722));
}

fn pa(j: u32, i: u32) -> vec4f {
    if j == 0u { return a0[i]; }
    if j == 1u { return a1[i]; }
    if j == 2u { return a2[i]; }
    return a3[i];
}

fn pb(j: u32, i: u32) -> vec4f {
    if j == 0u { return b0[i]; }
    if j == 1u { return b1[i]; }
    if j == 2u { return b2[i]; }
    return b3[i];
}

fn fetch(j: u32, id: f32, p: vec3f, n: vec3f, aspect: f32, turn: f32, loose: bool) -> vec4f {
    let c = u.near[j];
    let d = p - c.pos.xyz;
    let z = dot(d, c.fwd.xyz);
    if z < 1e-6 {
        return vec4f(0.0);
    }
    let w = i32(u.size.x);
    let h = i32(u.size.y);
    let s = vec2f(dot(d, c.right.xyz) / (z * c.pos.w * aspect), dot(d, c.up.xyz) / (z * c.pos.w));
    let q = vec2f((s.x + 1.0) * 0.5 * f32(w) - 0.5, (1.0 - s.y) * 0.5 * f32(h) - 0.5);
    let q0 = floor(q);
    let f = q - q0;
    let dist = length(d);
    var sum = vec4f(0.0);
    for (var t = 0u; t < 4u; t++) {
        let o = vec2i(i32(t & 1u), i32(t >> 1u));
        let at = vec2i(q0) + o;
        let k = select(1.0 - f.x, f.x, o.x == 1) * select(1.0 - f.y, f.y, o.y == 1);
        if k < 1e-3 || at.x < 0 || at.y < 0 || at.x >= w || at.y >= h {
            continue;
        }
        let i = u32(at.y * w + at.x);
        let g = pb(j, i);
        let c4 = pa(j, i);
        let near = abs(c4.w - dist);
        if select(alike(g.w, id) && near < 0.02 * dist + 1e-3 && dot(g.xyz, n) > turn, floor(g.w) == floor(id) && near < 0.05 * dist + 1e-3, loose) {
            sum += vec4f(c4.xyz * k, k);
        }
    }
    if sum.w > 0.3 {
        return vec4f(sum.xyz / sum.w, 1.0);
    }
    return vec4f(0.0);
}

@compute @workgroup_size(8, 8)
fn blend(@builtin(global_invocation_id) g: vec3u) {
    let w = u.size.x;
    let h = u.size.y;
    if g.x >= w || g.y >= h {
        return;
    }
    let i = g.y * w + g.x;
    let own = a[i];
    let gb = b[i];
    let id = gb.w;
    if id < 1.0 || u.size.z == 0u {
        dst[i] = own;
        return;
    }
    let on = u.k.z > 0.5;
    var loose = false;
    if on {
        loose = moves[i].w > 1.5;
    }
    var m1 = vec3f(0.0);
    var m2 = vec3f(0.0);
    var n = 0.0;
    for (var y = max(i32(g.y) - 2, 0); y <= min(i32(g.y) + 2, i32(h) - 1); y++) {
        for (var x = max(i32(g.x) - 2, 0); x <= min(i32(g.x) + 2, i32(w) - 1); x++) {
            let k = u32(y) * w + u32(x);
            if alike(b[k].w, id) || (loose && floor(b[k].w) == floor(id)) {
                let c = a[k].xyz;
                m1 += c;
                m2 += c * c;
                n += 1.0;
            }
        }
    }
    let mean = m1 / n;
    let dev = sqrt(max(m2 / n - mean * mean, vec3f(0.0))) * 1.6 + mean * 0.02;
    let aspect = f32(w) / f32(h);
    let s = vec2f((f32(g.x) + 0.5) / f32(w) * 2.0 - 1.0, 1.0 - (f32(g.y) + 0.5) / f32(h) * 2.0);
    let d = normalize(u.me.fwd.xyz + u.me.right.xyz * (s.x * u.me.pos.w * aspect) + u.me.up.xyz * (s.y * u.me.pos.w));
    let p = u.me.pos.xyz + d * own.w;
    var sum = own.xyz;
    var all = 1.0;
    for (var j = 0u; j < u.size.z; j++) {
        let r = (j * u.size.w + u32(id) - 1u) * 4u;
        var to = vec4f(0.0);
        if on {
            to = moves[j * w * h + i];
        }
        if to.w < 0.0 || (to.w == 0.0 && rel[r].w == 0.0) {
            continue;
        }
        var q = to.xyz;
        var nn = gb.xyz;
        if to.w == 0.0 {
            q = rel[r].xyz * p.x + rel[r + 1u].xyz * p.y + rel[r + 2u].xyz * p.z + rel[r + 3u].xyz;
            nn = normalize(rel[r].xyz * gb.x + rel[r + 1u].xyz * gb.y + rel[r + 2u].xyz * gb.z);
        }
        let c = fetch(j, id, q, nn, aspect, select(0.85, 0.6, to.w > 0.5), loose);
        if c.w > 0.0 {
            sum += clamp(c.xyz, mean - dev, mean + dev) * u.w[j];
            all += u.w[j];
        }
    }
    dst[i] = vec4f(sum / all, own.w);
}

@compute @workgroup_size(8, 8)
fn smooth_(@builtin(global_invocation_id) g: vec3u) {
    let w = i32(u.size.x);
    let h = i32(u.size.y);
    if i32(g.x) >= w || i32(g.y) >= h {
        return;
    }
    let i = u32(i32(g.y) * w + i32(g.x));
    let step = i32(u.k.x);
    let c = src[i];
    let gb = b[i];
    if abs(gb.w) < 1.0 {
        dst[i] = c;
        return;
    }
    let lp = lum(c.xyz);
    var kern = array<f32, 5>(0.0625, 0.25, 0.375, 0.25, 0.0625);
    var sum = vec3f(0.0);
    var all = 0.0;
    for (var ky = 0; ky < 5; ky++) {
        for (var kx = 0; kx < 5; kx++) {
            let x = i32(g.x) + (kx - 2) * step;
            let y = i32(g.y) + (ky - 2) * step;
            if x < 0 || y < 0 || x >= w || y >= h {
                continue;
            }
            let j = u32(y * w + x);
            let q = b[j];
            if !alike(abs(q.w), abs(gb.w)) {
                continue;
            }
            let v = src[j];
            let wn = pow(max(dot(gb.xyz, q.xyz), 0.0), 32.0);
            let wd = exp(-abs(c.w - v.w) / (0.02 * abs(c.w) * f32(step) + 1e-4));
            let lq = lum(v.xyz);
            let wc = exp(-abs(lp - lq) / (u.k.y * (0.5 * (lp + lq)) / f32(step) + 1e-3));
            let k = kern[kx] * kern[ky] * wn * wd * wc;
            sum += v.xyz * k;
            all += k;
        }
    }
    dst[i] = vec4f(select(c.xyz, sum / all, all > 1e-12), c.w);
}
