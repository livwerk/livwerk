struct Params {
    cam_pos: vec4f,
    cam_fwd: vec4f,
    cam_right: vec4f,
    cam_up: vec4f,
    lens: vec4f,
    env0: vec4f,
    env1: vec4f,
    env2: vec4f,
    bg0: vec4f,
    bg1: vec4f,
    dims: vec4u,
    flags: vec4u,
    misc: vec4u,
    envi: vec4u,
    envf: vec4f,
    fog0: vec4f,
    fog1: vec4f,
    fog2: vec4f,
    fog3: vec4f,
    fog4: vec4f,
    key: vec4f,
    sea: vec4f,
    murk: vec4f,
    milk: vec4f,
    dome: vec4f,
    froth: vec4f,
    grit: vec4f,
    starts: vec4u,
}

struct Mat {
    base: vec4f,
    tex: vec4i,
    info: vec4u,
    a: vec4f,
    b: vec4f,
    sheen: vec4f,
    c: vec4f,
    d: vec4f,
    e: vec4f,
    f: vec4f,
    g: vec4f,
    h: vec4f,
    w: vec4f,
    x: vec4f,
}

struct Pat { a: vec4f, b: vec4f, c: vec4f }

struct Inst { x: vec4f, y: vec4f, z: vec4f, ix: vec4f, iy: vec4f, iz: vec4f, d: vec4u }

struct Lamp { a: vec4f, b: vec4f, c: vec4f, d: vec4f, e: vec4f }

@group(0) @binding(0) var tlas: acceleration_structure;
@group(0) @binding(1) var<uniform> P: Params;
@group(0) @binding(2) var<storage, read> pos: array<vec4f>;
@group(0) @binding(3) var<storage, read> nrm: array<vec4f>;
@group(0) @binding(4) var<storage, read> uvs: array<vec2f>;
@group(0) @binding(5) var<storage, read> cols: array<u32>;
@group(0) @binding(6) var<storage, read> tmeta: array<vec2u>;
@group(0) @binding(7) var<storage, read> mats: array<Mat>;
@group(0) @binding(8) var<storage, read> pats: array<Pat>;
@group(0) @binding(9) var<storage, read> texinfo: array<vec4u>;
@group(0) @binding(10) var<storage, read> texels: array<u32>;
@group(0) @binding(11) var<storage, read> lut: array<f32>;
@group(0) @binding(12) var<storage, read> lamps: array<Lamp>;
@group(0) @binding(22) var<storage, read> insts: array<Inst>;

fn upto(n: u32) -> u32 {
    return n + P.misc.y;
}

const X3 = vec3f(1.0, 0.0, 0.0);
const Y3 = vec3f(0.0, 1.0, 0.0);
const PI = 3.1415927;

fn norm_or(v: vec3f, d: vec3f) -> vec3f {
    let l = length(v);
    if l > 1e-20 {
        return v * (1.0 / l);
    }
    return d;
}

fn lerp3(a: vec3f, b: vec3f, t: f32) -> vec3f {
    return a + (b - a) * t;
}

struct Surf { p: vec3f, ng: vec3f, n: vec3f, uv: vec2f, col: vec4f, mat: u32, obj: u32, tri: u32, who: u32 }

fn tri_p(t: u32, k: u32) -> vec3f {
    return pos[t * 3u + k].xyz;
}

fn tri_w(t: u32, k: u32, who: u32) -> vec3f {
    let p = tri_p(t, k);
    if who == 0u {
        return p;
    }
    let i = insts[who - 1u];
    let q = vec4f(p, 1.0);
    return vec3f(dot(i.x, q), dot(i.y, q), dot(i.z, q));
}

fn unpack8(c: u32) -> vec4f {
    return vec4f(f32(c & 255u), f32((c >> 8u) & 255u), f32((c >> 16u) & 255u), f32(c >> 24u));
}

