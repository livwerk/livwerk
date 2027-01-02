fn sea_noise(p: vec2f) -> f32 {
    let c = floor(p);
    let f = p - c;
    let u = f * f * (3.0 - 2.0 * f);
    let h = fract(sin(vec4f(dot(c, vec2f(127.1, 311.7)), dot(c + vec2f(1.0, 0.0), vec2f(127.1, 311.7)), dot(c + vec2f(0.0, 1.0), vec2f(127.1, 311.7)), dot(c + 1.0, vec2f(127.1, 311.7)))) * 43758.5453);
    return mix(mix(h.x, h.y, u.x), mix(h.z, h.w, u.x), u.y);
}

fn sea_coast(p: vec2f, shore: texture_2d<f32>, samp: sampler, area: vec4f) -> vec4f {
    if (area.w < 0.5) { return vec4f(-1e4, 1e4, 0.0, 0.0); }
    let size = f32(textureDimensions(shore).x);
    let q = (p - area.xy) / area.z;
    let e = min(min(q.x, size - 1.0 - q.x), min(q.y, size - 1.0 - q.y));
    if (e <= 0.0) { return vec4f(-1e4, 1e4, 0.0, 0.0); }
    let c = textureSampleLevel(shore, samp, (q + 0.5) / size, 0.0);
    let k = smoothstep(0.0, size * 0.06, e);
    return vec4f(mix(-60.0, c.x, k), mix(1e3, c.y, k), c.zw * k);
}

fn sea_roll(p: vec2f, coast: vec4f, time: f32, form: vec4f) -> vec4f {
    let long = form.y;
    let d = coast.y;
    if (d > long * 4.0 || d < -long * 0.8) { return vec4f(0.0); }
    let side = vec2f(-coast.w, coast.z);
    let along = dot(p, side);
    let wave = sea_noise(p * 0.055 + vec2f(time * 0.03, 0.0));
    let run = d / long + time / form.z + (sea_noise(p * 0.021 + 7.3) - 0.5) * 1.3;
    let s = fract(run) - 0.5;
    let id = floor(run);
    let strong = form.x * (0.35 + 0.9 * sea_noise(vec2f(along * 0.03 + id * 3.7, id * 1.9))) * (0.6 + 0.6 * wave);
    let grow = smoothstep(long * 3.6, long * 1.3, d) * smoothstep(-long * 0.1, long * 0.5, d);
    let wide = select(0.17, mix(0.11, 0.06, smoothstep(long * 2.0, long * 0.8, d)), s < 0.0);
    let crest = exp(-s * s / (wide * wide));
    let broke = smoothstep(long * 1.9, long * 0.7, d);
    let torn = sea_noise(vec2f(along * 0.45, d * 0.16 + time * 0.3)) * 0.6 + sea_noise(vec2f(along * 1.3, d * 0.5) + id) * 0.4;
    let trail = smoothstep(-0.02, 0.06, s) * exp(-max(s, 0.0) * mix(7.0, 2.6, torn)) * broke;
    let lip = smoothstep(0.8, 0.97, crest) * smoothstep(long * 2.4, long * 1.3, d) * smoothstep(0.15, 0.5, torn + strong * 0.12);
    let over = broke * strong * smoothstep(0.5, 1.0, crest) * select(0.5, 1.0, s < 0.0);
    let tip = over * 0.22 * smoothstep(0.02, -0.05, s);
    return vec4f(strong * grow * crest - tip, clamp(trail * (0.55 + torn * 0.8) + lip, 0.0, 1.0) * smoothstep(-long * 0.8, 0.0, d + long * 0.35), crest * grow, over);
}

fn sea_drift(p: vec2f, shore: texture_2d<f32>, samp: sampler, area: vec4f, time: f32, form: vec4f, beat: f32) -> vec3f {
    let coast = sea_coast(p, shore, samp, area);
    let k = smoothstep(0.02, 0.2, sea_roll(p, coast, time, form).z);
    return vec3f(coast.z, 0.0, coast.w) * k * form.y / form.z * beat;
}

