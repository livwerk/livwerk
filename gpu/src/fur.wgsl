@group(0) @binding(23) var<storage, read> fur_pts: array<vec4f>;
@group(0) @binding(24) var<storage, read> fur_tint: array<vec2u>;
@group(0) @binding(25) var<storage, read> fur_head: array<vec4u>;

const FUR_WHO: u32 = 4194303u;
const FUR_SPARE: u32 = 10u;
const FUR_ETA: f32 = 1.55;
const TAU: f32 = 6.2831855;

struct Fiber { t: vec3f, off: vec3f, r: f32, wet: f32, feel: vec4f }
struct Fur { t: vec3f, w: vec3f, z: vec3f, a: array<vec3f, 4>, q: vec4f, v: vec4f, so: vec4f, co: vec4f, norm: vec4f, bend: vec3f, s: f32, peak: f32, lift: f32 }

var<private> fiber: Fiber;
var<private> fur: Fur;

fn is_fur(who: u32) -> bool {
    return who >= FUR_WHO;
}

fn fur_side(t0: vec3f, t: vec3f, strand: u32) -> vec3f {
    let a = f32((strand * 0x9e3779b9u) >> 16u) * (PI / 65536.0);
    let q = perp(t0);
    let to = q * cos(a) + cross(t0, q) * sin(a);
    let s = to - t * dot(to, t);
    return select(norm_or(s, X3), perp(t), length(s) < 0.05);
}

fn fur_along(base: u32, i: u32, n: u32) -> vec3f {
    return norm_or(fur_pts[base + min(i + 1u, n)].xyz - fur_pts[base + max(i, 1u) - 1u].xyz, Y3);
}

fn fur_corner(base: u32, i: u32, n: u32, strand: u32, k: u32) -> vec3f {
    let p = fur_pts[base + i];
    let t = fur_along(base, i, n);
    let s = fur_side(fur_along(base, 0u, n), t, strand);
    let to = select(s, cross(t, s), k > 1u);
    return p.xyz + to * select(-p.w, p.w, (k & 1u) == 1u);
}

fn fur_surf(t: u32, u: f32, v: f32, who: u32) -> Surf {
    let at = (who - FUR_WHO) * 3u;
    let h = fur_head[at];
    let part = t / 4u;
    let strand = part / h.y;
    let i = part % h.y;
    let base = h.x + strand * (h.y + 1u);
    let pair = (t & 2u);
    let odd = (t & 1u) == 1u;
    let p0 = fur_corner(base, i, h.y, strand, pair);
    let p1 = select(fur_corner(base, i, h.y, strand, pair + 1u), fur_corner(base, i + 1u, h.y, strand, pair + 1u), odd);
    let p2 = fur_corner(base, i + 1u, h.y, strand, select(pair + 1u, pair, odd));
    let p = p0 * (1.0 - u - v) + p1 * u + p2 * v;
    let k = clamp(select(v, u + v, odd), 0.0, 1.0);
    let a = fur_pts[base + i];
    let b = fur_pts[base + i + 1u];
    let tint = fur_tint[h.z + strand];
    let ca = unpack8(tint.x).xyz / 255.0;
    let cb = unpack8(tint.y) / 255.0;
    let up = (f32(i) + k) / f32(h.y);
    fiber = Fiber(norm_or(mix(fur_along(base, i, h.y), fur_along(base, i + 1u, h.y), k), Y3), p - mix(a.xyz, b.xyz, k), mix(a.w, b.w, k), cb.w, bitcast<vec4f>(fur_head[at + 2u]));
    var c = mix(ca * ca, cb.xyz * cb.xyz, up * (1.7 - 0.7 * up));
    if fiber.wet > 0.0 {
        c = pow(max(c, vec3f(0.0)), vec3f(1.0 + 1.5 * fiber.wet)) * (1.0 - 0.3 * fiber.wet);
    }
    let ng = norm_or(cross(p1 - p0, p2 - p0), Y3);
    return Surf(p, ng, ng, vec2f(0.5, up), vec4f(c, 1.0), h.w, fur_head[at + 1u].x, t, who);
}

