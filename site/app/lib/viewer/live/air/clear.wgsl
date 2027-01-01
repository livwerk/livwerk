@group(0) @binding(4) var out_flat: texture_storage_2d<rgba16float, write>;

@compute @workgroup_size(8, 8)
fn trans(@builtin(global_invocation_id) id: vec3u) {
    let uv = (vec2f(id.xy) + 0.5) / vec2f(256.0, 64.0);
    let top = sqrt(RT * RT - RG * RG);
    let rho = top * uv.y;
    let r = sqrt(rho * rho + RG * RG);
    let d = mix(RT - r, rho + top, uv.x);
    let mu = select(clamp((top * top - rho * rho - d * d) / (2.0 * r * d), -1.0, 1.0), 1.0, d <= 1e-4);
    var sum = vec3f(0.0);
    let dt = d / 40.0;
    for (var i = 0; i < 40; i++) {
        let t = (f32(i) + 0.5) * dt;
        let h = sqrt(max(r * r + t * t + 2.0 * r * mu * t, RG * RG)) - RG;
        sum += medium(h).out * dt;
    }
    textureStore(out_flat, vec2i(id.xy), vec4f(exp(-sum), 1.0));
}

@compute @workgroup_size(8, 8)
fn multi(@builtin(global_invocation_id) id: vec3u) {
    let uv = vec2f(id.xy) / 31.0;
    let mu_s = uv.x * 2.0 - 1.0;
    let r = RG + clamp(uv.y, 0.001, 0.999) * (RT - RG);
    let sun = vec3f(sqrt(max(1.0 - mu_s * mu_s, 0.0)), mu_s, 0.0);
    var light = vec3f(0.0);
    var again = vec3f(0.0);
    for (var i = 0; i < 64; i++) {
        let y = 1.0 - (f32(i) + 0.5) / 32.0;
        let a = f32(i) * 2.39996323;
        let d = vec3f(cos(a) * sqrt(1.0 - y * y), y, sin(a) * sqrt(1.0 - y * y));
        let g = far_ground(r, d.y);
        let len = select(g, far_top(r, d.y), g < 0.0);
        let dt = len / 20.0;
        var tr = vec3f(1.0);
        for (var k = 0; k < 20; k++) {
            let p = vec3f(0.0, r, 0.0) + d * ((f32(k) + 0.5) * dt);
            let rp = length(p);
            let m = medium(rp - RG);
            let s = m.ray + m.mie;
            let step = exp(-m.out * dt);
            let took = tr * s * (1.0 - step) / max(m.out, vec3f(1e-9));
            light += took * trans_at(rp, dot(p, sun) / rp) / (4.0 * PI);
            again += took;
            tr *= step;
        }
        if (g >= 0.0) {
            let p = vec3f(0.0, r, 0.0) + d * len;
            let up = dot(normalize(p), sun);
            light += tr * trans_at(RG + 0.001, up) * max(up, 0.0) * U.air.z / PI;
        }
    }
    let psi = light / 64.0 / max(vec3f(1.0) - again / 64.0, vec3f(0.05));
    textureStore(out_flat, vec2i(id.xy), vec4f(psi, 1.0));
}

@compute @workgroup_size(8, 8)
fn air(@builtin(global_invocation_id) id: vec3u) {
    let size = vec2f(textureDimensions(out_flat));
    let d = dome_dir((vec2f(id.xy) + 0.5) / size);
    let sun = normalize(U.sun.xyz);
    let r0 = RG + 0.06;
    let len = far_top(r0, d.y);
    let c = dot(d, sun);
    var tr = vec3f(1.0);
    var sum = vec3f(0.0);
    var t = 0.0;
    for (var i = 0; i < 40; i++) {
        let a = f32(i + 1) / 40.0;
        let next = len * a * a;
        let dt = next - t;
        let p = vec3f(0.0, r0, 0.0) + d * (t + 0.5 * dt);
        let rp = length(p);
        let m = medium(rp - RG);
        let mu = dot(p, sun) / rp;
        let s = trans_at(rp, mu) * (m.ray * phase_ray(c) + m.mie * phase_mie(c, 0.8)) + multi_at(rp, mu) * (m.ray + m.mie);
        let step = exp(-m.out * dt);
        sum += tr * s * (1.0 - step) / max(m.out, vec3f(1e-9));
        tr *= step;
        t = next;
    }
    textureStore(out_flat, vec2i(id.xy), vec4f(sum * U.sun.w * U.hue.rgb, 1.0));
}
