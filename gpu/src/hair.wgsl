struct Q { strands: u32, segs: u32, clumps: u32, herds: u32, first: u32, tint: u32, seed: u32, stage: u32, length: f32, half: f32, taper: f32, fluff: f32, frizz: f32, curl: f32, clump: f32, wet: f32, skins: vec2u, lines: vec2u, k: f32 }
struct Root { tri: vec3u, long: f32, w: vec3f, clump: u32, guide: vec3u, herd: u32, pull: vec3f, spare: u32 }

@group(0) @binding(0) var<uniform> q: Q;
@group(0) @binding(1) var<storage, read> roots: array<Root>;
@group(0) @binding(2) var<storage, read> skin: array<vec4f>;
@group(0) @binding(3) var<storage, read> nrm: array<vec4f>;
@group(0) @binding(4) var<storage, read> reins: array<vec4f>;
@group(0) @binding(5) var<storage, read_write> lead: array<vec4f>;
@group(0) @binding(6) var<storage, read_write> pts: array<vec4f>;
@group(0) @binding(7) var<storage, read_write> tint: array<vec2u>;

const PI = 3.1415927;
const KNOTS = 7u;

struct Seat { x: vec3f, y: vec3f, z: vec3f, t: vec3f }

var<private> line: array<vec3f, 13>;
var<private> damp: f32;

fn hash3(x: i32, y: i32, z: i32, seed: u32) -> u32 {
    var h = (bitcast<u32>(x) * 0x8da6b343u) ^ (bitcast<u32>(y) * 0xd8163841u) ^ (bitcast<u32>(z) * 0xcb1ab31fu) ^ (seed * 0x9e3779b9u);
    h ^= h >> 16u;
    h *= 0x7feb352du;
    h ^= h >> 15u;
    h *= 0x846ca68bu;
    return h ^ (h >> 16u);
}

fn rnd(seed: u32, i: u32) -> f32 {
    return f32(hash3(i32(i), i32(i >> 16u), 7, seed) >> 8u) / 16777216.0;
}

fn norm_or(v: vec3f, d: vec3f) -> vec3f {
    let l = length(v);
    if l > 1e-20 {
        return v / l;
    }
    return d;
}

fn perp(n: vec3f) -> vec3f {
    let a = select(vec3f(1.0, 0.0, 0.0), vec3f(0.0, 1.0, 0.0), abs(n.y) < 0.9);
    return norm_or(cross(a, n), vec3f(0.0));
}

fn up(s: f32, e: f32) -> f32 {
    if s <= 0.0 {
        return 0.0;
    }
    return pow(s, e);
}

fn on(i: u32) -> vec4f {
    return mix(skin[q.skins.x + i], skin[q.skins.y + i], q.k);
}

fn up_at(i: u32) -> vec3f {
    return mix(nrm[q.skins.x + i].xyz, nrm[q.skins.y + i].xyz, q.k);
}

fn rein(i: u32) -> vec3f {
    return mix(reins[q.lines.x + i].xyz, reins[q.lines.y + i].xyz, q.k);
}

fn seat_of(r: Root) -> Seat {
    let p = on(r.tri.x) * r.w.x + on(r.tri.y) * r.w.y + on(r.tri.z) * r.w.z;
    damp = max(q.wet, clamp(p.w, 0.0, 1.0));
    let n = norm_or(up_at(r.tri.x) * r.w.x + up_at(r.tri.y) * r.w.y + up_at(r.tri.z) * r.w.z, vec3f(0.0, 1.0, 0.0));
    let e = on(r.tri.y).xyz - on(r.tri.x).xyz;
    let x = norm_or(e - n * dot(e, n), perp(n));
    return Seat(x, cross(n, x), n, p.xyz);
}

fn whole(r: Root, j: u32) -> vec3f {
    let at = f32(j) / f32(q.segs) * f32(KNOTS - 1u);
    let i = min(u32(at), KNOTS - 2u);
    let t = at - f32(i);
    let t2 = t * t;
    let t3 = t2 * t;
    let by = 0.5 * vec4f(2.0 * t2 - t3 - t, 2.0 - 5.0 * t2 + 3.0 * t3, t + 4.0 * t2 - 3.0 * t3, t3 - t2);
    let k = vec4u(max(i, 1u) - 1u, i, i + 1u, min(i + 2u, KNOTS - 1u));
    var s = vec3f(0.0);
    for (var g = 0u; g < 3u; g++) {
        let c = r.guide[g] * KNOTS;
        s += (rein(c + k.x) * by.x + rein(c + k.y) * by.y + rein(c + k.z) * by.z + rein(c + k.w) * by.w) * r.pull[g];
    }
    return s;
}

