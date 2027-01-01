struct Sample { rgb: vec3f, alpha: f32, albedo: vec3f, normal: vec3f, depth: f32, id: u32 }

fn shoot(sx0: f32, sy0: f32) -> Sample {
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
    if P.cam_up.w > 0.0 && P.cam_fwd.w < 0.0 {
        let focus = o + d * (P.lens.z / max(dot(d, P.cam_fwd.xyz), 1e-6));
        let a = 2.0 * PI * rnd();
        let rr = P.cam_up.w * sqrt(rnd());
        o = o + (P.cam_right.xyz * (rr * cos(a)) + P.cam_up.xyz * (rr * sin(a)));
        d = norm_or(focus - o, vec3f(0.0));
    }
    let o0 = o;
    let d0 = d;
    var wet = false;
    var head = 0.0;
    var rim = 1.0;
    if P.sea.y > 0.5 && abs(o.y - P.sea.x) < P.sea.w + 40.0 {
        if abs(o.y - P.sea.x) < P.sea.w {
            head = P.sea.z;
            o = o + d * head;
        }
        if head > 0.0 && P.grit.z > 0.0 && P.cam_fwd.w < 0.0 {
            let eye = P.cam_pos.xyz + norm_or(P.cam_fwd.xyz + (P.cam_right.xyz * (sx * P.cam_pos.w * aspect) + P.cam_up.xyz * (sy * P.cam_pos.w)), vec3f(0.0)) * head;
            wet = sea_under(eye);
            let edge = sea_edge(eye);
            d = norm_or(d + Y3 * edge.x, d);
            rim = edge.y;
        } else {
            wet = sea_under(o);
        }
    }
    let dived = wet;
    let misty = P.sea.y > 0.5 && P.fog4.w > 0.5;
    var shaded = false;
    var cross = 0u;
    let far = P.lens.w;
    var out = Sample(vec3f(0.0), 0.0, vec3f(0.0), vec3f(0.0), 0.0, 0u);
    var thr = vec3f(1.0);
    var rgb = vec3f(0.0);
    var pm = 0.0;
    var gain = 1.0;
    var bounce = 0u;
    var skips = 0u;
    var first = -1.0;
    var inside = vec3f(0.0);
    var in_water = false;
    var met = false;
    var spare = 0u;
    loop {
        if bounce > P.dims.w + cross + spare {
            break;
        }
        let hit = closest(o, d, 1e-4, far, true);
        if wet {
            let len = min(select(14.0, hit.t, hit.found), 14.0);
            rgb += thr * sea_glow(o, d, len);
            thr = thr * exp(-P.murk.xyz * len);
            if !hit.found || hit.t > 14.0 {
                if bounce == 0u {
                    out.alpha = 1.0;
                    out.albedo = vec3f(1.0);
                    out.normal = -d;
                    out.depth = 14.0;
                }
                break;
            }
        }
        if misty && !wet && bounce > 0u && pm <= 0.0 {
            let len = select(30.0, hit.t, hit.found);
            let k = exp(-fog_base_tau(o.y, len, d.y * len));
            rgb += thr * P.fog1.xyz * (1.0 - k);
            thr = thr * k;
        }
        if in_water && hit.found {
            thr = thr * exp(-inside * hit.t);
        }
        if bounce > 0u && (P.flags.w == 0u || pm > 0.0) {
            rgb += thr * balls_seen(o, d, select(far, hit.t, hit.found), pm);
        }
        if bounce == 0u && P.flags.x != 0u {
            let gy = P.env0.w;
            let t = select(-1.0, (gy - o.y) / d.y, d.y < -1e-6);
            if t > 0.0 && (!hit.found || t < hit.t) {
                let p = o + d * t;
                out.alpha = shade_on(p);
                out.depth = t;
                return out;
            }
        }
        if !hit.found {
            if bounce == 0u {
                out.alpha = 0.0;
                out.depth = far;
                if P.flags.y != 0u {
                    rgb += thr * backdrop_at(d, (1.0 - sy0) * 0.5);
                }
            } else {
                var wenv = 1.0;
                if env_on() && pm != 0.0 {
                    wenv = power(abs(pm), env_pdf(d));
                }
                if shaded {
                    rgb += thr * min(sky_rad(d) * gain, vec3f(4.0) + P.dome.xyz * 4.0);
                } else if !met || !env_on() {
                    rgb += thr * (sky_rad(d) * (gain * wenv) + select(lamps_seen(d, pm), vec3f(0.0), met));
                }
            }
            break;
        }
        let s = surf_at(hit.tri, hit.u, hit.v, hit.who);
        let m = mats[s.mat];
        let base = base_at(s);
        if bounce == 0u && first < 0.0 {
            first = hit.t + select(head, length(o - o0), skips > 0u);
            spot = vec2u(hit.tri, pack2x16unorm(vec2f(hit.u, hit.v)));
        }
        if m.w.x > 0.5 {
            let q = sea_hit(s, hit, d, first, bounce == 0u, m.w.y);
            if bounce == 0u {
                out = Sample(vec3f(0.0), 1.0, vec3f(q.albedo), q.n, hit.t + head, s.obj + 1u);
            }
            rgb += thr * q.rgb;
            thr = thr * q.thr;
            o = q.o;
            d = q.d;
            pm = q.pm;
            wet = q.wet;
            gain = 1.0;
            bounce += 1u;
            if q.foam {
                shaded = q.wet;
            } else if cross < 4u {
                cross += 1u;
            }
            continue;
        }
        if m.info.x == 2u {
            let x = rnd();
            if x > base.w && skips < 32u {
                o = s.p + d * (1e-4 * (1.0 + length(s.p)));
                skips += 1u;
                first = -1.0;
                continue;
            }
        }
        met = false;
        if is_fur(hit.who) {
            let f = fur_step(s, d, base.xyz, m.g.w, bounce);
            if bounce == 0u {
                out = Sample(rgb, 1.0, base.xyz, f.n, hit.t + head, s.obj + 1u);
            }
            rgb += thr * f.rgb;
            thr = thr * f.w;
            o = f.o;
            d = f.d;
            pm = f.pm;
            gain = m.g.w;
            in_water = false;
            bounce += 1u;
            spare = min(spare + 1u, FUR_SPARE);
            let keep = select(1.0, clamp(0.76 * max(max(thr.x, thr.y), thr.z), 0.05, 0.8), bounce > 2u);
            if !f.ok || (keep < 1.0 && rnd() > keep) {
                break;
            }
            thr = thr / keep;
            continue;
        }
        let front = dot(s.ng, d) < 0.0;
        var ng = select(-s.ng, s.ng, front);
        var n = facing(shading_normal(s), ng, d);
        let seen = n;
        if m.h.w > 0.0 {
            let q = fiber_normal(s, d, rnd() * 1.96 - 0.98);
            if dot(q, q) > 0.0 {
                ng = q;
                n = q;
            }
        }
        let albedo = base.xyz;
        let r3 = rmc(s);
        let rough = r3.x;
        let metal = r3.y;
        let coat = r3.z;
        if bounce == 0u {
            out.alpha = 1.0;
            out.albedo = lerp3(albedo, vec3f(1.0), coat * schlick(0.04, min(abs(dot(s.n, d)), 1.0)));
            out.normal = seen;
            out.depth = hit.t + head;
            out.id = s.obj + 1u;
        }
        if P.flags.w == 0u || pm <= 0.0 {
            rgb += thr * emit_at(s, base);
        }
        let lift = 1e-4 * (1.0 + length(s.p));
        let cos_in = clamp(-dot(n, d), 0.0, 1.0);
        gain = m.g.w;
        if coat > 0.0 {
            let top = coat_normal(s, n, ng, d);
            let take = coat * schlick(0.04, clamp(-dot(top, d), 0.0, 1.0));
            let slick = max(m.b.z, 0.02);
            let away = coat_away(top, d, slick);
            if !wet {
                rgb += thr * coat_nee(s.p + ng * lift, top, ng, -d, slick, m.g.w * m.h.x, away) * take;
            }
            if rnd() < take {
                if dot(away, ng) <= 0.0 {
                    break;
                }
                pm = select(-coat_pdf(top, -d, away, slick), 0.0, wet);
                met = !wet;
                d = away;
                o = s.p + ng * lift;
                gain = m.g.w * m.h.x;
                bounce += 1u;
                continue;
            }
        }
        if m.e.x > 0.0 {
            if rnd() < m.e.x * (1.0 - metal) {
                let ior = m.e.y;
                if wet && abs(ior - SEA_N) < 0.02 && cross < 6u {
                    o = s.p + d * (lift * 2.0);
                    cross += 1u;
                    bounce += 1u;
                    pm = 0.0;
                    continue;
                }
                let eta = select(ior, 1.0 / ior, front);
                let hn = ggx_normal(n, min(rough, 0.5));
                let c = clamp(-dot(hn, d), 0.0, 1.0);
                let k = 1.0 - eta * eta * (1.0 - c * c);
                let f0 = ((1.0 - ior) / (1.0 + ior)) * ((1.0 - ior) / (1.0 + ior));
                if k < 0.0 || rnd() < schlick(f0, c) {
                    d = refl(d, hn);
                    o = s.p + ng * lift;
                } else {
                    d = norm_or(d * eta + hn * (eta * c - sqrt(k)), vec3f(0.0));
                    o = s.p + ng * (-lift);
                    thr = thr * albedo;
                    in_water = front && any3(m.g.xyz);
                    inside = m.g.xyz;
                }
                pm = 0.0;
                gain = m.g.w * m.h.x;
                bounce += 1u;
                if P.sea.y > 0.5 && cross < 6u {
                    cross += 1u;
                }
                continue;
            }
        }
        let f0 = lerp3(vec3f(clamp(0.04 * m.d.w, 0.0, 1.0)), albedo, metal);
        let fine = max(rough * rough, MIN_ALPHA);
        let side = sided(s, n, fine);
        let es = spec_albedo(f0, sqrt(sqrt(fine * side.w)), cos_in);
        var kd = albedo * (1.0 - metal) * (vec3f(1.0) - es);
        var se = es.x + es.y + es.z;
        var de = kd.x + kd.y + kd.z;
        let sheen = m.sheen.xyz;
        let sr = m.sheen.w;
        let has_sheen = sheen_on(sheen);
        var ks = 1.0;
        if has_sheen {
            ks = sheen_scale(sheen, cos_in, sr);
            kd = kd * ks;
            se = se * ks;
            de = de * ks + (sheen.x + sheen.y + sheen.z) * sheen_albedo(cos_in, sr);
        }
        var p_spec = 1.0;
        if se + de > 0.0 {
            p_spec = clamp(se / (se + de), 0.04, 1.0);
        }
        let ss = clamp(m.e.z, 0.0, 1.0);
        let at = s.p + ng * lift;
        let lo = Lobes(n, ng, -d, max(cos_in, 1e-4), fine, f0, p_spec, kd * (1.0 - ss), (1.0 - p_spec) * (1.0 - ss), sheen, sr, ks, m.g.w, m.f.w, s.p + ng * (-lift), side, m.f.xyz);
        if wet {
            rgb += thr * sea_nee(at, lo);
        } else {
            rgb += thr * nee(at, lo, true);
        }
        in_water = false;
        if rnd() < p_spec {
            let h = facet(n, side, fine, lo.v);
            d = refl(d, h);
            let sw = spec_weight(lo, h, d);
            if !sw.ok {
                break;
            }
            o = at;
            pm = lobes_eval(lo, d).pm;
            gain = m.g.w * m.h.x;
            thr = thr * (sw.w * (1.0 / p_spec));
        } else {
            var diffuse = kd * (1.0 / max(1.0 - p_spec, 1e-3));
            var went_under = false;
            if ss > 0.0 {
                went_under = rnd() < ss;
            }
            if went_under {
                let w = walk_under(s, ng, m.e.w, m.f.xyz);
                if !w.ok {
                    break;
                }
                diffuse = diffuse * w.k;
                var out_lo = lobes_diffuse(w.n, vec3f(1.0));
                out_lo.env = m.g.w;
                if wet {
                    rgb += thr * (diffuse * sea_nee(w.p, out_lo));
                } else {
                    rgb += thr * (diffuse * nee(w.p, out_lo, true));
                }
                thr = thr * diffuse;
                d = cosine(w.n);
                o = w.p;
                pm = lobes_eval(out_lo, d).pm;
            } else {
                var back = false;
                if m.f.w > 0.0 {
                    back = rnd() < m.f.w;
                }
                d = cosine(select(n, -n, back));
                if has_sheen && !back {
                    let c = max(dot(n, d), 1e-6);
                    let w = sheen_fcos(n, lo.v, d, sr) * PI / (c * max(1.0 - p_spec, 1e-3) * max(1.0 - ss, 1e-3));
                    diffuse += sheen * w;
                }
                thr = thr * select(diffuse, diffuse * m.f.xyz, back);
                o = select(at, s.p + ng * (-lift), back);
                pm = lobes_eval(lo, d).pm;
            }
        }
        bounce += 1u;
        shaded = wet;
        if wet {
            pm = 0.0;
        }
        if bounce > 2u + cross {
            let keep = clamp(max(max(thr.x, thr.y), thr.z), 0.05, 0.95);
            if rnd() > keep {
                break;
            }
            thr = thr * (1.0 / keep);
        }
    }
    if P.fog4.w > 0.5 && !dived && (first >= 0.0 || P.flags.y != 0u) {
        rgb = fog_apply(o0, d0, first, first < 0.0, rgb);
    }
    if dived && first >= 0.0 {
        out.albedo = mix(vec3f(1.0), out.albedo, exp(-dot(P.murk.xyz, vec3f(0.3333)) * first));
    }
    rgb = rgb * rim;
    let peak = max(max(rgb.x, rgb.y), rgb.z);
    out.rgb = select(rgb, rgb * (32.0 / peak), peak > 32.0);
    return out;
}

