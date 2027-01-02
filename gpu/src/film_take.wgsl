struct Cam { pos: vec4f, fwd: vec4f, right: vec4f, up: vec4f }
struct Vol { at: vec3f, density: f32, size: vec3f, wisp: f32, color: vec4f }
struct U { me: Cam, size: vec4u, bg0: vec4f, bg1: vec4f, sky0: vec4f, sky1: vec4f, sky2: vec4f, env: vec4f, envf: vec4f, fog0: vec4f, fog1: vec4f }

@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var<storage, read> rgb: array<vec4f>;
@group(0) @binding(2) var<storage, read> alb: array<vec4f>;
@group(0) @binding(3) var<storage, read> nrm: array<vec4f>;
@group(0) @binding(4) var<storage, read> dep: array<vec4u>;
@group(0) @binding(5) var<storage, read> env_px: array<vec4f>;
@group(0) @binding(6) var<storage, read> vols: array<Vol>;
@group(0) @binding(7) var<storage, read> photo: array<vec4f>;
@group(0) @binding(8) var<storage, read> kinds: array<vec4u>;
@group(0) @binding(9) var<storage, read_write> a: array<vec4f>;
@group(0) @binding(10) var<storage, read_write> b: array<vec4f>;
@group(0) @binding(11) var<storage, read_write> c: array<vec2u>;
@group(0) @binding(12) var<storage, read_write> spot: array<vec2u>;
@group(0) @binding(13) var<storage, read_write> behind: array<vec2u>;

const PI = 3.1415927;

