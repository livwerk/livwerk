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
