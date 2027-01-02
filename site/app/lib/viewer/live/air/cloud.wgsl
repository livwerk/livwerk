@group(0) @binding(5) var air_tex: texture_2d<f32>;
@group(0) @binding(6) var body_tex: texture_3d<f32>;
@group(0) @binding(7) var body_samp: sampler;
@group(0) @binding(8) var out_dome: texture_storage_2d<rgba16float, write>;
@group(0) @binding(10) var field_tex: texture_2d<f32>;
@group(0) @binding(11) var out_field: texture_storage_2d<rgba8unorm, write>;

fn body(p: vec3f) -> vec4f {
    return textureSampleLevel(body_tex, body_samp, p, 0.0);
}

fn air_up(d: vec3f) -> vec3f {
    let e = asin(clamp(d.y, 0.0, 1.0)) / (0.5 * PI);
    let v = (-0.3 + sqrt(0.09 + 2.8 * e)) / 1.4;
    return textureSampleLevel(air_tex, body_samp, vec2f(atan2(d.x, d.z) / (2.0 * PI) + 0.5, clamp(v, 0.002, 0.998)), 0.0).rgb;
}

fn field_uv(p: vec2f) -> vec2f {
    let r = max(length(p), 1.0);
    return 0.5 + 0.5 * p / r * sqrt(min(r / 72000.0, 1.0));
}

fn field_at(p: vec2f) -> vec2f {
    return textureSampleLevel(field_tex, sky_samp, field_uv(p), 0.0).rg;
}

fn cover_at(q: vec2f) -> f32 {
    let s = 1.0 / U.cloud.w;
    let wide = body(vec3f(q * s * 0.075, 0.13)).a;
    let warp = (body(vec3f(q * s * 0.21, 0.77)).rg - 0.5) * 0.09;
    let lump = body(vec3f(q * s * 0.3 + warp + 0.71, 0.29));
    let small = body(vec3f(q.yx * s * 0.62 + warp, 0.53)).g;
    let n = lump.g * 0.62 + small * 0.2 + (wide - 0.5) * 1.1 + 0.12;
    let edge = 0.86 - 0.62 * U.cloud.x - 0.5 * smoothstep(0.75, 1.0, U.cloud.x);
    return clamp((n - edge) / 0.3, 0.0, 1.0);
}

fn cloud_at(p: vec3f, alt: f32, c: f32, fine: bool, hard: f32) -> f32 {
    let h = (alt - U.cloud.y) / U.cloud.z;
    if (h <= -0.02 || h >= 1.0 || c <= 0.0) { return 0.0; }
    let top = 0.05 + 0.85 * pow(c, 1.15);
    let rise = (top - h) * 1.5;
    if (rise <= -0.55) { return 0.0; }
    let s = 1.0 / U.cloud.w;
    let b = body(vec3f(p.x, alt, p.z) * s * 0.42 + vec3f(0.0, 0.37, 0.0));
    var bump = (b.g - 0.52) * 1.15 + (b.b - 0.5) * 0.42;
    if (fine) {
        let e = body(vec3f(p.x + alt * 0.21, alt * 1.07, p.z) * s * 1.63);
        let f = body(vec3f(p.x, alt, p.z + alt * 0.13) * s * 5.7);
        let billow = (e.g - 0.48) * 0.62 + (e.b - 0.48) * 0.36 + (f.g - 0.48) * 0.24 + (f.b - 0.48) * 0.14;
        let wisp = (0.5 - e.b) * 0.3 + (0.5 - f.g) * 0.3 + (0.5 - f.b) * 0.16;
        bump += mix(wisp, billow, smoothstep(0.03, 0.17, h)) * U.form.w * 2.6;
    }
    let grown = rise + bump * mix(0.6, 1.0, clamp(h * 4.0, 0.0, 1.0));
    let over = smoothstep(0.75, 1.0, U.cloud.x);
    let under = h * 7.0 - 0.1 + min(c - 0.42, mix(1.0, 0.1, over)) * 1.1 + bump * mix(0.7, 1.4, over) - over * 2.4 * b.a;
    let side = c * 2.0 - 0.2 + bump * 0.95;
    let d = clamp(min(min(grown, side), under) * hard * mix(0.5, 1.6, clamp(h * 3.0, 0.0, 1.0) * smoothstep(0.06, 0.4, c)), 0.0, 1.0) * smoothstep(-0.02, 0.03, h);
    return d * mix(0.5, 1.0, clamp(h * 2.2, 0.0, 1.0)) * mix(0.18, 1.0, smoothstep(0.08, 0.6, c));
}

