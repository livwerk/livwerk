const MIN_ALPHA: f32 = 1e-3;

fn one_minus_cos(sin2: f32) -> f32 {
    let s = clamp(sin2, 0.0, 1.0);
    return s / (1.0 + sqrt(1.0 - s));
}

struct Lobes { n: vec3f, ng: vec3f, v: vec3f, nv: f32, a: f32, f0: vec3f, p_spec: f32, diff: vec3f, p_diff: f32, sheen: vec3f, sr: f32, ks: f32, env: f32, thin: f32, back: vec3f, side: vec4f, tone: vec3f }

fn lobes_diffuse(n: vec3f, diff: vec3f) -> Lobes {
    return Lobes(n, n, n, 1.0, 1.0, vec3f(0.0), 0.0, diff, 1.0, vec3f(0.0), 0.3, 1.0, 1.0, 0.0, vec3f(0.0), vec4f(0.0), vec3f(1.0));
}

fn wider(a: f32, aniso: f32) -> f32 {
    return a + (1.0 - a) * aniso * aniso;
}

fn sided(s: Surf, n: vec3f, a: f32) -> vec4f {
    let t = across(s, n);
    if any(t != vec3f(0.0)) {
        return vec4f(t, wider(a, min(mats[s.mat].x.x, 1.0)));
    }
    return vec4f(perp(n), a);
}

fn spread(lo: Lobes, h: vec3f) -> f32 {
    let nh = dot(lo.n, h);
    let x = dot(lo.side.xyz, h) / lo.side.w;
    let y = dot(cross(lo.n, lo.side.xyz), h) / lo.a;
    let t = x * x + y * y + nh * nh;
    return 1.0 / (PI * lo.side.w * lo.a * t * t);
}

fn seen_g1(lo: Lobes, d: vec3f, nd: f32) -> f32 {
    if nd <= 0.0 {
        return 0.0;
    }
    let x = dot(lo.side.xyz, d) * lo.side.w;
    let y = dot(cross(lo.n, lo.side.xyz), d) * lo.a;
    return 2.0 * nd / (nd + sqrt(x * x + y * y + nd * nd));
}

fn facet(n: vec3f, side: vec4f, a: f32, v: vec3f) -> vec3f {
    let along = cross(n, side.xyz);
    let w = normalize(vec3f(dot(side.xyz, v) * side.w, dot(along, v) * a, max(dot(n, v), 1e-4)));
    let flat = w.x * w.x + w.y * w.y;
    let t1 = select(vec3f(1.0, 0.0, 0.0), vec3f(-w.y, w.x, 0.0) / sqrt(max(flat, 1e-12)), flat > 1e-12);
    let k = sqrt(rnd());
    let phi = 2.0 * PI * rnd();
    let s = 0.5 * (1.0 + w.z);
    let x = k * cos(phi);
    let y = (1.0 - s) * sqrt(max(1.0 - x * x, 0.0)) + s * k * sin(phi);
    let m = t1 * x + cross(w, t1) * y + w * sqrt(max(1.0 - x * x - y * y, 0.0));
    return normalize(side.xyz * (side.w * m.x) + along * (a * m.y) + n * max(m.z, 1e-6));
}

fn ggx_g1(nx: f32, a: f32) -> f32 {
    if nx <= 0.0 {
        return 0.0;
    }
    let a2 = a * a;
    return 2.0 * nx / (nx + sqrt(a2 + (1.0 - a2) * nx * nx));
}

fn spec_albedo(f0: vec3f, rough: f32, nv: f32) -> vec3f {
    let r = vec4f(rough * -1.0 + 1.0, rough * -0.0275 + 0.0425, rough * -0.572 + 1.04, rough * 0.022 - 0.04);
    let a004 = min(r.x * r.x, exp(-9.28 * max(nv, 0.0) * 0.6931472)) * r.x + r.y;
    let a = -1.04 * a004 + r.z;
    let b = 1.04 * a004 + r.w;
    return clamp(f0 * a + vec3f(b), vec3f(0.0), vec3f(1.0));
}

fn schlick3(f0: vec3f, c: f32) -> vec3f {
    let k = clamp(1.0 - c, 0.0, 1.0);
    let k5 = k * k * k * k * k;
    return f0 + (vec3f(1.0) - f0) * k5;
}

struct Eval { fc: vec3f, pm: f32 }

