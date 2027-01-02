const SKIN: u32 = 0u;
const FROTH: u32 = 1u;
const HAIR: u32 = 2u;
const UNDER: u32 = 3u;

struct Sample { rgb: vec3f, alpha: f32, albedo: vec3f, normal: vec3f, depth: f32, id: u32 }

fn shoot(sx0: f32, sy0: f32) -> Sample {
    let eye0 = eye_ray(sx0, sy0);
    var o = eye0.o;
    var d = eye0.d;
    let o0 = o;
    let d0 = d;
    var wet = false;
    var head = 0.0;
    var rim = 1.0;
    if SEA && abs(o.y - P.sea.x) < P.sea.w + 40.0 {
        if abs(o.y - P.sea.x) < P.sea.w {
            head = P.sea.z;
            o = o + d * head;
        }
        let port = head > 0.0 && P.grit.z > 0.0 && P.cam_fwd.w < 0.0;
        var eye = o;
        if port {
            eye = P.cam_pos.xyz + eye0.to * head;
        }
        wet = sea_under(eye);
        if port {
            let edge = sea_edge(eye);
            d = norm_or(d + Y3 * edge.x, d);
            rim = edge.y;
        }
    }
    let dived = wet;
    let misty = SEA && FOG && P.fog4.w > 0.5;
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
    var veil = 0u;
    var spare = 0u;
    var seek = false;
    var spread = false;
    loop {
        if bounce > P.dims.w + cross + spare {
            break;
        }
        let hit = closest(o, d, 1e-4, far, true);
        if SEA && wet {
            let most = clamp(4.5 / max(dot(P.murk.xyz, vec3f(0.3333)), 0.02), 14.0, 160.0);
            let len = min(select(most, hit.t, hit.found), most);
            rgb += thr * sea_glow(o, d, len);
            thr = thr * exp(-P.murk.xyz * len);
            if !hit.found || hit.t > most {
                if bounce == 0u {
                    out.alpha = 1.0;
                    out.albedo = vec3f(1.0);
                    out.normal = -d;
                    out.depth = most;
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
        if bounce > 0u && veil < 2u && (P.flags.w == 0u || pm > 0.0) {
            rgb += thr * balls_seen(o, d, select(far, hit.t, hit.found), pm);
        }
        if FLOOR && bounce == 0u {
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
            } else if seek && P.flags.y != 0u {
                let rise = dot(d, P.cam_up.xyz) / (max(dot(d, P.cam_fwd.xyz), 0.05) * P.cam_pos.w);
                rgb += thr * backdrop_at(d, clamp(0.5 - rise * 0.5, 0.0, 1.0));
            } else {
                rgb += thr * sky_seen(d, pm, gain, met, veil, shaded);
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
        let tone = thr;
        var job = SKIN;
        var lo: Lobes;
        var at = s.p;
        var n = s.n;
        var ng = s.ng;
        var kd = vec3f(0.0);
        var side = vec4f(0.0);
        var fine = 1.0;
        var lift = 0.0;
        var p_spec = 1.0;
        var ss = 0.0;
        var has_sheen = false;
        if SEA && m.w.x > 0.5 {
            let q = sea_hit(s, hit, d, first, bounce == 0u, m.w.y);
            if bounce == 0u {
                out = Sample(vec3f(0.0), 1.0, vec3f(q.albedo), q.n, hit.t + head, s.obj + 1u);
            }
            thr = thr * q.thr;
            o = q.o;
            d = q.d;
            pm = 0.0;
            wet = q.wet;
            veil = 0u;
            gain = 1.0;
            if !q.foam {
                bounce += 1u;
                cross = select(cross, cross + 1u, cross < 4u);
                continue;
            }
            shaded = q.wet;
            if q.wet {
                bounce += 1u;
                continue;
            }
            job = FROTH;
            lo = q.lo;
            at = q.o;
        } else if is_fur(hit.who) {
            lo = fur_lobes(d, base.xyz, m.g.w, bounce);
            job = HAIR;
            if bounce == 0u {
                out = Sample(vec3f(0.0), 1.0, base.xyz, fur_face(), hit.t + head, s.obj + 1u);
            } else if seek {
                out.albedo = out.albedo * base.xyz;
                seek = false;
            }
        } else {
            let front = dot(s.ng, d) < 0.0;
            ng = select(-s.ng, s.ng, front);
            n = facing(shading_normal(s), ng, d);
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
            let rough = select(r3.x, max(r3.x, BLUNT), spread);
            let metal = r3.y;
            let coat = r3.z;
            if bounce == 0u {
                out.alpha = 1.0;
                out.albedo = lerp3(albedo, vec3f(1.0), coat * schlick(0.04, min(abs(dot(s.n, d)), 1.0)));
            } else if seek && m.e.x < 0.5 {
                out.albedo = out.albedo * albedo;
                seek = false;
            }
            if bounce == 0u {
                out.normal = seen;
                out.depth = hit.t + head;
                out.id = s.obj + 1u;
            }
            if P.flags.w == 0u || pm <= 0.0 {
                rgb += thr * emit_at(s, base);
            }
            lift = 1e-4 * (1.0 + length(s.p));
            let cos_in = clamp(-dot(n, d), 0.0, 1.0);
            gain = m.g.w;
            let edge = (1.0 - m.e.y) / (1.0 + m.e.y);
            let glassy = front && coat <= 0.0 && m.e.x * (1.0 - metal) > 0.5 && !(wet && abs(m.e.y - SEA_N) < 0.02);
            if coat > 0.0 || glassy {
                let top = coat_normal(s, n, ng, d);
                let take = select(coat, m.e.x * (1.0 - metal), glassy) * schlick(select(0.04, edge * edge, glassy), clamp(-dot(top, d), 0.0, 1.0));
                let slick = max(select(m.b.z, min(rough, 0.5), glassy), 0.02);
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
                    veil = 0u;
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
                    if k < 0.0 || (!glassy && rnd() < schlick(edge * edge, c)) {
                        d = refl(d, hn);
                        o = s.p + ng * lift;
                        veil = 0u;
                    } else {
                        d = norm_or(d * eta + hn * (eta * c - sqrt(k)), vec3f(0.0));
                        o = s.p + ng * (-lift);
                        thr = thr * albedo;
                        inside = max(inside + select(-m.g.xyz, m.g.xyz, front), vec3f(0.0));
                        in_water = any3(inside);
                        veil = min(veil * 2u, 2u);
                        seek = seek || bounce == 0u;
                    }
                    pm = 0.0;
                    gain = m.g.w * m.h.x;
                    bounce += 1u;
                    if SEA && cross < 6u {
                        cross += 1u;
                    }
                    continue;
                }
            }
            let f0 = lerp3(vec3f(clamp(0.04 * m.d.w, 0.0, 1.0)), albedo, metal);
            fine = max(rough * rough, MIN_ALPHA);
            side = sided(s, n, fine);
            let es = spec_albedo(f0, sqrt(sqrt(fine * side.w)), cos_in);
            kd = albedo * (1.0 - metal) * (vec3f(1.0) - es);
            var se = es.x + es.y + es.z;
            var de = kd.x + kd.y + kd.z;
            let sheen = m.sheen.xyz;
            let sr = m.sheen.w;
            has_sheen = sheen_on(sheen);
            var ks = 1.0;
            if has_sheen {
                ks = sheen_scale(sheen, cos_in, sr);
                kd = kd * ks;
                se = se * ks;
                de = de * ks + (sheen.x + sheen.y + sheen.z) * sheen_albedo(cos_in, sr);
            }
            p_spec = 1.0;
            if se + de > 0.0 {
                p_spec = clamp(se / (se + de), 0.04, 1.0);
            }
            ss = clamp(m.e.z, 0.0, 1.0);
            at = s.p + ng * lift;
            lo = Lobes(n, ng, -d, max(cos_in, 1e-4), fine, f0, p_spec, kd * (1.0 - ss), (1.0 - p_spec) * (1.0 - ss), sheen, sr, ks, m.g.w, m.f.w, s.p + ng * (-lift), side, m.f.xyz);
        }
        var tint = tone;
        var lost = false;
        for (var turn = 0u; turn < upto(2u); turn++) {
            if SEA && wet {
                rgb += tint * sea_nee(at, lo);
            } else {
                rgb += tint * nee(at, lo, true);
            }
            if job == FROTH {
                d = cosine(lo.n);
                break;
            }
            if job == HAIR {
                d = fur_turn();
                o = s.p + d * lo.a;
                break;
            }
            if job == UNDER {
                d = cosine(lo.n);
                o = at;
                break;
            }
            gain = m.g.w;
            if rnd() < p_spec {
                let h = facet(n, side, fine, lo.v);
                d = refl(d, h);
                let sw = spec_weight(lo, h, d);
                lost = !sw.ok;
                o = at;
                gain = m.g.w * m.h.x;
                thr = thr * (sw.w * (1.0 / p_spec));
                break;
            }
            var diffuse = kd * (1.0 / max(1.0 - p_spec, 1e-3));
            if ss > 0.0 {
                if rnd() < ss {
                    let w = walk_under(s, ng, m.e.w, m.f.xyz);
                    lost = !w.ok;
                    if lost {
                        break;
                    }
                    thr = thr * (diffuse * w.k);
                    spread = true;
                    tint = thr;
                    lo = lobes_diffuse(w.n, vec3f(1.0));
                    lo.env = m.g.w;
                    at = w.p;
                    job = UNDER;
                    continue;
                }
            }
            spread = true;
            var back = false;
            if m.f.w > 0.0 {
                back = rnd() < m.f.w;
            }
            d = cosine(select(n, -n, back));
            if has_sheen && !back {
                let c = max(dot(n, d), 1e-6);
                let w = sheen_fcos(n, lo.v, d, lo.sr) * PI / (c * max(1.0 - p_spec, 1e-3) * max(1.0 - ss, 1e-3));
                diffuse += lo.sheen * w;
            }
            thr = thr * select(diffuse, diffuse * m.f.xyz, back);
            o = select(at, s.p + ng * (-lift), back);
            break;
        }
        if lost {
            break;
        }
        let e = lobes_eval(lo, d);
        pm = e.pm;
        in_water = false;
        inside = vec3f(0.0);
        bounce += 1u;
        if job == FROTH {
            continue;
        }
        shaded = wet;
        veil = select(1u, 0u, wet);
        if wet {
            pm = 0.0;
        }
        var keep = 1.0;
        if job == HAIR {
            thr = thr * (e.fc / max(e.pm, 1e-8));
            gain = m.g.w;
            spare = min(spare + 1u, FUR_SPARE);
            if e.pm <= 1e-8 {
                break;
            }
            keep = select(1.0, clamp(0.76 * max(max(thr.x, thr.y), thr.z), 0.05, 0.8), bounce > 2u);
        } else if bounce > 2u + cross {
            keep = clamp(max(max(thr.x, thr.y), thr.z), 0.05, 0.95);
        }
        if keep < 1.0 {
            if rnd() > keep {
                break;
            }
            thr = thr * (1.0 / keep);
        }
    }
    if FOG && P.fog4.w > 0.5 && !dived && (first >= 0.0 || P.flags.y != 0u) {
        rgb = fog_apply(o0, d0, first, first < 0.0, rgb);
    }
    if SEA && dived && first >= 0.0 {
        out.albedo = mix(vec3f(1.0), out.albedo, exp(-dot(P.murk.xyz, vec3f(0.3333)) * first));
    }
    rgb = rgb * rim;
    let peak = max(max(rgb.x, rgb.y), rgb.z);
    out.rgb = select(rgb, rgb * (32.0 / peak), peak > 32.0);
    return out;
}