@group(0) @binding(17) var<uniform> band: vec4u;

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
    let size = P.dims.xy;
    let gid = vec2u(id.x, id.y + band.x);
    if gid.x >= size.x || gid.y >= size.y || id.y >= band.y {
        return;
    }
    let at = vec2i(gid);
    let k = i32(P.misc.z);
    let seed = P.dims.z;
    rng_seed(U64(hash3(k, at.x, at.y, seed ^ 0x9e3779b9u), hash3(at.x, at.y, k, seed)));
    qmc_on = P.misc.w != 0u;
    qmc_key = hash3(at.x, at.y, 0x50b0, seed);
    qmc_index = u32(k);
    qmc_dim = 0u;
    let eye = (vec2f(gid) + vec2f(rnd(), rnd())) / vec2f(size) * 2.0 - 1.0;
    let s = shoot(eye.x, -eye.y);
    let i = gid.y * size.x + gid.x;
    if k == 0 {
        acc_rgb[i] = vec4f(s.rgb, s.alpha);
        acc_alb[i] = vec4f(s.albedo, 0.0);
        acc_nrm[i] = vec4f(s.normal, 1.0);
        acc_dep[i] = vec4u(bitcast<u32>(s.depth), s.id, spot);
    } else {
        acc_rgb[i] += vec4f(s.rgb, s.alpha);
        acc_alb[i] += vec4f(s.albedo, 0.0);
        acc_nrm[i] += vec4f(s.normal, select(0.0, 1.0, s.id == acc_dep[i].y));
    }
}