fn sea_calm(depth: f32, high: f32) -> f32 {
    return smoothstep(0.05, max(high * 1.6, 0.6), depth) * 0.92 + 0.08 * smoothstep(-0.1, 0.2, depth);
}

fn sea_place(p: vec2f, eye: vec3f, time: f32, level: f32, tide: texture_2d_array<f32>, wrap: sampler, sizes: vec3f, shore: texture_2d<f32>, samp: sampler, area: vec4f, form: vec4f) -> vec3f {
    let away = distance(p, eye.xz);
    let coast = sea_coast(p, shore, samp, area);
    let calm = sea_calm(level - coast.x, form.x);
    var o = vec3f(0.0);
    for (var b = 0; b < 3; b++) {
        let s = 1.0 / sizes[b];
        o += textureSampleLevel(tide, wrap, p * s, b, max(log2(max(away, 1.0) * 0.006 * 256.0 * s), 0.0)).xyz;
    }
    let roll = sea_roll(p, coast, time, form);
    let swash = (sin(time * 6.2831853 / form.z) * 0.5 + 0.5) * form.x * 0.22 * smoothstep(form.y * 0.6, -form.y * 0.3, coast.y);
    let lean = vec2f(coast.z, coast.w) * (roll.z * form.x * 0.55 + roll.w * 0.75);
    return vec3f(p.x + o.x * calm + lean.x, level + o.y * calm + roll.x + swash, p.y + o.z * calm + lean.y);
}

fn sea_line(d: f32, lens: vec2f) -> f32 {
    return lens.x * lens.y / max(d * (lens.y - lens.x) + lens.x, 1e-9);
}

fn sea_depth(uv: vec2f, map: texture_depth_2d, lens: vec2f) -> f32 {
    let size = vec2f(textureDimensions(map));
    return sea_line(textureLoad(map, vec2i(clamp(uv, vec2f(0.0), vec2f(0.9999)) * size), 0), lens);
}

fn sea_trace(p: vec3f, r: vec3f, view: mat4x4f, under: texture_2d<f32>, depth: texture_depth_2d, samp: sampler, lens: vec2f, jitter: f32) -> vec4f {
    let c0 = view * vec4f(p, 1.0);
    let cr = view * vec4f(r, 0.0);
    var far = 260.0;
    if (cr.w < -1e-6) { far = min(far, max(c0.w - 0.06, 0.0) / -cr.w); }
    var low = 0.0;
    for (var i = 0; i < 22; i++) {
        let u = (f32(i) + 0.4 + 0.6 * jitter) / 22.0;
        let t = far * u * u;
        let c = c0 + cr * t;
        if (c.w < 0.05) { break; }
        let uv = vec2f(c.x, -c.y) / c.w * 0.5 + 0.5;
        if (any(uv < vec2f(0.0)) || any(uv > vec2f(1.0))) { break; }
        let seen = sea_depth(uv, depth, lens);
        let gap = c.w - seen;
        if (gap > 0.0 && gap < max(0.5, (t - low) * 1.3) + 0.02 * c.w && seen > c0.w * 0.3) {
            let e = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
            return vec4f(min(textureSampleLevel(under, samp, uv, 0.0).rgb, vec3f(20.0)), clamp(e / 0.07, 0.0, 1.0));
        }
        low = t;
    }
    return vec4f(0.0);
}

struct SeaLook { slope: vec2f, ruffle: f32, foam: f32, lift: f32 }

fn sea_look(p: vec2f, dx: vec2f, dy: vec2f, tide: texture_2d_array<f32>, wrap: sampler, sizes: vec3f, calm: f32) -> SeaLook {
    var o = SeaLook(vec2f(0.0), 0.0, 0.0, 0.0);
    for (var b = 0; b < 3; b++) {
        let s = 1.0 / sizes[b];
        let a = textureSampleGrad(tide, wrap, p * s, b, dx * s, dy * s);
        let m = textureSampleGrad(tide, wrap, p * s, b + 3, dx * s, dy * s);
        let k = select(calm, mix(calm, 1.0, 0.5), b == 2);
        o.slope += m.xy * k;
        o.ruffle += max(m.z - dot(m.xy, m.xy), 0.0) * k;
        o.foam = max(o.foam, a.w * select(1.0, 0.55, b == 2) * k);
        o.lift += a.y * k;
    }
    let q = p / (sizes.z * 0.137);
    let fine = textureSampleGrad(tide, wrap, q.yx, 5, dx / (sizes.z * 0.137), dy / (sizes.z * 0.137));
    o.slope += fine.yx * 0.45;
    o.ruffle += max(fine.z - dot(fine.xy, fine.xy), 0.0) * 0.2;
    return o;
}

