fn spray_hash(i: f32, k: f32) -> f32 {
    return fract(sin(i * 12.9898 + k * 78.233) * 43758.5453);
}

fn spray_noise(p: vec2f) -> f32 {
    let c = floor(p);
    let f = p - c;
    let u = f * f * (3.0 - 2.0 * f);
    let h = fract(sin(vec4f(dot(c, vec2f(127.1, 311.7)), dot(c + vec2f(1.0, 0.0), vec2f(127.1, 311.7)), dot(c + vec2f(0.0, 1.0), vec2f(127.1, 311.7)), dot(c + 1.0, vec2f(127.1, 311.7)))) * 43758.5453);
    return mix(mix(h.x, h.y, u.x), mix(h.z, h.w, u.x), u.y);
}

fn spray_age(base: vec4f, time: f32, form: vec4f) -> vec2f {
    let run = time / form.z + (spray_noise(base.xz * 0.021 + 7.3) - 0.5) * 1.3 - 0.45;
    let id = floor(run);
    let strong = form.x * (0.35 + 0.9 * spray_noise(vec2f(dot(base.xz, vec2f(0.021, 0.021)) + id * 3.7, id * 1.9)));
    return vec2f(fract(run) * form.z, strong);
}

fn spray_place(base: vec4f, way: vec4f, k: f32, corner: vec2f, time: f32, form: vec4f, right: vec3f, up: vec3f) -> vec3f {
    let hit = spray_age(base, time, form);
    let a = spray_hash(k, base.x);
    let b = spray_hash(k, base.z + 3.1);
    let c = spray_hash(k, base.x + base.z);
    let mist = step(0.72, c);
    let t = hit.x - a * 0.35;
    let power = sqrt(max(hit.y, 0.05) * clamp(base.w, 0.7, 2.2));
    let life = mix(1.5, 2.9, mist) * (0.7 + 0.3 * power);
    if (t <= 0.0 || t >= life || hit.y < 0.25) { return vec3f(base.x, base.y - 90.0, base.z); }
    let side = vec2f(-way.y, way.x);
    let fan = (b - 0.5) * 2.0;
    var v = vec3f(way.x * (0.6 + 1.6 * a) + side.x * fan * 2.4, mix(3.2 + 5.2 * b * (0.4 + c), 1.9 + 1.5 * b, mist), way.y * (0.6 + 1.6 * a) + side.y * fan * 2.4) * power;
    let drag = mix(0.55, 1.5, mist);
    let went = v * (1.0 - exp(-drag * t)) / drag;
    let fall = mix(4.6, 0.7, mist) * t * t;
    let size = mix(0.16 + 0.55 * t, 0.7 + 1.5 * t, mist) * (0.6 + 0.8 * a) * (0.6 + 0.4 * power);
    let p = base.xyz + vec3f(side.x * fan * 1.4, 0.1, side.y * fan * 1.4) + went - vec3f(0.0, fall, 0.0);
    return p + (right * corner.x + up * corner.y) * size;
}

fn spray_tone(base: vec4f, k: f32, corner: vec2f, time: f32, form: vec4f, light: vec3f) -> vec4f {
    let hit = spray_age(base, time, form);
    let a = spray_hash(k, base.x);
    let c = spray_hash(k, base.x + base.z);
    let mist = step(0.72, c);
    let t = hit.x - a * 0.35;
    let life = mix(1.5, 2.9, mist) * (0.7 + 0.3 * sqrt(max(hit.y, 0.05) * clamp(base.w, 0.7, 2.2)));
    let q = clamp(t / life, 0.0, 1.0);
    let r = length(corner);
    let n = spray_noise(corner * 2.6 + k * 7.0) * 0.45 + spray_noise(corner * 7.0 - k * 3.0) * 0.33 + spray_noise(corner * 19.0 + k) * 0.22;
    let drops = smoothstep(0.42 + q * 0.3, 0.75 + q * 0.2, n + (1.0 - r) * 0.42);
    let soft = smoothstep(1.0, 0.1, r) * smoothstep(0.2, 0.75, n);
    let alpha = mix(drops * 0.62, soft * soft * 0.1, mist) * smoothstep(0.0, 0.06, q) * smoothstep(1.0, 0.45, q) * smoothstep(1.0, 0.8, r);
    return vec4f(light * mix(0.5 + 0.35 * (corner.y * 0.5 + 0.5) + 0.4 * (n - 0.3), 0.9, mist), alpha);
}
