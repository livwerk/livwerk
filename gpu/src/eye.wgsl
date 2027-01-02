struct Eye { o: vec3f, d: vec3f, to: vec3f }

fn eye_ray(sx0: f32, sy0: f32) -> Eye {
    let aspect = P.cam_right.w;
    let sx = sx0 - P.lens.x;
    let sy = sy0 - P.lens.y;
    var o = P.cam_pos.xyz;
    var d = vec3f(0.0);
    if P.cam_fwd.w >= 0.0 {
        let h = P.cam_fwd.w;
        o = P.cam_pos.xyz + (P.cam_right.xyz * (sx * h * aspect) + P.cam_up.xyz * (sy * h));
        d = P.cam_fwd.xyz;
    } else {
        let th = P.cam_pos.w;
        d = norm_or(P.cam_fwd.xyz + (P.cam_right.xyz * (sx * th * aspect) + P.cam_up.xyz * (sy * th)), vec3f(0.0));
    }
    let to = d;
    if P.cam_up.w > 0.0 && P.cam_fwd.w < 0.0 {
        let focus = o + d * (P.lens.z / max(dot(d, P.cam_fwd.xyz), 1e-6));
        let a = 2.0 * PI * rnd();
        let rr = P.cam_up.w * sqrt(rnd());
        o = o + (P.cam_right.xyz * (rr * cos(a)) + P.cam_up.xyz * (rr * sin(a)));
        d = norm_or(focus - o, vec3f(0.0));
    }
    return Eye(o, d, to);
}

fn sky_seen(d: vec3f, pm: f32, gain: f32, met: bool, veil: u32, shaded: bool) -> vec3f {
    let sky = sky_rad(d) * gain;
    if shaded {
        return min(sky, vec3f(4.0) + P.dome.xyz * 4.0);
    }
    if env_on() {
        if met || veil == 2u {
            return vec3f(0.0);
        }
        return sky * select(1.0, power(abs(pm), env_pdf(d)), pm != 0.0) + lamps_seen(d, pm);
    }
    return sky + select(lamps_seen(d, pm), vec3f(0.0), met || veil == 2u);
}