fn sea_shade(spot: vec3f, p: vec2f, dx: vec2f, dy: vec2f, eye: vec3f, uv: vec2f, time: f32, level: f32, jitter: f32, tide: texture_2d_array<f32>, wrap: sampler, sizes: vec3f, shore: texture_2d<f32>, samp: sampler, area: vec4f, form: vec4f, view: mat4x4f, lens: vec2f, under: texture_2d<f32>, depth: texture_depth_2d, sun: vec3f, beam: vec3f, lit: f32, absorb: vec3f, tint: vec3f, foamy: f32, clear_tex: texture_2d<f32>, one: texture_2d<f32>, two: texture_2d<f32>, dome: sampler, flow: vec3f, turn: vec4f, ground: vec3f, stars: f32, even: vec3f) -> vec4f {
    let coast = sea_coast(p, shore, samp, area);
    let calm = sea_calm(level - coast.x, form.x);
    let sea = sea_look(p, dx, dy, tide, wrap, sizes, calm);
    let e = 0.35;
    let h0 = sea_roll(p, coast, time, form);
    var slope = sea.slope;
    if (h0.z > 0.001) {
        let hx = sea_roll(p + vec2f(e, 0.0), sea_coast(p + vec2f(e, 0.0), shore, samp, area), time, form).x;
        let hz = sea_roll(p + vec2f(0.0, e), sea_coast(p + vec2f(0.0, e), shore, samp, area), time, form).x;
        slope += clamp(vec2f(hx - h0.x, hz - h0.x) / e, vec2f(-2.2), vec2f(2.2));
    }
    let v = normalize(eye - spot);
    var n = normalize(vec3f(-slope.x, 1.0, -slope.y));
    let below = eye.y < spot.y && dot(n, v) < 0.0 && h0.z < 0.3;
    if (below) { n = -n; }
    let nv0 = dot(n, v);
    if (nv0 < 0.03) { n = normalize(n + v * (0.06 - nv0)); }
    let nv = max(dot(n, v), 0.02);
    let light = even * 1.1 + beam * max(sun.y, 0.0) * lit * 0.32;
    let deep = tint * light;
    let wet = (tint / max(max(tint.r, tint.g), max(tint.b, 0.01)) * 0.2 + tint * 0.6) * light;
    let c0 = view * vec4f(spot, 1.0);
    if (below) {
        let b = refract(-v, n, 1.33);
        if (dot(b, b) < 0.5) {
            return vec4f(wet * 1.1, 1.0);
        }
        let sky = air_seen(normalize(b), clear_tex, one, two, dome, flow, turn, sun, beam * 24.0 * lit, ground, stars);
        let f = 0.02 + 0.98 * pow(1.0 - clamp(dot(-n, b), 0.0, 1.0), 5.0);
        return vec4f(mix(sky, wet, clamp(f, 0.0, 1.0)), 1.0);
    }
    var bent = uv;
    let flat = sea_depth(uv, depth, lens) - c0.w;
    let push = vec2f(n.x, n.z) * clamp(flat, 0.0, 3.0) * 0.06 / max(c0.w * 0.12, 1.0);
    let right = normalize(vec2f(view[0].x, view[2].x));
    bent = clamp(uv + vec2f(dot(push, right), -dot(push, vec2f(-right.y, right.x))), vec2f(0.001), vec2f(0.999));
    var away = sea_depth(bent, depth, lens) - c0.w;
    if (away < 0.0) { bent = uv; away = max(flat, 0.0); }
    let path = away * length(eye - spot) / max(c0.w, 0.01);
    let bottom = min(textureSampleLevel(under, samp, bent, 0.0).rgb, vec3f(30.0));
    let drop = path * max(v.y, 0.06);
    let gone = exp(-absorb * (path + drop * 0.7));
    let crest = smoothstep(-0.2, 1.1, (sea.lift + h0.x * 1.4) / max(form.x, 0.15));
    let thru = pow(max(dot(-v, normalize(sun + vec3f(0.0, -0.35, 0.0))), 0.0), 3.0);
    let glow = tint * vec3f(0.7, 1.7, 1.45) * (beam * lit * (crest * (0.22 + thru * 1.3) + 0.03) + even * h0.z * 1.2);
    var body = bottom * gone + (deep + glow) * (1.0 - exp(-absorb.g * path * 1.6));
    let spread = clamp(sea.ruffle + 0.0022, 0.0022, 0.35);
    let one_s = sqrt(spread * 0.5);
    let rise = nv / sqrt(max(1.0 - nv * nv, 1e-4));
    let aside = v - n * nv;
    let m = normalize(n + aside / max(length(aside), 1e-4) * (one_s * one_s / (rise + 0.8 * one_s)));
    var r = reflect(-v, m);
    r = normalize(vec3f(r.x, max(r.y, 0.015), r.z));
    let fresnel = 0.02 + 0.98 * pow(1.0 - max(dot(m, v), 0.0), 5.0) / (1.0 + 11.0 * sqrt(spread));
    var mirror = air_seen(r, clear_tex, one, two, dome, flow, turn, sun, vec3f(0.0), ground, stars);
    let hit = sea_trace(spot, r, view, under, depth, samp, lens, jitter);
    mirror = mix(mirror, hit.rgb, hit.a);
    let h = normalize(v + sun);
    let nh = max(dot(n, h), 1e-3);
    let nl = max(dot(n, sun), 0.0);
    let a2 = spread;
    let d = exp((nh * nh - 1.0) / (a2 * nh * nh)) / (3.14159 * a2 * nh * nh * nh * nh);
    let g = 0.5 / max(nl * sqrt(nv * nv * (1.0 - a2) + a2) + nv * sqrt(nl * nl * (1.0 - a2) + a2), 1e-4);
    let glint = min(d * g * (0.02 + 0.98 * pow(1.0 - max(dot(v, h), 0.0), 5.0)) * nl, 30.0);
    var c = mix(body, mirror, clamp(fresnel, 0.0, 1.0)) + beam * lit * glint;
    let blur = max(length(dx), length(dy));
    let lace = 0.5 + (sea_noise(p * 2.3 + vec2f(time * 0.1, 0.0)) - 0.5) * 0.5 * smoothstep(0.45, 0.1, blur) + (sea_noise(p * 6.1 - vec2f(0.0, time * 0.17)) - 0.5) * 0.36 * smoothstep(0.17, 0.04, blur) + (sea_noise(p * 15.0) - 0.5) * 0.2 * smoothstep(0.07, 0.015, blur);
    let edge = smoothstep(0.55, 0.0, drop) * smoothstep(-0.02, 0.04, drop) * select(0.0, 1.0, coast.y < form.y * 1.5);
    let much = clamp(max(sea.foam * foamy, max(h0.y * min(foamy * 2.0, 1.2), edge * 0.85)), 0.0, 1.0);
    let foam = smoothstep(1.0 - much * 0.86, 1.46 - much * 0.86, lace + much * 0.14) * smoothstep(0.0, 0.1, much);
    let white = vec3f(0.72, 0.76, 0.78) * (0.38 + 0.72 * lace) * (even + beam * lit * (0.1 + 0.9 * max(dot(n, sun), 0.0)) * 0.26);
    c = mix(c, white, clamp(foam, 0.0, 0.96));
    let rim = max(smoothstep(0.0, 0.07, drop), foam);
    return vec4f(c, rim);
}