struct FurStep { ok: bool, rgb: vec3f, n: vec3f, o: vec3f, d: vec3f, w: vec3f, pm: f32 }

fn lobes_spec(lo: Lobes, l: vec3f) -> Eval {
    let nl = dot(lo.n, l);
    if lo.p_spec <= 0.0 || nl <= 0.0 || dot(l, lo.ng) <= 0.0 {
        return Eval(vec3f(0.0), 0.0);
    }
    let h0 = lo.v + l;
    let hl = length(h0);
    if hl < 1e-6 {
        return Eval(vec3f(0.0), 0.0);
    }
    let h = h0 * (1.0 / hl);
    let nh = dot(lo.n, h);
    let vh = dot(lo.v, h);
    if nh <= 0.0 || vh <= 1e-6 {
        return Eval(vec3f(0.0), 0.0);
    }
    let d = spread(lo, h);
    let own = seen_g1(lo, lo.v, lo.nv);
    let pm = own * d / (4.0 * lo.nv);
    return Eval(schlick3(lo.f0, vh) * (pm * seen_g1(lo, l, nl) * lo.ks), pm);
}

struct SpecW { ok: bool, w: vec3f }

fn spec_weight(lo: Lobes, h: vec3f, l: vec3f) -> SpecW {
    let nl = dot(lo.n, l);
    let vh = dot(lo.v, h);
    if nl <= 0.0 || vh <= 0.0 || dot(l, lo.ng) <= 0.0 {
        return SpecW(false, vec3f(0.0));
    }
    return SpecW(true, schlick3(lo.f0, vh) * (seen_g1(lo, l, nl) * lo.ks));
}

fn lobes_eval(lo: Lobes, l: vec3f) -> Eval {
    if lo.sr < 0.0 {
        return fur_eval(l);
    }
    let s = lobes_spec(lo, l);
    let cl = dot(lo.n, l);
    let c = (1.0 - lo.thin) * max(cl, 0.0) + lo.thin * max(-cl, 0.0);
    var f = s.fc + select(lo.diff, lo.diff * lo.tone, cl < 0.0) * (c / PI);
    if sheen_on(lo.sheen) {
        f += lo.sheen * sheen_fcos(lo.n, lo.v, l, lo.sr);
    }
    return Eval(f, lo.p_spec * s.pm + lo.p_diff * c / PI);
}

fn power(a: f32, b: f32) -> f32 {
    let a2 = a * a;
    let b2 = b * b;
    if a2 + b2 <= 0.0 {
        return 1.0;
    }
    return a2 / (a2 + b2);
}

fn any3(c: vec3f) -> bool {
    return c.x > 0.0 || c.y > 0.0 || c.z > 0.0;
}

fn profile(focus: f32, r2: f32) -> f32 {
    return 1.0 + (2.0 * (1.0 - r2) - 1.0) * focus;
}

fn local_k(range: f32, cos_cone: f32, axis: vec3f, d: f32, away: vec3f) -> f32 {
    let x = clamp(d / range, 0.0, 1.0);
    let w = 1.0 - x * x * x * x;
    var k = w * w;
    if cos_cone == -1.25 {
        k *= max(dot(away, axis), 0.0);
    } else if cos_cone > -1.5 {
        k *= smoothstep(cos_cone, cos_cone + (1.0 - cos_cone) * 0.1 + 1e-4, dot(away, axis));
    }
    return k;
}

fn local_one(l: Lamp, p: vec3f, lo: Lobes, mis: bool) -> vec3f {
    let v = l.a.xyz - p;
    let d2 = max(dot(v, v), 1e-12);
    let dc = sqrt(d2);
    let k = local_k(l.b.w, l.c.w, l.c.xyz, dc, v * (-1.0 / dc));
    if k <= 0.0 {
        return vec3f(0.0);
    }
    let radius = l.d.x;
    let r2 = radius * radius;
    let inside = d2 <= r2;
    let omc = select(one_minus_cos(r2 / d2), 1.0, inside);
    let to = in_cone_cos(v * (1.0 / dc), omc);
    let e = lobes_eval(lo, to);
    if !any3(e.fc) {
        return vec3f(0.0);
    }
    let b = dot(to, v);
    let disc = max(b * b - (d2 - r2), 0.0);
    let t = select(b - sqrt(disc), b + sqrt(disc), inside);
    let org = leave(lo, p, to);
    if l.d.y != 0.0 && blocked(org, to, max(t - 1e-3, 1e-4)) {
        return vec3f(0.0);
    }
    let kk = 2.0 * omc / max(r2, 1e-12) * k;
    var w = 1.0;
    if mis && !inside {
        w = power(1.0 / (2.0 * PI * omc), e.pm);
    }
    return e.fc * l.b.xyz * (kk * w);
}