fn surf_at(t: u32, u: f32, v: f32, who: u32) -> Surf {
    if is_fur(who) {
        return fur_surf(t, u, v, who);
    }
    let w0 = 1.0 - u - v;
    let p0 = tri_w(t, 0u, who);
    let p1 = tri_w(t, 1u, who);
    let p2 = tri_w(t, 2u, who);
    let ng = norm_or(cross(p1 - p0, p2 - p0), Y3);
    let uv = uvs[t * 3u] * w0 + uvs[t * 3u + 1u] * u + uvs[t * 3u + 2u] * v;
    let col = (unpack8(cols[t * 3u]) * w0 + unpack8(cols[t * 3u + 1u]) * u + unpack8(cols[t * 3u + 2u]) * v) / 255.0;
    let raw = nrm[t * 3u].xyz * w0 + nrm[t * 3u + 1u].xyz * u + nrm[t * 3u + 2u].xyz * v;
    let m = tmeta[t];
    if who != 0u {
        let i = insts[who - 1u];
        return Surf(p0 * w0 + p1 * u + p2 * v, ng, norm_or(i.ix.xyz * raw.x + i.iy.xyz * raw.y + i.iz.xyz * raw.z, ng), uv, col, m.x + i.d.z, i.d.w, t, who);
    }
    return Surf(p0 * w0 + p1 * u + p2 * v, ng, norm_or(raw, ng), uv, col, m.x, m.y, t, 0u);
}

fn wrapi(v: f32, n: u32) -> u32 {
    let m = i32(n);
    return u32(((i32(v) % m) + m) % m);
}

fn texel(info: vec4u, x: u32, y: u32) -> vec4f {
    let c = unpack8(texels[info.x + min(y, info.z - 1u) * info.y + min(x, info.y - 1u)]);
    if info.w != 0u {
        return vec4f(lut[u32(c.x)], lut[u32(c.y)], lut[u32(c.z)], c.w / 255.0);
    }
    return c / 255.0;
}

fn tex_sample(ti: i32, uv: vec2f) -> vec4f {
    let info = texinfo[ti];
    let fx = uv.x * f32(info.y) - 0.5;
    let fy = uv.y * f32(info.z) - 0.5;
    let x0 = floor(fx);
    let y0 = floor(fy);
    let tx = fx - x0;
    let ty = fy - y0;
    let xa = wrapi(x0, info.y);
    let xb = wrapi(x0 + 1.0, info.y);
    let ya = wrapi(y0, info.z);
    let yb = wrapi(y0 + 1.0, info.z);
    let a = texel(info, xa, ya);
    let b = texel(info, xb, ya);
    let c = texel(info, xa, yb);
    let d = texel(info, xb, yb);
    return (a * (1.0 - tx) + b * tx) * (1.0 - ty) + (c * (1.0 - tx) + d * tx) * ty;
}

fn tex_or_one(ti: i32, uv: vec2f) -> vec4f {
    if ti < 0 {
        return vec4f(1.0);
    }
    return tex_sample(ti, uv);
}

fn layer_k(m: Mat, i: u32, s: Surf) -> f32 {
    let pt = pats[u32(m.h.y) + i];
    return pat_mask(u32(pt.c.z), pt.b.x, u32(pt.c.w), pt.b.z, pt.b.w, s.p, s.n) * pt.a.w;
}

fn wet_at(s: Surf) -> f32 {
    let k = vec3f(nrm[s.tri * 3u].w, nrm[s.tri * 3u + 1u].w, nrm[s.tri * 3u + 2u].w);
    if s.who != 0u || k.x + k.y + k.z <= 0.0 || mats[s.mat].w.x > 0.5 {
        return 0.0;
    }
    let a = tri_p(s.tri, 0u);
    let e = tri_p(s.tri, 1u) - a;
    let f = tri_p(s.tri, 2u) - a;
    let n = cross(e, f);
    let q = max(dot(n, n), 1e-30);
    let u = dot(cross(s.p - a, f), n) / q;
    let v = dot(cross(e, s.p - a), n) / q;
    return clamp(k.x * (1.0 - u - v) + k.y * u + k.z * v, 0.0, 1.0);
}

