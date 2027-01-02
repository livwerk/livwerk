const FOG: bool = true;
@group(0) @binding(21) var<storage, read> fogv: array<vec4f>;

const FOG_STEPS: u32 = 32u;
const FOG_VOL_STEPS: u32 = 6u;
const FOG_REACH: f32 = 80.0;

fn fog_fbm3(q: vec3f) -> f32 {
    return 0.55 * vnoise(q) + 0.3 * vnoise(q * 2.03 + vec3f(17.1, 3.7, 9.2)) + 0.15 * vnoise(q * 4.11 + vec3f(5.3, 11.9, 1.7));
}

fn fog_span(i: u32, o: vec3f, d: vec3f, len: f32) -> vec3f {
    let at = fogv[i * 3u];
    let size = fogv[i * 3u + 1u];
    let inv = vec3f(1.0) / max(size.xyz, vec3f(1e-3));
    let oo = (o - at.xyz) * inv;
    let dd = d * inv;
    let a = dot(dd, dd);
    let b = dot(oo, dd);
    let c = dot(oo, oo) - 1.0;
    let disc = b * b - a * c;
    if disc <= 0.0 {
        return vec3f(0.0);
    }
    let q = sqrt(disc);
    let s0 = max((-b - q) / a, 0.0);
    let s1 = min((-b + q) / a, len);
    if s1 <= s0 {
        return vec3f(0.0);
    }
    let tau = at.w * (-c * (s1 - s0) - b * (s1 * s1 - s0 * s0) - a * (s1 * s1 * s1 - s0 * s0 * s0) / 3.0);
    return vec3f(s0, s1, max(tau, 0.0));
}

fn fog_mean(y0: f32, y1: f32) -> f32 {
    let h = max(P.fog1.w, 0.01);
    let lo = min(y0, y1) - P.fog0.w;
    let hi = max(y0, y1) - P.fog0.w;
    let a = max(lo, 0.0);
    let b = max(hi, 0.0);
    if hi - lo < 1e-3 {
        return exp(-min(a / h, 60.0));
    }
    let below = clamp(-lo, 0.0, hi - lo);
    let above = h * (exp(-min(a / h, 60.0)) - exp(-min(b / h, 60.0)));
    return (below + above) / (hi - lo);
}

fn fog_base_tau(oy: f32, len: f32, dy: f32) -> f32 {
    var tau = P.fog0.x * max(len - P.fog0.y, 0.0);
    if P.fog0.z > 0.0 {
        tau += P.fog0.z * len * fog_mean(oy, oy + dy);
    }
    return tau;
}

fn fog_patch_at(p: vec3f) -> f32 {
    let s = max(P.fog3.y, 0.1);
    let w = P.fog4.xyz * P.fog3.z;
    let q = vec3f((p.x - w.x) / s, (p.y - w.y) / s * 2.2, (p.z - w.z) / s);
    let n = 0.65 * vnoise(q) + 0.35 * vnoise(q * 2.03 + vec3f(17.1, 3.7, 9.2));
    return 1.0 + (2.0 * smoothstep(0.4, 0.6, n) - 1.0) * P.fog3.x;
}

fn fog_wisp_at(i: u32, o: vec3f, prof: f32) -> f32 {
    let size = fogv[i * 3u + 1u];
    let drift = P.fog4.xyz * P.fog3.z / max(size.xyz, vec3f(1e-3));
    let q = vec3f((o.x - drift.x) * 3.0 + f32(i) * 7.13, (o.y - drift.y) * 6.0 + f32(i) * 3.1, (o.z - drift.z) * 3.0);
    let n = fog_fbm3(q);
    let w = size.w;
    let lumpy = 1.0 + (2.0 * smoothstep(0.42, 0.58, n) - 1.0) * w;
    let edge = smoothstep(0.0, 0.3, prof + w * 0.8 * (n - 0.5));
    return prof * lumpy * (1.0 + (edge - 1.0) * w);
}

fn fog_vol_density(p: vec3f) -> f32 {
    var sigma = 0.0;
    for (var i = 0u; i < u32(P.fog3.w); i++) {
        let at = fogv[i * 3u];
        let o = (p - at.xyz) / max(fogv[i * 3u + 1u].xyz, vec3f(1e-3));
        sigma += at.w * max(1.0 - dot(o, o), 0.0);
    }
    return sigma;
}