const PICKS: u32 = 4u;

fn local_some(p: vec3f, lo: Lobes, mis: bool) -> vec3f {
    var at = array<u32, 4>(0u, 0u, 0u, 0u);
    var own = array<f32, 4>(0.0, 0.0, 0.0, 0.0);
    var total = 0.0;
    var seed = ray_seed(p + lo.v, vec3f(rnd(), rnd(), lo.nv));
    for (var i = 0u; i < P.flags.z; i++) {
        let l = lamps[i];
        if l.a.w == 0.0 {
            continue;
        }
        let v = l.a.xyz - p;
        let d2 = max(dot(v, v), 1e-12);
        let dc = sqrt(d2);
        let k = local_k(l.b.w, l.c.w, l.c.xyz, dc, v * (-1.0 / dc));
        if k <= 0.0 {
            continue;
        }
        let c = dot(lo.n, v) / dc;
        let soft = min(l.d.x / dc, 1.0);
        let facing = max(c, 0.0) * (1.0 - lo.thin) + abs(c) * lo.thin;
        if lo.thin <= 0.0 && c < -soft {
            continue;
        }
        let w = (l.b.x + l.b.y + l.b.z) * k / max(d2, l.d.x * l.d.x) * (facing + 0.06 + 0.3 * soft);
        total += w;
        for (var j = 0u; j < PICKS; j++) {
            seed = seed * 0x2c1b3c6du + 0x9e3779b9u;
            if hash01(seed) * total < w {
                at[j] = i;
                own[j] = w;
            }
        }
    }
    var sum = vec3f(0.0);
    if total <= 0.0 {
        return sum;
    }
    for (var j = 0u; j < PICKS; j++) {
        if own[j] > 0.0 {
            sum += local_one(lamps[at[j]], p, lo, mis) * (total / (own[j] * f32(PICKS)));
        }
    }
    return sum;
}

fn nee(p: vec3f, lo: Lobes, mis: bool) -> vec3f {
    var sum = vec3f(0.0);
    let many = P.flags.z > 32u;
    let only = one_lamp(lo);
    for (var i = 0u; i < P.flags.z; i++) {
        if only < P.flags.z && i != only {
            continue;
        }
        let l = lamps[i];
        if l.a.w == 0.0 {
            let u = rnd();
            let phi = 2.0 * PI * rnd();
            let rr = sqrt(u);
            let q = l.a.xyz + l.b.xyz * (rr * cos(phi) * l.b.w) + l.c.xyz * (rr * sin(phi) * l.c.w);
            let ql = length(q);
            let d = q * (1.0 / ql);
            let c = 1.0 / ql;
            let pl = 1.0 / (PI * l.b.w * l.c.w * c * c * c);
            let e = lobes_eval(lo, d);
            let org = leave(lo, p, d);
            if any3(e.fc) && !blocked(org, d, 1e9) {
                var w = 1.0;
                if mis {
                    w = power(pl, e.pm);
                }
                sum += e.fc * l.d.xyz * (profile(l.d.w, u) * w / pl);
            }
        } else if many {
            continue;
        } else {
            sum += local_one(l, p, lo, mis);
        }
    }
    if many {
        sum += local_some(p, lo, mis);
    }
    sum = sum * select(1.0, f32(P.flags.z), only < P.flags.z);
    if env_on() {
        let sp = env_sample(rnd(), rnd());
        if sp.w > 0.0 {
            let to = sp.xyz;
            let e = lobes_eval(lo, to);
            let org = leave(lo, p, to);
            if any3(e.fc) && !blocked(org, to, 1e9) {
                var w = 1.0;
                if mis {
                    w = power(sp.w, e.pm);
                }
                sum += e.fc * env_radiance(to) * (lo.env * w / sp.w);
            }
        }
    }
    return sum;
}

fn irradiance(p: vec3f, n: vec3f) -> vec3f {
    return nee(p, lobes_diffuse(n, vec3f(PI)), false);
}