fn base_at(s: Surf) -> vec4f {
    let m = mats[s.mat];
    var c = tex_or_one(m.tex.x, s.uv) * m.base * s.col * vec4f(m.c.xyz, 1.0);
    for (var i = 0u; i < m.info.y; i++) {
        let k = layer_k(m, i, s);
        c = vec4f(c.xyz + (pats[u32(m.h.y) + i].a.xyz - c.xyz) * k, c.w);
    }
    let wet = wet_at(s);
    if wet > 0.0 && rmc(s).y < 0.5 {
        c = vec4f(pow(max(c.xyz, vec3f(0.0)), vec3f(1.0 + 0.45 * wet)) * (1.0 - 0.38 * wet), c.w);
    }
    return c;
}

fn emit_at(s: Surf, base: vec4f) -> vec3f {
    let m = mats[s.mat];
    var e = vec3f(0.0);
    if any(m.d.xyz > vec3f(0.0)) {
        e = m.d.xyz * tex_or_one(m.tex.w, s.uv).xyz;
    } else if m.c.w > 0.0 {
        e = base.xyz * m.c.w;
    }
    for (var i = 0u; i < m.info.y; i++) {
        let pt = pats[u32(m.h.y) + i];
        if pt.b.y > 0.0 {
            e += pt.a.xyz * (pat_mask(u32(pt.c.z), pt.b.x, u32(pt.c.w), pt.b.z, pt.b.w, s.p, s.n) * pt.b.y);
        }
    }
    return e;
}

fn rmc(s: Surf) -> vec3f {
    let m = mats[s.mat];
    var r = m.a.y;
    var mt = m.a.w;
    var coat = m.b.y;
    if m.tex.z >= 0 {
        let t = tex_sample(m.tex.z, s.uv);
        r = r + (t.x - r) * m.a.z;
        mt = mt * t.w;
        coat = coat * (1.0 + (t.y - 1.0) * m.b.w);
    }
    for (var i = 0u; i < m.info.y; i++) {
        let pt = pats[u32(m.h.y) + i];
        let k = layer_k(m, i, s);
        if pt.c.x >= 0.0 {
            r += (pt.c.x - r) * k;
        }
        if pt.c.y >= 0.0 {
            mt += (pt.c.y - mt) * k;
        }
    }
    let wet = wet_at(s);
    if wet > 0.0 {
        r = r + (min(r, 0.22) - r) * wet * 0.75;
        coat = max(coat, wet * 0.85);
    }
    return vec3f(clamp(r, 0.02, 1.0), clamp(mt, 0.0, 1.0), clamp(coat, 0.0, 1.0));
}

fn fiber_normal(s: Surf, d: vec3f, h: f32) -> vec3f {
    let p0 = tri_w(s.tri, 0u, s.who);
    let dp1 = tri_w(s.tri, 1u, s.who) - p0;
    let dp2 = tri_w(s.tri, 2u, s.who) - p0;
    let uv0 = uvs[s.tri * 3u];
    let a = uvs[s.tri * 3u + 1u] - uv0;
    let b = uvs[s.tri * 3u + 2u] - uv0;
    let det = a.x * b.y - b.x * a.y;
    if abs(det) < 1e-20 {
        return vec3f(0.0);
    }
    var t = dp2 * (a.x / det) - dp1 * (b.x / det);
    t = t + s.n * (-dot(t, s.n));
    if length(t) < 1e-20 {
        return vec3f(0.0);
    }
    t = normalize(t);
    let w = -d + t * dot(d, t);
    let l = length(w);
    if l < 1e-4 {
        return vec3f(0.0);
    }
    let q = w / l;
    return normalize(q * sqrt(max(1.0 - h * h, 0.0)) + cross(t, q) * h);
}

