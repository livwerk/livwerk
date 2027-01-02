struct SeaStep { o: vec3f, d: vec3f, thr: vec3f, n: vec3f, albedo: f32, foam: bool, wet: bool, lo: Lobes }

fn sea_hit(s: Surf, hit: Hit, d: vec3f, first: f32, seen: bool, froth: f32) -> SeaStep {
    let w = sea_wet(hit.tri, hit.u, hit.v);
    let time = P.fog3.z + P.milk.w * rnd();
    let up = select(-s.ng, s.ng, s.ng.y >= 0.0);
    let above = dot(d, up) < 0.0;
    let gap = select(0.004, (first + 0.02) * P.cam_pos.w * 2.0 / f32(P.dims.y), seen) / max(abs(dot(d, up)), 0.12);
    let ripple = sea_slope(s.p.xz, w, time, gap);
    let slope = ripple.yz;
    let flat_n = select(s.n, -s.n, s.n.y < 0.0);
    let n = norm_or(flat_n - vec3f(slope.x, 0.0, slope.y), up);
    let coarse = P.sea.y * exp2(floor(max(log2(gap / (P.sea.y * 0.004)), 0.0) + rnd()) * f32(P.sea.y > 1.5));
    let lace = sea_lace(s.p.xz / coarse, w, time, ripple.x, gap / coarse);
    let cover = lace.x * froth * (1.0 - 0.22 * P.froth.w);
    let side = select(-1.0, 1.0, above);
    let lift = 1e-4 * (1.0 + length(s.p));
    var q: SeaStep;
    q.o = s.p;
    q.d = d;
    q.thr = vec3f(1.0);
    q.n = n * side;
    q.albedo = mix(0.12, 0.38 + 0.55 * lace.y, cover);
    if rnd() < cover {
        let bumpy = norm_or(n - vec3f(slope.x, 0.0, slope.y) * 1.6, up);
        let through = rnd() < mix(0.16, 0.34, P.froth.w);
        let white = mix(vec3f(0.8, 0.84, 0.85) * (0.42 + 0.5 * lace.y), vec3f(0.5, 0.66, 0.7) * (0.62 + 0.38 * lace.y), P.froth.w);
        q.lo = lobes_diffuse(bumpy, white);
        q.lo.ng = up;
        q.thr = white;
        q.foam = true;
        if above != through {
            q.o = s.p + up * lift;
        } else {
            q.d = -cosine(bumpy);
            q.o = s.p - up * lift;
            q.wet = true;
        }
        return q;
    }
    var f = n * side;
    let away = dot(f, d);
    if away > -0.02 {
        f = norm_or(f - d * (away + 0.03), up * side);
    }
    let eta = select(SEA_N, 1.0 / SEA_N, above);
    let c = clamp(-dot(f, d), 0.0, 1.0);
    let k = 1.0 - eta * eta * (1.0 - c * c);
    var mirror = k <= 0.0;
    if !mirror {
        let ct = sqrt(k);
        let rs = (eta * c - ct) / (eta * c + ct);
        let rq = (c - eta * ct) / (c + eta * ct);
        mirror = rnd() < 0.5 * (rs * rs + rq * rq);
    }
    if mirror {
        q.d = refl(d, f);
        let g = dot(q.d, up * side);
        if g < 0.01 {
            q.d = norm_or(q.d + up * (side * (0.02 - g)), up * side);
        }
        q.o = s.p + up * (side * lift);
        q.wet = !above;
    } else {
        q.d = norm_or(d * eta + f * (eta * c - sqrt(k)), -up * side);
        q.o = s.p - up * (side * lift);
        q.wet = above;
    }
    return q;
}
