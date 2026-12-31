@group(0) @binding(18) var<storage, read> env_px: array<vec4f>;
@group(0) @binding(19) var<storage, read> env_rows: array<f32>;
@group(0) @binding(20) var<storage, read> env_cols: array<f32>;

fn env_on() -> bool {
    return P.envi.z != 0u;
}

fn env_uv(d: vec3f) -> vec2f {
    let c = P.envf.y;
    let s = P.envf.z;
    let x = d.x * c - d.z * s;
    let z = d.x * s + d.z * c;
    let y = clamp(d.y, -1.0, 1.0);
    return vec2f(atan2(x, z) / (2.0 * PI) + 0.5, atan2(sqrt(max(1.0 - y * y, 0.0)), y) / PI);
}

fn env_cell(d: vec3f) -> u32 {
    let uv = env_uv(d);
    let w = P.envi.x;
    let h = P.envi.y;
    return min(u32(max(uv.y * f32(h), 0.0)), h - 1u) * w + min(u32(max(uv.x * f32(w), 0.0)), w - 1u);
}

fn env_radiance(d: vec3f) -> vec3f {
    return env_px[env_cell(d)].xyz * P.envf.x;
}

fn env_pdf(d: vec3f) -> f32 {
    let st = sqrt(max(1.0 - d.y * d.y, 0.0));
    if st <= 1e-6 {
        return 0.0;
    }
    return env_px[env_cell(d)].w * f32(P.envi.x * P.envi.y) / (2.0 * PI * PI * st);
}

fn env_find_row(x: f32) -> u32 {
    var lo = 0u;
    var hi = P.envi.y;
    while hi - lo > 1u {
        let m = (lo + hi) / 2u;
        if env_rows[m] <= x { lo = m; } else { hi = m; }
    }
    return lo;
}

fn env_find_col(row: u32, x: f32) -> u32 {
    let base = row * (P.envi.x + 1u);
    var lo = 0u;
    var hi = P.envi.x;
    while hi - lo > 1u {
        let m = (lo + hi) / 2u;
        if env_cols[base + m] <= x { lo = m; } else { hi = m; }
    }
    return lo;
}

fn env_sample(a: f32, b: f32) -> vec4f {
    let w = P.envi.x;
    let h = P.envi.y;
    if env_rows[h] <= 0.0 {
        return vec4f(0.0);
    }
    let y = min(env_find_row(a), h - 1u);
    let fy = (a - env_rows[y]) / max(env_rows[y + 1u] - env_rows[y], 1e-12);
    let base = y * (w + 1u);
    let x = min(env_find_col(y, b), w - 1u);
    let fx = (b - env_cols[base + x]) / max(env_cols[base + x + 1u] - env_cols[base + x], 1e-12);
    let u = (f32(x) + clamp(fx, 0.0, 1.0)) / f32(w);
    let v = (f32(y) + clamp(fy, 0.0, 1.0)) / f32(h);
    let th = v * PI;
    let ph = (u - 0.5) * 2.0 * PI;
    let st = sin(th);
    let xr = st * sin(ph);
    let zr = st * cos(ph);
    let c = P.envf.y;
    let s = P.envf.z;
    let d = normalize(vec3f(xr * c + zr * s, cos(th), -xr * s + zr * c));
    return vec4f(d, env_pdf(d));
}

fn sky_rad(d: vec3f) -> vec3f {
    if env_on() {
        return env_radiance(d);
    }
    let up = smoothstep(0.0, 1.0, d.y);
    let down = smoothstep(0.0, 1.0, -d.y);
    return P.env1.xyz + (P.env0.xyz - P.env1.xyz) * up + (P.env2.xyz - P.env1.xyz) * down;
}

fn backdrop_at(d: vec3f, v: f32) -> vec3f {
    if P.bg0.w > 0.5 {
        return sky_rad(d);
    }
    return lerp3(P.bg0.xyz, P.bg1.xyz, clamp(v, 0.0, 1.0));
}
