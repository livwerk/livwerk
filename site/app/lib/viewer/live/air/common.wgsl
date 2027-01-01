const RG: f32 = 6360.0;
const RT: f32 = 6460.0;
const RAY: vec3f = vec3f(5.802e-3, 13.558e-3, 33.1e-3);
const OZONE: vec3f = vec3f(0.650e-3, 1.881e-3, 0.085e-3);
const PI: f32 = 3.14159265;

struct SkyU {
    sun: vec4f,
    air: vec4f,
    cloud: vec4f,
    form: vec4f,
    wind: vec4f,
    tile: vec4u,
    glow: vec4f,
    hue: vec4f,
}

@group(0) @binding(0) var<uniform> U: SkyU;
@group(0) @binding(1) var trans_tex: texture_2d<f32>;
@group(0) @binding(2) var multi_tex: texture_2d<f32>;
@group(0) @binding(3) var sky_samp: sampler;

struct Medium {
    ray: vec3f,
    mie: f32,
    out: vec3f,
}

fn medium(h: f32) -> Medium {
    let r = RAY * exp(-h / 8.0);
    let m = exp(-h / 1.2) * U.air.x;
    let o = OZONE * max(1.0 - abs(h - 25.0) / 15.0, 0.0) * U.air.y;
    return Medium(r, 3.996e-3 * m, r + vec3f(4.44e-3 * m) + o);
}

fn far_top(r: f32, mu: f32) -> f32 {
    return max(-r * mu + sqrt(max(r * r * (mu * mu - 1.0) + RT * RT, 0.0)), 0.0);
}

fn far_ground(r: f32, mu: f32) -> f32 {
    let d = r * r * (mu * mu - 1.0) + RG * RG;
    if (d < 0.0 || mu >= 0.0) { return -1.0; }
    return max(-r * mu - sqrt(d), 0.0);
}

fn trans_uv(r: f32, mu: f32) -> vec2f {
    let top = sqrt(RT * RT - RG * RG);
    let rho = sqrt(max(r * r - RG * RG, 0.0));
    let d = far_top(r, mu);
    let lo = RT - r;
    return vec2f((d - lo) / max(rho + top - lo, 1e-4), rho / top);
}

fn trans_at(r: f32, mu: f32) -> vec3f {
    if (far_ground(r, mu) >= 0.0) { return vec3f(0.0); }
    return textureSampleLevel(trans_tex, sky_samp, trans_uv(r, mu), 0.0).rgb;
}

fn multi_at(r: f32, mu: f32) -> vec3f {
    let uv = vec2f(mu * 0.5 + 0.5, clamp((r - RG) / (RT - RG), 0.0, 1.0));
    let q = uv * 31.0;
    let i = floor(q);
    let f = q - i;
    let a = (1.0 - f) * (1.0 - f) * (1.0 - f) / 6.0;
    let b = (4.0 - 6.0 * f * f + 3.0 * f * f * f) / 6.0;
    let d = f * f * f / 6.0;
    let w = a + b;
    let lo = (i - 0.5 + b / w) / 32.0;
    let hi = (i + 1.5 + d / (1.0 - w)) / 32.0;
    let up = mix(textureSampleLevel(multi_tex, sky_samp, vec2f(hi.x, lo.y), 0.0).rgb, textureSampleLevel(multi_tex, sky_samp, lo, 0.0).rgb, w.x);
    let down = mix(textureSampleLevel(multi_tex, sky_samp, hi, 0.0).rgb, textureSampleLevel(multi_tex, sky_samp, vec2f(lo.x, hi.y), 0.0).rgb, w.x);
    return mix(down, up, w.y);
}

fn phase_ray(c: f32) -> f32 {
    return 3.0 / (16.0 * PI) * (1.0 + c * c);
}

fn phase_mie(c: f32, g: f32) -> f32 {
    let k = 3.0 / (8.0 * PI) * (1.0 - g * g) / (2.0 + g * g);
    return k * (1.0 + c * c) / pow(max(1.0 + g * g - 2.0 * g * c, 1e-4), 1.5);
}

fn rise(v: f32) -> f32 {
    return 0.5 * PI * v * (0.3 + 0.7 * v);
}

fn dome_dir(uv: vec2f) -> vec3f {
    let a = (uv.x - 0.5) * 2.0 * PI;
    let e = rise(uv.y);
    return vec3f(sin(a) * cos(e), sin(e), cos(a) * cos(e));
}
