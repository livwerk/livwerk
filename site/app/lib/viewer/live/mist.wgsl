fn mist_seen(p: vec3f, map: texture_depth_2d, at: vec4f, range: f32, right: vec3f, up: vec3f, sun: vec3f) -> f32 {
    let v = p - at.xyz;
    let q = vec2f(dot(v, right), -dot(v, up)) / at.w * 0.5 + 0.5;
    if (any(q <= vec2f(0.003)) || any(q >= vec2f(0.997))) { return -1.0; }
    let d = textureLoad(map, vec2i(q * vec2f(textureDimensions(map))), 0);
    return select(0.0, 1.0, 0.5 + dot(v, sun) / range + 0.0004 >= d);
}

fn mist_march(eye: vec3f, spot: vec3f, jitter: f32, steps: i32, thin: vec4f, fog: vec4f, sun: vec3f, beam: vec3f, right: vec3f, up: vec3f, map0: texture_depth_2d, map1: texture_depth_2d, map2: texture_depth_2d, at0: vec4f, at1: vec4f, at2: vec4f, range: vec3f) -> vec4f {
    let v = spot - eye;
    let far = length(v);
    let d = v / max(far, 1e-4);
    let reach = min(far, thin.y);
    let g = 0.62;
    let phase = (1.0 - g * g) / pow(1.0 + g * g - 2.0 * g * dot(d, sun), 1.5) / 12.566;
    var through = 1.0;
    var got = 0.0;
    for (var i = 0; i < steps; i++) {
        let a = (f32(i) + jitter) / f32(steps);
        let t = reach * a * a;
        let dt = 2.0 * reach * a / f32(steps);
        let p = eye + d * t;
        let s = thin.x + fog.x * exp(-clamp((p.y - fog.y) / max(fog.z, 0.1), -6.0, 60.0));
        var seen = mist_seen(p, map0, at0, range.x, right, up, sun);
        if (seen < 0.0) { seen = mist_seen(p, map1, at1, range.y, right, up, sun); }
        if (seen < 0.0) { seen = mist_seen(p, map2, at2, range.z, right, up, sun); }
        if (seen < 0.0) { seen = 1.0; }
        let k = 1.0 - exp(-s * dt);
        got += through * k * seen;
        through *= 1.0 - k;
    }
    return vec4f(beam * got * phase * thin.z, min(far, 6e4));
}