fn coat_pdf(n: vec3f, v: vec3f, l: vec3f, rough: f32) -> f32 {
    let nh = dot(n, normalize(v + l));
    let nv = max(dot(n, v), 1e-4);
    let a = max(rough * rough, MIN_ALPHA);
    let t = nh * nh * (a * a - 1.0) + 1.0;
    return select(0.0, ggx_g1(nv, a) * a * a / (PI * t * t * 4.0 * nv), nh > 0.0 && dot(n, l) > 0.0);
}

fn coat_away(n: vec3f, d: vec3f, rough: f32) -> vec3f {
    let a = max(rough * rough, MIN_ALPHA);
    return refl(d, facet(n, vec4f(perp(n), a), a, -d));
}

fn coat_nee(p: vec3f, n: vec3f, ng: vec3f, v: vec3f, rough: f32, gain: f32, out: vec3f) -> vec3f {
    var sum = vec3f(0.0);
    if dot(out, ng) > 0.0 {
        let pm = coat_pdf(n, v, out, rough);
        var got = lamps_seen(out, -pm);
        if env_on() {
            got += sky_rad(out) * (gain * power(pm, env_pdf(out)));
        }
        if any3(got) && !blocked(p, out, 1e9) {
            sum = got;
        }
    }
    for (var i = 0u; i < P.flags.z; i++) {
        let l = lamps[i];
        if l.a.w != 0.0 {
            continue;
        }
        let u = rnd();
        let phi = 2.0 * PI * rnd();
        let q = l.a.xyz + l.b.xyz * (sqrt(u) * cos(phi) * l.b.w) + l.c.xyz * (sqrt(u) * sin(phi) * l.c.w);
        let c = 1.0 / length(q);
        let pl = 1.0 / (PI * l.b.w * l.c.w * c * c * c);
        let f = coat_pdf(n, v, q * c, rough);
        if f > pl * 1e-4 && dot(q, ng) > 0.0 && !blocked(p, q * c, 1e9) {
            sum += l.d.xyz * (f * profile(l.d.w, u) * power(pl, f) / pl);
        }
    }
    if env_on() {
        let sp = env_sample(rnd(), rnd());
        let f = coat_pdf(n, v, sp.xyz, rough);
        if sp.w > 0.0 && f > sp.w * 1e-4 && dot(sp.xyz, ng) > 0.0 && !blocked(p, sp.xyz, 1e9) {
            sum += env_radiance(sp.xyz) * (f * gain * power(sp.w, f) / sp.w);
        }
    }
    return sum;
}

fn lamps_seen(d: vec3f, pm: f32) -> vec3f {
    var sum = vec3f(0.0);
    for (var i = 0u; i < P.flags.z; i++) {
        let l = lamps[i];
        if l.a.w != 0.0 {
            continue;
        }
        let c = dot(d, l.a.xyz);
        if c <= 1e-4 {
            continue;
        }
        let q = d * (1.0 / c);
        let u = dot(q, l.b.xyz) / l.b.w;
        let v = dot(q, l.c.xyz) / l.c.w;
        let r2 = u * u + v * v;
        if r2 > 1.0 {
            continue;
        }
        let pl = 1.0 / (PI * l.b.w * l.c.w * c * c * c);
        sum += l.d.xyz * (profile(l.d.w, r2) * select(power(abs(pm), pl), 1.0, pm == 0.0));
    }
    return sum;
}

fn balls_seen(o: vec3f, d: vec3f, t_max: f32, pm: f32) -> vec3f {
    var sum = vec3f(0.0);
    for (var i = 0u; i < P.flags.z; i++) {
        let l = lamps[i];
        if l.a.w == 0.0 {
            continue;
        }
        let oc = l.a.xyz - o;
        let d2 = dot(oc, oc);
        let r2 = l.d.x * l.d.x;
        let b = dot(d, oc);
        if d2 <= r2 || b <= 0.0 {
            continue;
        }
        let disc = b * b - (d2 - r2);
        if disc < 0.0 || b - sqrt(disc) >= t_max {
            continue;
        }
        let dc = sqrt(d2);
        let k = local_k(l.b.w, l.c.w, l.c.xyz, dc, oc * (-1.0 / dc));
        let pl = 1.0 / max(2.0 * PI * one_minus_cos(r2 / d2), 1e-12);
        var w = 1.0;
        if pm > 0.0 {
            w = power(pm, pl);
        }
        sum += l.b.xyz * (k * w / (PI * r2));
    }
    return sum;
}