fn fur_log_i0(x: vec4f) -> vec4f {
    let t = (x / 3.75) * (x / 3.75);
    let low = 1.0 + t * (3.5156229 + t * (3.0899424 + t * (1.2067492 + t * (0.2659732 + t * (0.0360768 + t * 0.0045813)))));
    let y = 3.75 / max(x, vec4f(3.75));
    let high = 0.39894228 + y * (0.01328592 + y * (0.00225319 + y * (-0.00157565 + y * (0.00916281 + y * (-0.02057706 + y * (0.02635537 + y * (-0.01647633 + y * 0.00392377)))))));
    let far = x > vec4f(3.75);
    return log(select(low, high, far)) + select(vec4f(0.0), x - 0.5 * log(max(x, vec4f(3.75))), far);
}

fn fur_glass(c: f32) -> f32 {
    let ct = sqrt(max(1.0 - max(1.0 - c * c, 0.0) / (FUR_ETA * FUR_ETA), 0.0));
    let a = (FUR_ETA * c - ct) / (FUR_ETA * c + ct);
    let b = (c - FUR_ETA * ct) / (c + FUR_ETA * ct);
    return 0.5 * (a * a + b * b);
}

fn fur_absorb(c: vec3f, bn: f32) -> vec3f {
    let b2 = bn * bn;
    let l = log(clamp(c, vec3f(0.002), vec3f(0.995))) / (5.969 - 0.215 * bn + 2.532 * b2 - 10.73 * b2 * bn + 5.574 * b2 * b2 + 0.245 * b2 * b2 * bn);
    return l * l;
}

fn fur_set(d: vec3f, color: vec3f, least: f32) {
    let f = fiber;
    let bm = clamp(f.feel.x * (1.0 - 0.45 * f.wet), least, 1.0);
    let bn = clamp(f.feel.y * (1.0 - 0.35 * f.wet), least, 1.0);
    let st = clamp(dot(-d, f.t), -0.9999, 0.9999);
    let w = norm_or(-d - f.t * st, perp(f.t));
    let z = cross(f.t, w);
    let h = clamp(-dot(f.off, z) / max(f.r, 1e-9), -0.98, 0.98);
    let ct = sqrt(1.0 - st * st);
    let sgt = clamp(h * ct / sqrt(FUR_ETA * FUR_ETA - st * st), -1.0, 1.0);
    let far = 2.0 * sqrt(1.0 - sgt * sgt) / sqrt(max(1.0 - st * st / (FUR_ETA * FUR_ETA), 1e-4));
    let through = exp(-fur_absorb(color, bn) * far);
    let fr = fur_glass(ct * sqrt(1.0 - h * h));
    fur.a[0] = vec3f(min(fr * f.feel.w * (1.0 + f.wet), 1.0));
    fur.a[1] = through * ((1.0 - fr) * (1.0 - fr));
    fur.a[2] = fur.a[1] * through * fr;
    fur.a[3] = fur.a[2] * through * fr / max(vec3f(1.0) - through * fr, vec3f(1e-3));
    let y = vec3f(0.2126, 0.7152, 0.0722);
    let q = vec4f(dot(fur.a[0], y), dot(fur.a[1], y), dot(fur.a[2], y), dot(fur.a[3], y)) + 1e-5;
    fur.q = q / (q.x + q.y + q.z + q.w);
    let vr = 0.726 * bm + 0.812 * bm * bm + 3.7 * pow(bm, 20.0);
    let sa = sin(radians(f.feel.z));
    fur.t = f.t;
    fur.w = w;
    fur.z = z;
    fur.v = vec4f(1.0, 0.25, 4.0, 4.0) * (vr * vr);
    fur.norm = -1.0 / fur.v - log(fur.v * (1.0 - exp(-2.0 / fur.v)));
    fur.s = 0.6266571 * (0.265 * bn + 1.194 * bn * bn + 5.372 * pow(bn, 22.0));
    fur.peak = 1.0 / (1.0 + exp(-PI / fur.s));
    let t1 = vec2f(sa, sqrt(1.0 - sa * sa));
    let t2 = vec2f(2.0 * t1.x * t1.y, t1.y * t1.y - t1.x * t1.x);
    let t4 = vec2f(2.0 * t2.x * t2.y, t2.y * t2.y - t2.x * t2.x);
    let ks = vec4f(-t2.x, t1.x, t4.x, 0.0);
    let kc = vec4f(t2.y, t1.y, t4.y, 1.0);
    fur.so = st * kc + ct * ks;
    fur.co = abs(ct * kc - st * ks);
    fur.bend = vec3f(0.0, 2.0, 4.0) * asin(sgt) - 2.0 * asin(h) + vec3f(0.0, PI, TAU);
    fur.lift = 2.0 * f.r;
}

