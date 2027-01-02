const FLOOR: bool = true;
fn shade_on(p: vec3f) -> f32 {
    let above = p + Y3 * (1e-4 * (1.0 + length(p)));
    var sky_dir = vec3f(0.0);
    if env_on() {
        for (var i = 0u; i < upto(24u); i++) {
            let s = env_sample(rnd(), rnd());
            if rnd() < s.y {
                sky_dir = s.xyz;
                break;
            }
        }
        if sky_dir.y <= 0.0 {
            return 0.0;
        }
    }
    var lit = vec3f(0.0);
    if !env_on() {
        lit = irradiance(above, Y3);
        sky_dir = cosine(Y3);
    }
    let hit = blocked(above, sky_dir, 1e9);
    if env_on() {
        return select(0.0, 1.0, hit);
    }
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
    let sky_all = sky_rad(sky_dir);
    let sky_lit = select(sky_all, vec3f(0.0), hit);
    let got = lit + sky_lit;
    let all = open + sky_all;
    return 1.0 - clamp((got.x + got.y + got.z) / max(all.x + all.y + all.z, 1e-6), 0.0, 1.0);
}