fn hg(c: f32, g: f32) -> f32 {
    return (1.0 - g * g) / (4.0 * PI * pow(max(1.0 + g * g - 2.0 * g * c, 1e-4), 1.5));
}

fn grain(c: vec2u) -> f32 {
    var h = c.x * 1664525u + c.y * 22695477u;
    h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
    h = (h ^ (h >> 12u)) * 0x297a2d39u;
    return f32((h ^ (h >> 15u)) >> 8u) / 16777216.0;
}

fn high_veil(d: vec3f, sun: vec3f) -> vec4f {
    if (U.form.z <= 0.0) { return vec4f(0.0, 0.0, 0.0, 1.0); }
    let q = d.xz / max(d.y + 0.06, 0.02) * 8000.0 + U.wind.xy * 1.6;
    let r = vec2f(q.x * 0.82 + q.y * 0.57, -q.x * 0.57 + q.y * 0.82);
    let bend = body(vec3f(r / 90000.0, 0.21)).rg - 0.5;
    let a = body(vec3f(r / vec2f(52000.0, 17000.0) + bend * 0.16, 0.47));
    let b = body(vec3f(r / vec2f(31000.0, 5200.0) + bend * 0.32, 0.83));
    let t = smoothstep(0.56, 1.02, a.a * 0.62 + b.a * 0.44) * U.form.z * smoothstep(0.02, 0.2, d.y);
    let through = exp(-t * 0.8);
    let c = dot(d, sun);
    let lit = trans_at(RG + 8.0, sun.y) * U.hue.rgb * (hg(c, 0.75) * 0.75 + 0.06) + air_up(vec3f(0.0, 1.0, 0.0)) / max(U.sun.w, 1e-6) * 0.8;
    return vec4f(lit * (1.0 - through) * U.sun.w * 1.6, through);
}