fn fur_eval(l: vec3f) -> Eval {
    let si = clamp(dot(l, fur.t), -1.0, 1.0);
    let ci = sqrt(max(1.0 - si * si, 0.0));
    let x0 = atan2(dot(l, fur.z), dot(l, fur.w)) - fur.bend;
    let e = exp(-abs(x0 - TAU * floor((x0 + PI) / TAU)) / fur.s);
    let n = vec4f(e / (fur.s * (1.0 + e) * (1.0 + e) * (2.0 * fur.peak - 1.0)), 1.0 / TAU);
    let k = exp(fur_log_i0(ci * fur.co / fur.v) - si * fur.so / fur.v + fur.norm) * n;
    return Eval(fur.a[0] * k.x + fur.a[1] * k.y + fur.a[2] * k.z + fur.a[3] * k.w, dot(fur.q, k));
}

fn leave(lo: Lobes, p: vec3f, d: vec3f) -> vec3f {
    if lo.sr < 0.0 {
        return p + d * fur.lift;
    }
    return select(p, lo.back, lo.thin > 0.0 && dot(d, lo.ng) < 0.0);
}

fn one_lamp(lo: Lobes) -> u32 {
    if lo.sr > -2.0 || P.flags.z < 2u || P.flags.z > 32u {
        return 0xffffffffu;
    }
    return min(u32(rnd() * f32(P.flags.z)), P.flags.z - 1u);
}

fn fur_step(s: Surf, d: vec3f, tone: vec3f, env: f32, bounce: u32) -> FurStep {
    fur_set(d, tone, select(0.08, 0.55, bounce > 0u));
    var r: FurStep;
    r.n = norm_or(fur.w + fiber.off * (0.5 / max(fiber.r, 1e-9)), fur.w);
    var lo = lobes_diffuse(fur.w, vec3f(0.0));
    lo.sr = select(-1.0, -2.0, bounce > 0u);
    lo.thin = 0.5;
    lo.env = env;
    r.rgb = nee(s.p, lo, true);
    var u = rnd();
    let x = rnd();
    let y = rnd();
    let z = rnd();
    var p = 0u;
    while p < 3u && u >= fur.q[p] {
        u -= fur.q[p];
        p += 1u;
    }
    let v = fur.v[p];
    let c = 1.0 + v * log(max(x, 1e-5) + (1.0 - x) * exp(-2.0 / v));
    let si = clamp(-c * fur.so[p] + sqrt(max(1.0 - c * c, 0.0)) * cos(TAU * y) * fur.co[p], -1.0, 1.0);
    let ci = sqrt(max(1.0 - si * si, 0.0));
    var phi = TAU * z;
    if p < 3u {
        let k = fur.peak;
        let e = clamp(z * (2.0 * k - 1.0) + 1.0 - k, 1e-6, 1.0 - 1e-6);
        phi = fur.bend[p] + clamp(-fur.s * log(1.0 / e - 1.0), -PI, PI);
    }
    r.d = normalize(fur.t * si + fur.w * (ci * cos(phi)) + fur.z * (ci * sin(phi)));
    let e = fur_eval(r.d);
    r.ok = e.pm > 1e-8;
    r.w = e.fc / max(e.pm, 1e-8);
    r.pm = e.pm;
    r.o = s.p + r.d * fur.lift;
    return r;
}
