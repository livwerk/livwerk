struct Ray { to: vec3f, far: f32, c: vec3f, pl: f32, own: bool }

const PICKS: u32 = 4u;

struct Some { at: array<u32, 4>, own: array<f32, 4> }

fn local_some(p: vec3f, lo: Lobes) -> Some {
    var s: Some;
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
                s.at[j] = i;
                s.own[j] = w;
            }
        }
    }
    for (var j = 0u; j < PICKS; j++) {
        s.own[j] = select(0.0, total / (s.own[j] * f32(PICKS)), s.own[j] > 0.0);
    }
    return s;
}

fn to_sun(l: Lamp) -> Ray {
    let u = rnd();
    let phi = 2.0 * PI * rnd();
    let rr = sqrt(u);
    let q = l.a.xyz + l.b.xyz * (rr * cos(phi) * l.b.w) + l.c.xyz * (rr * sin(phi) * l.c.w);
    let c = 1.0 / length(q);
    let pl = 1.0 / (PI * l.b.w * l.c.w * c * c * c);
    return Ray(q * c, 1e9, l.d.xyz * (profile(l.d.w, u) / pl), pl, true);
}

fn to_sky() -> Ray {
    let sp = env_sample(rnd(), rnd());
    if sp.w <= 0.0 {
        return Ray(Y3, 0.0, vec3f(0.0), 0.0, true);
    }
    return Ray(sp.xyz, 1e9, env_radiance(sp.xyz) / sp.w, sp.w, true);
}

fn to_ball(l: Lamp, p: vec3f) -> Ray {
    let v = l.a.xyz - p;
    let d2 = max(dot(v, v), 1e-12);
    let dc = sqrt(d2);
    let k = local_k(l.b.w, l.c.w, l.c.xyz, dc, v * (-1.0 / dc));
    if k <= 0.0 {
        return Ray(Y3, 0.0, vec3f(0.0), 0.0, true);
    }
    let r2 = l.d.x * l.d.x;
    let inside = d2 <= r2;
    let omc = select(one_minus_cos(r2 / d2), 1.0, inside);
    let to = in_cone_cos(v * (1.0 / dc), omc);
    let b = dot(to, v);
    let disc = sqrt(max(b * b - (d2 - r2), 0.0));
    let t = select(b - disc, b + disc, inside);
    return Ray(to, select(0.0, max(t - 1e-3, 1e-4), l.d.y != 0.0), l.b.xyz * (2.0 * omc / max(r2, 1e-12) * k), 1.0 / (2.0 * PI * omc), !inside);
}

fn nee(p: vec3f, lo: Lobes, mis: bool) -> vec3f {
    var sum = vec3f(0.0);
    let n = P.flags.z;
    let many = n > 32u;
    let only = one_lamp(lo);
    let last = select(n, n + PICKS, many);
    var some: Some;
    for (var j = 0u; j <= last; j++) {
        var t: Ray;
        var k = 1.0;
        if j == last {
            if !env_on() {
                break;
            }
            t = to_sky();
            k = lo.env;
        } else {
            var i = j;
            if j >= n {
                if j == n {
                    some = local_some(p, lo);
                }
                i = some.at[j - n];
                k = some.own[j - n];
                if k <= 0.0 {
                    continue;
                }
            } else if only < n {
                if j != only {
                    continue;
                }
                k = f32(n);
            }
            let l = lamps[i];
            if l.a.w == 0.0 {
                t = to_sun(l);
            } else if many && j < n {
                continue;
            } else {
                t = to_ball(l, p);
            }
        }
        if t.pl <= 0.0 {
            continue;
        }
        let e = lobes_eval(lo, t.to);
        if !any3(e.fc) {
            continue;
        }
        var lit = vec4f(1.0, 1.0, 1.0, 0.0);
        if t.far > 0.0 {
            lit = sheds(leave(lo, p, t.to), t.to, t.far);
        }
        let w = select(1.0, power(t.pl, e.pm), mis && t.own && lit.w == 0.0);
        sum += e.fc * lit.xyz * t.c * (w * k);
    }
    return sum;
}

fn irradiance(p: vec3f, n: vec3f) -> vec3f {
    return nee(p, lobes_diffuse(n, vec3f(PI)), false);
}

fn coat_nee(p: vec3f, n: vec3f, ng: vec3f, v: vec3f, rough: f32, gain: f32, out: vec3f) -> vec3f {
    var sum = vec3f(0.0);
    let last = P.flags.z + 1u;
    for (var j = 0u; j <= last; j++) {
        var to = out;
        var c = vec3f(0.0);
        if j == 0u {
            let pm = coat_pdf(n, v, out, rough);
            c = lamps_seen(out, -pm);
            if env_on() {
                c += sky_rad(out) * (gain * power(pm, env_pdf(out)));
            }
        } else {
            var t: Ray;
            var k = 1.0;
            if j == last {
                if !env_on() {
                    break;
                }
                t = to_sky();
                k = gain;
            } else {
                let l = lamps[j - 1u];
                if l.a.w != 0.0 {
                    continue;
                }
                t = to_sun(l);
            }
            let f = coat_pdf(n, v, t.to, rough);
            if t.pl <= 0.0 || f <= t.pl * 1e-4 {
                continue;
            }
            to = t.to;
            c = t.c * (f * k * power(t.pl, f));
        }
        if any3(c) && dot(to, ng) > 0.0 && !blocked(p, to, 1e9) {
            sum += c;
        }
    }
    return sum;
}
