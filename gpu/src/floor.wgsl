fn shade_on(p: vec3f) -> f32 {
    let above = p + Y3 * (1e-4 * (1.0 + length(p)));
    if env_on() {
        for (var i = 0u; i < 24u; i++) {
            let s = env_sample(rnd(), rnd());
            if rnd() < s.y {
                return select(0.0, 1.0, blocked(above, s.xyz, 1e9));
            }
        }
        return 0.0;
    }
    let lit = irradiance(above, Y3);
    var open = vec3f(0.0);
    for (var i = 0u; i < P.flags.z; i++) {
        let l = lamps[i];
        if l.a.w == 0.0 {
            open += l.e.xyz * max(l.a.y, 0.0);
        } else {
            let v = l.a.xyz - p;
            open += l.b.xyz * (max(v.y / length(v), 0.0) / max(dot(v, v), 1e-8));
        }
    }
    let sky_dir = cosine(Y3);
    let sky_all = sky_rad(sky_dir);
    let sky_lit = select(sky_all, vec3f(0.0), blocked(above, sky_dir, 1e9));
    let got = lit + sky_lit;
    let all = open + sky_all;
    return 1.0 - clamp((got.x + got.y + got.z) / max(all.x + all.y + all.z, 1e-6), 0.0, 1.0);
}