fn sea_caustic(p: vec3f, level: f32, sun: vec3f, tide: texture_2d_array<f32>, wrap: sampler, sizes: vec3f) -> f32 {
    let d = level - p.y;
    if (d <= 0.02) { return 1.0; }
    let b = refract(-sun, vec3f(0.0, 1.0, 0.0), 0.75);
    let q = p.xz + b.xz / b.y * d;
    let e = 0.07 + d * 0.009;
    var div = 0.0;
    for (var k = 1; k < 3; k++) {
        let s = 1.0 / sizes[k];
        let l = max(log2(e * 256.0 * s), 0.0);
        div += textureSampleLevel(tide, wrap, (q + vec2f(e, 0.0)) * s, k + 3, l).x - textureSampleLevel(tide, wrap, (q - vec2f(e, 0.0)) * s, k + 3, l).x;
        div += textureSampleLevel(tide, wrap, (q + vec2f(0.0, e)) * s, k + 3, l).y - textureSampleLevel(tide, wrap, (q - vec2f(0.0, e)) * s, k + 3, l).y;
    }
    let bend = 1.0 - div / (2.0 * e) * min(d, 7.0) * 0.25;
    let c = min(1.0 / (abs(bend) + 0.2), 5.0) * 0.92;
    return mix(1.0, c * 0.86, smoothstep(0.02, 0.5, d)) * mix(1.0, 0.55, smoothstep(6.0, 40.0, d));
}

