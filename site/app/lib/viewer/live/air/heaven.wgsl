fn air_spot(d: vec3f) -> vec2f {
    let e = asin(clamp(d.y, 0.0, 1.0)) / 1.5707963;
    return vec2f(atan2(d.x, d.z) * 0.15915494 + 0.5, (-0.3 + sqrt(0.09 + 2.8 * e)) / 1.4);
}

fn air_clear(d: vec3f, clear_tex: texture_2d<f32>, samp: sampler) -> vec3f {
    let size = vec2f(textureDimensions(clear_tex));
    let q = air_spot(d) * size - 0.5;
    let i = floor(q);
    let f = q - i;
    let a = (1.0 - f) * (1.0 - f) * (1.0 - f) / 6.0;
    let b = (4.0 - 6.0 * f * f + 3.0 * f * f * f) / 6.0;
    let e = f * f * f / 6.0;
    let c = 1.0 - a - b - e;
    let lo = (i - 0.5 + b / (a + b)) / size;
    let hi = (i + 1.5 + e / (c + e)) / size;
    let w = a + b;
    let top = clamp(vec2f(lo.y, hi.y), vec2f(0.002), vec2f(0.998));
    let up = mix(textureSampleLevel(clear_tex, samp, vec2f(hi.x, top.x), 0.0).rgb, textureSampleLevel(clear_tex, samp, vec2f(lo.x, top.x), 0.0).rgb, w.x);
    let down = mix(textureSampleLevel(clear_tex, samp, vec2f(hi.x, top.y), 0.0).rgb, textureSampleLevel(clear_tex, samp, vec2f(lo.x, top.y), 0.0).rgb, w.x);
    return mix(down, up, w.y);
}

fn air_moved(d: vec3f, age: f32, flow: vec3f) -> vec3f {
    return normalize(d + vec3f(flow.x, 0.0, flow.y) * (age * max(d.y, 0.02) / max(flow.z, 100.0)));
}

fn air_cloud(d: vec3f, one: texture_2d<f32>, two: texture_2d<f32>, samp: sampler, flow: vec3f, turn: vec4f) -> vec4f {
    if (turn.x < -0.5) { return vec4f(0.0, 0.0, 0.0, 1.0); }
    let edge = 0.5 / f32(textureDimensions(one).y);
    let was = air_spot(air_moved(d, turn.z, flow));
    let now = air_spot(air_moved(d, turn.w, flow));
    let a = vec2f(was.x, clamp(was.y, edge, 1.0 - edge));
    let b = vec2f(now.x, clamp(now.y, edge, 1.0 - edge));
    if (turn.x < 0.5) {
        return mix(textureSampleLevel(two, samp, a, 0.0), textureSampleLevel(one, samp, b, 0.0), turn.y);
    }
    return mix(textureSampleLevel(one, samp, a, 0.0), textureSampleLevel(two, samp, b, 0.0), turn.y);
}

fn air_star(d: vec3f) -> vec3f {
    let q = d * 190.0;
    let c = floor(q);
    var h = vec3u(vec3i(c) + 1000) * vec3u(1664525u, 22695477u, 48271u);
    h.x += h.y * h.z; h.y += h.z * h.x; h.z += h.x * h.y;
    h ^= h >> vec3u(16u);
    h.x += h.y * h.z; h.y += h.z * h.x; h.z += h.x * h.y;
    let r = vec3f(h >> vec3u(8u)) / 16777216.0;
    if (r.x < 0.985) { return vec3f(0.0); }
    let o = q - c - 0.3 - 0.4 * vec3f(r.y, r.z, fract(r.y * 7.1));
    let k = exp(-dot(o, o) * 60.0) * pow(r.z, 4.0);
    return mix(vec3f(1.0, 0.82, 0.66), vec3f(0.72, 0.84, 1.0), r.y) * k;
}

fn air_seen(d: vec3f, clear_tex: texture_2d<f32>, one: texture_2d<f32>, two: texture_2d<f32>, samp: sampler, flow: vec3f, turn: vec4f, sun: vec3f, disc: vec3f, ground: vec3f, stars: f32) -> vec3f {
    let up = normalize(vec3f(d.x, max(d.y, 0.0005), d.z));
    let cloud = air_cloud(up, one, two, samp, flow, turn);
    let c = dot(d, sun);
    let spot = smoothstep(0.999962, 0.999982, c) * step(0.0, d.y);
    let night = max(stars, smoothstep(0.02, -0.16, sun.y));
    let sky = air_clear(up, clear_tex, samp) + disc * spot + air_star(d) * night;
    let seen = sky * cloud.a + cloud.rgb;
    return mix(ground, seen, smoothstep(-0.02, 0.0, d.y));
}

fn air_shade(p: vec3f, sun: vec3f, one: texture_2d<f32>, two: texture_2d<f32>, samp: sampler, flow: vec3f, turn: vec4f, depth: f32) -> f32 {
    if (turn.x < -0.5 || sun.y <= 0.01 || depth <= 0.0) { return 1.0; }
    let h = flow.z * 1.25;
    let t = (h - p.y) / sun.y;
    let a = air_cloud(normalize(vec3f(p.x + sun.x * t, h, p.z + sun.z * t)), one, two, samp, flow, turn).a;
    return mix(1.0, a, depth);
}

fn air_haze(color: vec4f, p: vec3f, eye: vec3f, clear_tex: texture_2d<f32>, samp: sampler, haze: f32, fog: vec4f, sun: vec3f, beam: vec3f) -> vec4f {
    let v = p - eye;
    let far = length(v);
    let d = v / max(far, 1e-4);
    let km = far * 0.001;
    let thin = exp(-(vec3f(5.802e-3, 13.558e-3, 33.1e-3) + vec3f(0.02 * haze * exp(-max(min(eye.y, p.y), 0.0) / 1200.0))) * km);
    let low = air_clear(normalize(vec3f(d.x, max(d.y, 0.012), d.z)), clear_tex, samp);
    var c = color.rgb * thin + low * (vec3f(1.0) - thin);
    if (fog.x > 0.0) {
        let k = v.y / fog.z;
        let slope = select((1.0 - exp(-clamp(k, -40.0, 40.0))) / k, 1.0, abs(k) < 1e-3);
        let od = min(fog.x * far * exp(-clamp((eye.y - fog.y) / fog.z, -6.0, 60.0)) * slope, 50.0);
        let g = 0.72;
        let phase = (1.0 - g * g) / pow(1.0 + g * g - 2.0 * g * dot(d, sun), 1.5) / 12.566;
        let round = (air_clear(vec3f(0.0, 1.0, 0.0), clear_tex, samp) + low * 2.0) / 3.0;
        c = mix(round + beam * (phase * 0.55 * (1.0 - fog.w) + 0.03), c, exp(-od));
    }
    return vec4f(mix(color.rgb, c, color.a), color.a);
}