fn base(k: u32) {
    let r = roots[k];
    let seat = seat_of(r);
    let wet = damp;
    let dry = 1.0 - wet;
    let lock = vec3f(rnd(q.seed ^ 0xb7u, r.clump * 4u), rnd(q.seed ^ 0xb7u, r.clump * 4u + 1u), rnd(q.seed ^ 0xb7u, r.clump * 4u + 2u));
    let short = 1.0 + wet * (1.3 - 1.0 * lock.x);
    let far = q.length * r.long * short;
    let n = q.segs;
    let end = whole(r, n) * (r.long * short);
    let long = max(length(end), 1e-9);
    let t = end / long;
    let a = norm_or(seat.x - t * dot(seat.x, t), seat.y);
    let b = cross(t, a);
    var u: array<f32, 7>;
    for (var i = 0u; i < 7u; i++) {
        u[i] = rnd(q.seed ^ 0x3d1u, k * 8u + i);
    }
    let stray = select(1.0, 1.9, u[0] > 0.96);
    let turn = 2.0 * PI * u[1];
    let off = q.fluff * (1.0 - 0.9 * wet) * 0.75 * sqrt(u[2]) * stray;
    let way = 2.0 * PI * lock.y;
    let astray = 0.5 * wet * lock.z;
    let to = a * (off * cos(turn) + astray * cos(way)) + b * (off * sin(turn) + astray * sin(way));
    let fa = 2.0 * PI * u[3];
    let fb = 2.0 * PI * u[4];
    let fuzz = far * q.frizz * (0.3 + 0.7 * dry) * 0.09;
    let spin = 2.0 * PI * (rnd(q.seed ^ 0x7cu, r.clump) + 0.16 * (u[5] - 0.5));
    let ring = far * q.curl * 0.16;
    let turns = 2.0 * PI * (0.5 + 2.2 * q.curl) * (0.85 + 0.3 * u[6]);
    let fit = long / max(length(end + to * long), 1e-9);
    for (var j = 0u; j <= n; j++) {
        let s = f32(j) / f32(n);
        var p = (whole(r, j) * (r.long * short) + to * (long * s * (0.55 + 0.45 * s))) * (1.0 + (fit - 1.0) * s);
        if fuzz > 0.0 {
            let f = fuzz * sqrt(s);
            p += a * (f * (sin(7.5 * s + fa) - sin(fa) * (1.0 - s))) + b * (f * (sin(9.1 * s + fb) - sin(fb) * (1.0 - s)));
        }
        if ring > 0.0 {
            let f = ring * min(2.5 * s, 1.0);
            let x = turns * s + spin;
            p += a * (f * (cos(x) - cos(spin))) + b * (f * (sin(x) - sin(spin)));
        }
        let high = dot(p, seat.z);
        let least = far * (0.07 - 0.045 * wet) * s;
        if high < least {
            p += seat.z * (least - high);
        }
        line[j] = seat.t + p - seat.z * (0.015 * far * (1.0 - s));
    }
}

fn gather(start: u32, mine: f32, other: f32, dry: vec2f, wet: vec2f) {
    let n = q.segs;
    let ratio = clamp(mine / max(other, 1e-3), 0.2, 1.6);
    for (var j = 0u; j <= n; j++) {
        let s = f32(j) / f32(n);
        let at = min(s * ratio * f32(n), f32(n) * 1.4);
        let i = min(u32(at), n - 1u);
        let c = lead[start + i].xyz + (lead[start + i + 1u].xyz - lead[start + i].xyz) * (at - f32(i));
        line[j] += (c - line[j]) * max(dry.x * up(s, dry.y), wet.x * up(s, wet.y));
    }
}

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3u, @builtin(num_workgroups) many: vec3u) {
    let k = id.x + id.y * many.x * 64u;
    let n = q.segs + 1u;
    if q.stage == 0u {
        if k >= q.herds { return; }
        base(k);
        for (var j = 0u; j < n; j++) { lead[k * n + j] = vec4f(line[j], 0.0); }
        return;
    }
    if q.stage == 1u {
        if k >= q.clumps { return; }
        base(k);
        let h = roots[k].herd;
        gather(h * n, roots[k].long, roots[h].long, vec2f(0.25 * q.clump * (1.0 - damp), 1.3), vec2f(select(0.6, 0.95, rnd(q.seed ^ 0xd1u, k) > 0.3) * damp, 2.0 - 1.5 * damp));
        for (var j = 0u; j < n; j++) { lead[(q.herds + k) * n + j] = vec4f(line[j], 0.0); }
        return;
    }
    if k >= q.strands { return; }
    base(k);
    let c = roots[k].clump;
    let own = min(q.clump * (0.45 + 1.1 * rnd(q.seed ^ 0xa3u, c)), 0.97);
    let free = select(1.0, 0.15, rnd(q.seed ^ 0xa4u, k) > 0.95);
    gather((q.herds + c) * n, roots[k].long, roots[c].long, vec2f(own * free, 1.15), vec2f(0.88 * min(damp * 2.2, 1.0) * (free + (1.0 - free) * damp), 2.6 - 2.25 * damp));
    let slim = min(1.0, 1.4 / (roots[k].long * roots[k].long));
    for (var j = 0u; j < n; j++) {
        pts[q.first + k * n + j] = vec4f(line[j], q.half * slim * (1.0 - q.taper * (1.0 - 0.7 * damp) * up(f32(j) / f32(n - 1u), 1.6)));
    }
    let old = tint[q.tint + k];
    tint[q.tint + k] = vec2u(old.x, (old.y & 0xffffffu) | u32(damp * 255.0) << 24u);
}