fn sea_dive(color: vec4f, spot: vec3f, eye: vec3f, level: f32, absorb: vec3f, tint: vec3f, sun: vec3f, beam: vec3f, zenith: vec3f, far: f32, jitter: f32, time: f32) -> vec4f {
    let v = spot - eye;
    let d = v / max(length(v), 1e-4);
    var path = min(length(v), far);
    if (d.y > 1e-4) { path = min(path, (level - eye.y) / d.y); }
    let deep = max(level - eye.y, 0.0);
    let gone = exp(-absorb * path);
    let bent = refract(-sun, vec3f(0.0, 1.0, 0.0), 0.75);
    let g = 0.6;
    let phase = (1.0 - g * g) / pow(1.0 + g * g + 2.0 * g * dot(d, bent), 1.5) * 0.3;
    let body = tint / max(max(tint.r, tint.g), max(tint.b, 0.01)) * 0.2 + tint * 0.6;
    let look = exp(-absorb * deep * 0.5) * (0.8 + 0.6 * d.y);
    var rays = 0.0;
    let reach = min(path, 34.0);
    for (var i = 0; i < 16; i++) {
        let t = reach * (f32(i) + jitter) / 16.0;
        let p = eye + d * t;
        let down = max(level - p.y, 0.0);
        let q = p.xz + bent.xz / bent.y * down;
        let s = sea_noise(q * 0.16 + vec2f(time * 0.05, 0.0)) * 0.6 + sea_noise(q * 0.47 - vec2f(0.0, time * 0.11)) * 0.4;
        rays += smoothstep(0.56, 0.8, s) * exp(-absorb.b * t - down * absorb.g * 0.25);
    }
    rays *= reach / 34.0 / 16.0;
    let light = body * (zenith * 1.5 + beam * max(sun.y, 0.0) * (0.08 + phase * 0.05 + (0.6 + phase) * 4.0 * rays)) * look;
    return vec4f(color.rgb * gone + light * (1.0 - gone), color.a);
}

fn sea_mote(k: f32, eye: vec3f, corner: vec2f, time: f32, right: vec3f, up: vec3f, level: f32) -> vec3f {
    let h = fract(sin(vec3f(k * 12.9898, k * 78.233, k * 37.719)) * 43758.5453);
    let box = vec3f(14.0, 9.0, 14.0);
    let flow = vec3f(sin(time * 0.11 + h.x * 6.0) * 0.5 + time * 0.05, sin(time * 0.23 + h.y * 9.0) * 0.3 - time * 0.02, cos(time * 0.09 + h.z * 6.0) * 0.5);
    let p = eye + (fract(h + (flow - eye) / box) - 0.5) * box;
    let size = mix(0.004, 0.014, h.x * h.y) * step(p.y, level - 0.1);
    return p + (right * corner.x + up * corner.y) * size;
}