fn fog_apply(o: vec3f, d: vec3f, first: f32, bg: bool, color: vec3f) -> vec3f {
    let len = select(min(first, 1e4), 1e4, bg);
    let jit = rnd();
    let nvol = u32(P.fog3.w);
    var sv = 0.0;
    var nv = 0.0;
    for (var i = 0u; i < nvol; i++) {
        let s = fog_span(i, o, d, len);
        if s.z <= 0.0 {
            continue;
        }
        sv += s.z;
        let size = fogv[i * 3u + 1u];
        if size.w <= 0.0 {
            nv += s.z;
            continue;
        }
        let at = fogv[i * 3u];
        let dt = (s.y - s.x) / f32(FOG_VOL_STEPS);
        var plain = 0.0;
        var wispy = 0.0;
        for (var k = 0u; k < upto(FOG_VOL_STEPS); k++) {
            let p = o + d * (s.x + (f32(k) + jit) * dt);
            let oo = (p - at.xyz) / max(size.xyz, vec3f(1e-3));
            let prof = max(1.0 - dot(oo, oo), 0.0);
            plain += prof;
            wispy += fog_wisp_at(i, oo, prof);
        }
        nv += s.z * wispy / max(plain, 1e-6);
    }
    let rv = select(1.0, nv / sv, sv > 1e-6);
    let sun = (P.fog2.x + P.fog2.y + P.fog2.z) > 0.0 && P.key.w > 0.5;
    var rb = 1.0;
    var lit = 0.0;
    if sun || (!bg && P.fog3.x > 0.0) {
        let reach = min(len, FOG_REACH);
        let h = max(P.fog1.w, 0.01);
        var through = 1.0;
        var got = 0.0;
        var plain = 0.0;
        var lumpy = 0.0;
        let steps = select(FOG_STEPS, 6u, P.sea.y > 0.5);
        for (var i = 0u; i < upto(steps); i++) {
            let u0 = f32(i) / f32(steps);
            let u1 = f32(i + 1u) / f32(steps);
            let t0 = reach * u0 * u0;
            let dt = reach * u1 * u1 - t0;
            let t = t0 + jit * dt;
            let p = o + d * t;
            var sigma = select(0.0, P.fog0.x, t > P.fog0.y);
            if P.fog0.z > 0.0 {
                sigma += P.fog0.z * exp(-min(max(p.y - P.fog0.w, 0.0) / h, 60.0));
            }
            var m = 1.0;
            if P.fog3.x > 0.0 {
                m = fog_patch_at(p);
            }
            plain += sigma * dt;
            lumpy += sigma * m * dt;
            if sun {
                var s = sigma * m;
                if nvol > 0u {
                    s += fog_vol_density(p) * rv;
                }
                let a = 1.0 - exp(-s * dt);
                let vis = select(1.0, 0.0, blocked(p, P.key.xyz, 1e9));
                got += through * a * vis;
                through *= 1.0 - a;
            }
        }
        if plain > 1e-6 {
            rb = lumpy / plain;
        }
        if sun {
            let g = P.fog2.w;
            let c = dot(d, P.key.xyz);
            lit = (1.0 - g * g) / pow(max(1.0 + g * g - 2.0 * g * c, 1e-3), 1.5) * got;
        }
    }
    var tau = 0.0;
    if !bg {
        tau = fog_base_tau(o.y, len, d.y * len);
        if rb != 1.0 {
            let rr = min(len, FOG_REACH);
            tau = max(tau + (rb - 1.0) * fog_base_tau(o.y, rr, d.y * rr), 0.0);
        }
    }
    var tinted = P.fog1.xyz * tau;
    for (var i = 0u; i < nvol; i++) {
        let t = fog_span(i, o, d, len).z;
        tau += t * rv;
        tinted += fogv[i * 3u + 2u].xyz * (t * rv);
    }
    let a = 1.0 - exp(-min(tau, 60.0));
    let fogc = select(P.fog1.xyz, tinted / max(tau, 1e-6), tau > 1e-6);
    return lerp3(color, fogc, a) + P.fog2.xyz * lit;
}