@compute @workgroup_size(8, 8)
fn dome(@builtin(global_invocation_id) id: vec3u) {
    let px = id.xy * 8u + U.tile.zw;
    let size = vec2f(U.tile.xy);
    if (any(px >= U.tile.xy)) { return; }
    let d = dome_dir((vec2f(px) + 0.5) / size);
    let sun = normalize(U.sun.xyz);
    let r0 = RG * 1000.0;
    let lo = r0 + U.cloud.y;
    let hi = lo + U.cloud.z;
    let b = r0 * d.y;
    let t0 = -b + sqrt(b * b - r0 * r0 + lo * lo);
    let t1 = -b + sqrt(b * b - r0 * r0 + hi * hi);
    let c = dot(d, sun);
    let zenith = air_up(vec3f(0.0, 1.0, 0.0));
    let around = (zenith + air_up(normalize(vec3f(1.0, 0.5, 0.0))) + air_up(normalize(vec3f(-1.0, 0.5, 0.0))) + air_up(normalize(vec3f(0.0, 0.5, 1.0))) + air_up(normalize(vec3f(0.0, 0.5, -1.0)))) * 0.2;
    let beam = trans_at(RG + (U.cloud.y + U.cloud.z * 0.5) * 0.001, sun.y) * U.sun.w * U.hue.rgb;
    let floor_glow = beam * max(sun.y, 0.0) * U.air.z / PI + around * U.air.z;
    let thick = clamp((U.cloud.x - 0.55) / 0.4, 0.0, 1.0) * min(U.form.x, 1.0);
    let deck = thick * thick * (3.0 - 2.0 * thick);
    var light = vec3f(0.0);
    var through = 1.0;
    var seen = 0.0;
    var mass = 0.0;
    let reach = min(t1, t0 + 70000.0);
    let sig = 0.05 * U.form.x;
    var t = t0;
    let j = grain(px);
    var first = true;
    for (var i = 0; i < 300; i++) {
        let small = clamp(t * 0.0026, 12.0, 130.0);
        if (first) { t += small * j; first = false; }
        if (t >= reach || through < 0.012) { break; }
        let p = d * t + vec3f(U.wind.x, 0.0, U.wind.y);
        let alt = length(vec3f(d.x * t, r0 + d.y * t, d.z * t)) - r0;
        let map = field_at(d.xz * t);
        if (map.y <= 0.004) { t += max(small * 3.0, 240.0 / max(length(d.xz), 0.25)); continue; }
        let cover = map.x;
        if (cover <= 0.004) { t += small * 2.0; continue; }
        let dens = cloud_at(p, alt, cover, true, 9.0);
        if (dens <= 0.0) { t += small; continue; }
        var od = 0.0;
        var at = 0.0;
        var len = 18.0;
        for (var k = 0; k < 6; k++) {
            let s = at + len * fract(j + f32(i) * 0.61803399 + f32(k) * 0.7548777);
            let q = p + sun * s;
            od += cloud_at(q, alt + sun.y * s, select(cover, field_at(d.xz * t + sun.xz * s).x, k > 1), k < 2, select(2.4, 4.0, k < 3)) * len;
            at += len;
            len *= 2.05;
        }
        od *= sig;
        let h = clamp((alt - U.cloud.y) / U.cloud.z, 0.0, 1.0);
        var e = 0.0;
        var a = 1.0;
        var g = 1.0;
        var o = od;
        for (var k = 0; k < 4; k++) {
            e += a * exp(-o) * mix(hg(c, 0.82 * g), hg(c, -0.24 * g), 0.32);
            a *= 0.62;
            g *= 0.52;
            o *= 0.34;
        }
        let open = mix(0.34, 1.0, pow(h, 0.7)) * mix(1.0, 0.55, min(dens * 1.2, 1.0)) * mix(1.0, (0.3 + 0.7 * h * h) * mix(1.5, 0.45, cover), deck);
        let src = beam * e * 2.1 + around * open * 0.95 + floor_glow * (1.0 - h) * 0.32 * (1.0 - 0.8 * deck);
        let k = dens * sig;
        let step = exp(-k * small);
        light += through * src * (1.0 - step);
        seen += through * (1.0 - step) * t;
        mass += through * (1.0 - step);
        through *= step;
        t += small;
    }
    var fog = vec3f(1.0);
    if (mass > 0.0) {
        let far = seen / mass * 0.001;
        fog = exp(-(RAY * 0.9 + vec3f(4.44e-3 * U.air.x * 1.5)) * far);
        light = light * fog + air_up(d) * (vec3f(1.0) - fog) * mass * (1.0 - 0.6 * deck);
        let gone = smoothstep(45.0, 70.0, far);
        light *= 1.0 - gone;
        through = mix(through, 1.0, gone);
    }
    let veil = high_veil(d, sun);
    let rgb = light + through * veil.rgb;
    textureStore(out_dome, vec2i(px), vec4f(rgb, through * veil.a));
}

@compute @workgroup_size(8, 8)
fn field(@builtin(global_invocation_id) id: vec3u) {
    let uv = ((vec2f(id.xy) + 0.5) / vec2f(textureDimensions(out_field)) - 0.5) * 2.0;
    let k = length(uv);
    let p = uv * k * 72000.0 + U.wind.xy;
    let c = cover_at(p);
    var wide = c;
    for (var i = 0; i < 6; i++) {
        let a = f32(i) * 1.0471976;
        wide = max(wide, cover_at(p + vec2f(cos(a), sin(a)) * 260.0));
    }
    textureStore(out_field, vec2i(id.xy), vec4f(c, wide, 0.0, 1.0));
}
