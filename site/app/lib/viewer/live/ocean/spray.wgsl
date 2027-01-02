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

struct Drop { at: vec3f, way: vec3f, size: f32, age: f32, kind: f32 }

fn spray_drop(base: vec4f, way: vec4f, k: f32, time: f32, form: vec4f) -> Drop {
    let a = spray_hash(k, base.x);
    let b = spray_hash(k, base.z + 3.1);
    let c = spray_hash(k, base.x + base.z);
    let e = spray_hash(k, base.x - 2.0 * base.z);
    let kind = select(select(0.0, 1.0, c > 0.5), 2.0, c > 0.8);
    var o = Drop(vec3f(base.x, base.y - 90.0, base.z), vec3f(0.0, 1.0, 0.0), 0.0, 1.0, kind);
    var t = 0.0;
    var life = 1.0;
    var power = 1.0;
    var v = vec3f(0.0);
    let side = vec2f(-way.y, way.x);
    let fan = (b - 0.5) * 2.0;
    var start = vec3f(side.x * fan, 0.0, side.y * fan);
    if (way.z > 0.0) {
        o.kind = select(2.0, 1.0, c < 0.3);
        life = (1.1 + 1.3 * a) * (0.8 + 0.06 * way.z);
        t = fract(time / life + e) * life;
        power = sqrt(way.z) * 0.3;
        start *= base.w * 0.5;
        v = vec3f(way.x * (0.3 + 1.5 * a) + side.x * fan * 1.5, 0.5 + 1.9 * e * e, way.y * (0.3 + 1.5 * a) + side.y * fan * 1.5) * power;
    } else {
        let run = time / form.z + (spray_noise(base.xz * 0.021 + 7.3) - 0.5) * 1.3 - 0.45;
        let id = floor(run);
        let strong = form.x * (0.35 + 0.9 * spray_noise(vec2f(dot(base.xz, vec2f(0.021, 0.021)) + id * 3.7, id * 1.9)));
        let local = spray_noise(base.xz * 0.37 + id * 5.3);
        t = fract(run) * form.z - a * 0.5;
        power = sqrt(max(strong, 0.05) * clamp(base.w, 0.7, 1.8)) * (0.65 + 1.5 * local * local);
        life = mix(1.1, 2.6, kind * 0.5) * (0.6 + 0.5 * power) * (0.7 + 0.6 * e);
        if (strong < 0.25) { return o; }
        v = vec3f(way.x * (0.5 + 2.1 * a) + side.x * fan * 1.7, mix(2.2 + 5.6 * e, 1.4 + 1.9 * e, kind * 0.5), way.y * (0.5 + 2.1 * a) + side.y * fan * 1.7) * power;
        start *= 1.5;
    }
    if (t <= 0.0 || t >= life) { return o; }
    let drag = 0.35 + 0.55 * o.kind;
    let slow = exp(-drag * t);
    let g = select(select(4.4, 2.6, o.kind > 0.5), 0.35, o.kind > 1.5);
    o.at = base.xyz + start + v * (1.0 - slow) / drag - vec3f(0.0, g * t * t, 0.0);
    o.way = v * slow - vec3f(0.0, 2.0 * g * t, 0.0);
    o.age = t / life;
    let wide = select(select(0.016 + 0.03 * b * b, 0.16 + 0.55 * t, o.kind > 0.5), 0.45 + 1.05 * t, o.kind > 1.5);
    o.size = wide * (0.6 + 0.8 * a) * (0.45 + 0.55 * min(power, 1.9));
    return o;
}

fn spray_place(base: vec4f, way: vec4f, k: f32, corner: vec2f, time: f32, form: vec4f, eye: vec3f) -> vec3f {
    let o = spray_drop(base, way, k, time, form);
    let look = normalize(eye - o.at);
    var up = vec3f(0.0, 1.0, 0.0);
    var long = 1.0;
    if (o.kind < 0.5) {
        up = o.way;
        long = 1.2 + length(o.way) * 0.7;
    }
    let right = normalize(cross(up, look) + vec3f(1e-5, 0.0, 0.0));
    return o.at + (right * corner.x + normalize(cross(look, right)) * corner.y * long) * o.size;
}

fn spray_seen(base: vec4f, way: vec4f, k: f32, time: f32, form: vec4f) -> vec4f {
    let o = spray_drop(base, way, k, time, form);
    return vec4f(o.size, o.age, o.kind, k);
}

fn spray_tone(seen: vec4f, corner: vec2f, light: vec3f, gap: f32, near: f32) -> vec4f {
    let k = seen.w;
    let kind = round(seen.z);
    let age = seen.y;
    let r = length(corner);
    let turn = k * 2.4;
    let q = vec2f(corner.x * cos(turn) - corner.y * sin(turn), corner.x * sin(turn) + corner.y * cos(turn));
    let n = spray_noise(q * 1.7 + k * 7.0) * 0.6 + spray_noise(q * 4.1 - k * 3.0) * 0.4;
    let ball = smoothstep(1.0, 0.0, r);
    let puff = ball * smoothstep(0.12 + 0.3 * age, 0.95, n + ball * 0.45);
    let thick = select(select(0.6, 0.34, kind > 0.5), 0.15, kind > 1.5);
    let fade = smoothstep(0.0, 0.12, age) * (1.0 - age) * (1.0 - age * 0.4);
    let alpha = select(puff, ball, kind < 0.5) * thick * fade * smoothstep(0.0, max(seen.x, 0.1), gap) * smoothstep(0.4, 2.5, near);
    return vec4f(light * (0.72 + 0.22 * corner.y * ball + 0.3 * (n - 0.5)), alpha);
}