fn shading_normal(s: Surf) -> vec3f {
    let m = mats[s.mat];
    if m.tex.y < 0 || P.misc.x == 0u || m.b.x == 0.0 {
        return s.n;
    }
    let tx = tex_sample(m.tex.y, s.uv);
    let p0 = tri_w(s.tri, 0u, s.who);
    let dp1 = tri_w(s.tri, 1u, s.who) - p0;
    let dp2 = tri_w(s.tri, 2u, s.who) - p0;
    let uv0 = uvs[s.tri * 3u];
    let a = uvs[s.tri * 3u + 1u] - uv0;
    let b = uvs[s.tri * 3u + 2u] - uv0;
    let n = s.n;
    let det = a.x * b.y - b.x * a.y;
    if abs(det) < 1e-20 {
        return n;
    }
    var t = dp1 * (b.y / det) - dp2 * (a.y / det);
    var bv = dp2 * (a.x / det) - dp1 * (b.x / det);
    t = t + n * (-dot(t, n));
    bv = bv + n * (-dot(bv, n));
    if length(t) < 1e-20 || length(bv) < 1e-20 {
        return n;
    }
    t = norm_or(t, n);
    bv = norm_or(bv, n);
    let o = t * (tx.x * 2.0 - 1.0) - bv * (tx.y * 2.0 - 1.0);
    let z = sqrt(max(1.0 - dot(o, o), 0.0));
    return norm_or(n * z + o * m.b.x, n);
}

fn facing(n: vec3f, ng: vec3f, d: vec3f) -> vec3f {
    let m = select(n, -n, dot(n, ng) < 0.0);
    let over = dot(m, d) + 0.01;
    return select(m, norm_or(m - d * over, ng), over > 0.0);
}

fn coat_normal(s: Surf, n: vec3f, ng: vec3f, d: vec3f) -> vec3f {
    let k = mats[s.mat].x.z;
    if k <= 0.0 {
        return n;
    }
    return norm_or(lerp3(n, facing(s.n, ng, d), min(k, 1.0)), n);
}

fn across(s: Surf, n: vec3f) -> vec3f {
    let m = mats[s.mat];
    if m.x.x <= 0.0 {
        return vec3f(0.0);
    }
    let p0 = tri_w(s.tri, 0u, s.who);
    let dp1 = tri_w(s.tri, 1u, s.who) - p0;
    let dp2 = tri_w(s.tri, 2u, s.who) - p0;
    let uv0 = uvs[s.tri * 3u];
    let a = uvs[s.tri * 3u + 1u] - uv0;
    let b = uvs[s.tri * 3u + 2u] - uv0;
    let det = a.x * b.y - b.x * a.y;
    if abs(det) < 1e-20 {
        return vec3f(0.0);
    }
    var t = dp1 * (b.y / det) - dp2 * (a.y / det);
    var bv = dp2 * (a.x / det) - dp1 * (b.x / det);
    t = norm_or(t + n * (-dot(t, n)), vec3f(0.0));
    bv = norm_or(bv + n * (-dot(bv, n)), vec3f(0.0));
    var turn = m.x.y;
    if m.tex.z >= 0 && m.x.w > 0.5 {
        turn += acos(clamp(tex_sample(m.tex.z, s.uv).y * 2.0 - 1.0, -1.0, 1.0));
    }
    let side = t * cos(turn) + bv * sin(turn);
    return norm_or(side + n * (-dot(side, n)), vec3f(0.0));
}

fn accept(t: u32, who: u32, u: f32, v: f32, kind: u32, seed: u32) -> bool {
    var own = tmeta[t].x;
    if who != 0u {
        own += insts[who - 1u].d.z;
    }
    let m = mats[own];
    let glows = m.c.w > 0.0 || any(m.d.xyz > vec3f(0.0));
    if m.info.z != 0u || (kind != 0u && m.info.w != 1u) || (kind == 0u && m.info.w == 0u && !glows) {
        return false;
    }
    if m.info.x == 0u || (m.info.x == 2u && kind != 1u) {
        return true;
    }
    let w0 = 1.0 - u - v;
    let uv = uvs[t * 3u] * w0 + uvs[t * 3u + 1u] * u + uvs[t * 3u + 2u] * v;
    var al = m.base.w;
    if m.tex.x >= 0 {
        al = tex_sample(m.tex.x, uv).w * m.base.w;
    }
    if m.info.x == 2u {
        let a = al * m.h.z;
        return a >= 1.0 || (a > 0.0 && hash01(seed ^ ((t + who * 7919u) * 0x9e3779b9u)) < a);
    }
    return al >= m.a.x;
}
