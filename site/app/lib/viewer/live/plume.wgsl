fn plume_density(q: vec3f, time: f32, noise: texture_3d<f32>, samp: sampler, form: vec4f) -> f32 {
    let h = q.y;
    if (h <= 0.0 || h >= 1.0) { return 0.0; }
    let lean = form.zw * h * h;
    let p = vec2f(q.x - lean.x, q.z - lean.y);
    let wide = mix(form.x, 0.42, pow(h, 0.75));
    let r = length(p) / wide;
    if (r > 1.5) { return 0.0; }
    let up = vec3f(q.x, h * 1.9 - time * 0.16, q.z);
    let turn = textureSampleLevel(noise, samp, up * 0.9 + vec3f(0.3, 0.0, 0.7), 0.0).gbr - 0.5;
    let big = textureSampleLevel(noise, samp, up * 1.15 + turn * 0.2, 0.0);
    let fine = textureSampleLevel(noise, samp, up * 3.7 - vec3f(0.0, time * 0.09, 0.0) + turn * 0.25, 0.0);
    let body = 1.0 - r + (big.g - 0.5) * 1.5 + (fine.g - 0.5) * 0.6 + (fine.b - 0.5) * 0.35;
    return clamp(body * 2.2, 0.0, 1.0) * smoothstep(0.0, 0.05, h) * smoothstep(1.0, 0.55, h) * mix(1.0, 0.35, h);
}

fn plume_march(eye: vec3f, spot: vec3f, depth: f32, jitter: f32, time: f32, low: vec3f, size: vec3f, noise: texture_3d<f32>, samp: sampler, form: vec4f, sun: vec3f, beam: vec3f, sky: vec3f, tint: vec3f, thick: f32) -> vec4f {
    let v = spot - eye;
    let far = length(v);
    let d = v / far;
    let a = (low - eye) / d;
    let b = (low + size - eye) / d;
    let near3 = min(a, b);
    let far3 = max(a, b);
    let t0 = max(max(near3.x, max(near3.y, near3.z)), 0.0);
    let t1 = min(min(far3.x, min(far3.y, far3.z)), depth);
    if (t1 <= t0) { return vec4f(0.0); }
    let c = dot(d, sun);
    let g = 0.45;
    let phase = mix((1.0 - g * g) / pow(1.0 + g * g - 2.0 * g * c, 1.5), 1.0, 0.45) / 12.566;
    let steps = 40;
    let dt = (t1 - t0) / f32(steps);
    let mid = vec3f(0.5, 0.0, 0.5);
    var light = vec3f(0.0);
    var through = 1.0;
    for (var i = 0; i < steps; i++) {
        let p = eye + d * (t0 + (f32(i) + jitter) * dt);
        let q = (p - low) / size - mid;
        let s = plume_density(q, time, noise, samp, form) * thick;
        if (s <= 0.002) { continue; }
        var od = 0.0;
        var reach = size.y * 0.035;
        var at = 0.0;
        for (var k = 0; k < 4; k++) {
            at += reach;
            od += plume_density((p + sun * at - low) / size - mid, time, noise, samp, form) * thick * reach;
            reach *= 1.7;
        }
        let lit = exp(-od) + 0.35 * exp(-od * 0.25);
        let open = mix(0.45, 1.0, q.y) * (0.5 + 0.5 * exp(-s * 0.5));
        let k = 1.0 - exp(-s * dt);
        light += through * k * tint * (beam * lit * phase * 3.2 + sky * open);
        through *= 1.0 - k;
        if (through < 0.01) { break; }
    }
    return vec4f(light / max(1.0 - through, 1e-4), 1.0 - through);
}