fn soft(x: f32) -> f32 {
    let t = clamp(x, 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

fn sky(d: vec3f) -> vec3f {
    if u.env.x > 0.5 {
        let x = d.x * u.envf.y - d.z * u.envf.z;
        let z = d.x * u.envf.z + d.z * u.envf.y;
        let y = clamp(d.y, -1.0, 1.0);
        let uv = vec2f(atan2(x, z) / (2.0 * PI) + 0.5, atan2(sqrt(max(1.0 - y * y, 0.0)), y) / PI);
        let w = u32(u.env.x);
        let h = u32(u.env.y);
        return env_px[min(u32(max(uv.y * u.env.y, 0.0)), h - 1u) * w + min(u32(max(uv.x * u.env.x, 0.0)), w - 1u)].xyz * u.envf.x;
    }
    return u.sky1.xyz + (u.sky0.xyz - u.sky1.xyz) * soft(d.y) + (u.sky2.xyz - u.sky1.xyz) * soft(-d.y);
}

fn mean(y0: f32, y1: f32) -> f32 {
    let h = max(u.fog1.x, 0.01);
    let lo = min(y0, y1) - u.fog0.w;
    let hi = max(y0, y1) - u.fog0.w;
    if hi - lo < 1e-3 {
        return exp(-min(max(lo, 0.0) / h, 60.0));
    }
    let under = clamp(-lo, 0.0, hi - lo);
    return (under + h * (exp(-min(max(lo, 0.0) / h, 60.0)) - exp(-min(max(hi, 0.0) / h, 60.0)))) / (hi - lo);
}

fn span(v: Vol, o: vec3f, d: vec3f, len: f32) -> f32 {
    let inv = 1.0 / max(v.size, vec3f(1e-3));
    let p = (o - v.at) * inv;
    let q = d * inv;
    let k = vec3f(dot(q, q), dot(p, q), dot(p, p) - 1.0);
    let disc = k.y * k.y - k.x * k.z;
    if disc <= 0.0 {
        return 0.0;
    }
    let r = sqrt(disc);
    let s0 = max((-k.y - r) / k.x, 0.0);
    let s1 = min((-k.y + r) / k.x, len);
    if s1 <= s0 {
        return 0.0;
    }
    return max(v.density * (-k.z * (s1 - s0) - k.y * (s1 * s1 - s0 * s0) - k.x * (s1 * s1 * s1 - s0 * s0 * s0) / 3.0), 0.0);
}

fn veil(at: vec2i, i: u32, d: vec3f, full: vec3f, alpha: f32) -> vec3f {
    var far = bitcast<f32>(dep[i].x);
    if dep[i].y == 0u {
        var s = vec2f(0.0);
        for (var y = max(at.y - 2, 0); y <= min(at.y + 2, i32(u.size.y) - 1); y++) {
            for (var x = max(at.x - 2, 0); x <= min(at.x + 2, i32(u.size.x) - 1); x++) {
                let j = u32(y) * u.size.x + u32(x);
                if dep[j].y != 0u {
                    s += vec2f(bitcast<f32>(dep[j].x), 1.0);
                }
            }
        }
        far = select(1e3, s.x / s.y, s.y > 0.0);
    }
    let o = u.me.pos.xyz;
    var tau = u.fog0.x * max(far - u.fog0.y, 0.0);
    if u.fog0.z > 0.0 {
        tau += u.fog0.z * far * mean(o.y, o.y + d.y * far);
    }
    for (var k = 0u; k < u32(u.fog1.y); k++) {
        tau += span(vols[k], o, d, far);
    }
    return mix(vec3f(min(alpha, 1.0)), full, exp(-min(tau, 60.0)));
}

@compute @workgroup_size(8, 8)
fn take(@builtin(global_invocation_id) g: vec3u) {
    if g.x >= u.size.x || g.y >= u.size.y {
        return;
    }
    let i = g.y * u.size.x + g.x;
    let k = 1.0 / f32(u.size.z);
    let size = vec2f(u.size.xy);
    let s = (vec2f(g.xy) + 0.5) / size * 2.0 - 1.0;
    let d = normalize(u.me.fwd.xyz + u.me.right.xyz * (s.x * u.me.pos.w * size.x / size.y) - u.me.up.xyz * (s.y * u.me.pos.w));
    let px = rgb[i] * k;
    var full = alb[i].xyz * k;
    let id = dep[i].y;
    if u.fog1.z > 0.5 && px.w > 0.0 {
        full = veil(vec2i(g.xy), i, d, full, px.w);
    }
    let seen = (u.size.w & 1u) != 0u;
    var back = vec3f(0.0);
    if px.w < 1.0 && (px.w > 0.0 || seen) {
        if seen {
            back = photo[i].xyz * (1.0 - px.w);
        } else if u.bg0.w > 0.5 {
            back = sky(d) * (1.0 - px.w);
        } else {
            back = mix(u.bg0.xyz, u.bg1.xyz, clamp((1.0 + s.y) * 0.5, 0.0, 1.0)) * (1.0 - px.w);
        }
    }
    let irr = max(px.xyz - select(back, vec3f(0.0), seen), vec3f(0.0)) / max(full, vec3f(0.02));
    let n = nrm[i].xyz;
    let l = length(n);
    a[i] = vec4f(irr, bitcast<f32>(dep[i].x));
    var own = 0.0;
    if id != 0u {
        own = f32(id) + sqrt(clamp(dot(full, vec3f(0.2126, 0.7152, 0.0722)), 0.0, 1.0)) * 0.9;
    }
    if (u.size.w & 2u) != 0u && nrm[i].w * k < 0.8 {
        for (var y = max(i32(g.y) - 1, 0); y <= min(i32(g.y) + 1, i32(u.size.y) - 1); y++) {
            for (var x = max(i32(g.x) - 1, 0); x <= min(i32(g.x) + 1, i32(u.size.x) - 1); x++) {
                let q = dep[u32(y) * u.size.x + u32(x)].y;
                if q != 0u && (kinds[q - 1u].x & 7u) == 2u {
                    own = -abs(own);
                }
            }
        }
    }
    b[i] = vec4f(select(vec3f(0.0), n / l, l > 0.0), own);
    full = min(full, vec3f(65000.0));
    back = min(back, vec3f(65000.0));
    c[i] = vec2u(pack2x16float(full.xy), pack2x16float(vec2f(full.z, px.w)));
    behind[i] = vec2u(pack2x16float(back.xy), pack2x16float(vec2f(back.z, nrm[i].w * k)));
    spot[i] = dep[i].zw;
}
