const SEA: bool = true;
const SEA_FAST: f32 = 8.0;
const SEA_N: f32 = 1.33;

struct Wet { vel: vec2f, foam: f32, wild: f32, lane: f32 }
struct Shaft { e: vec3f, dir: vec3f }

fn sea_two(x: f32) -> vec2f {
    let i = u32(max(x, 0.0) + 0.5);
    return vec2f(f32(i >> 12u), f32(i & 4095u)) / 4095.0;
}

fn sea_uneven(x: f32) -> vec2f {
    let i = u32(max(x, 0.0) + 0.5);
    return vec2f(f32(i >> 16u) / 255.0, f32(i & 65535u) / 65535.0);
}

fn sea_wet(t: u32, u: f32, v: f32) -> Wet {
    let w0 = 1.0 - u - v;
    let i = t * 3u;
    let a = sea_two(pos[i].w) * w0 + sea_two(pos[i + 1u].w) * u + sea_two(pos[i + 2u].w) * v;
    let b = sea_uneven(nrm[i].w) * w0 + sea_uneven(nrm[i + 1u].w) * u + sea_uneven(nrm[i + 2u].w) * v;
    let vel = (a * 2.0 - vec2f(1.0)) * SEA_FAST;
    return Wet(vel, b.x, min(0.12 + 0.34 * smoothstep(0.2, 2.4, length(vel)) + 0.75 * max(b.x, P.froth.x * 0.6), 1.0), (b.y - 0.5) * 24.0);
}

fn sea_turn(i: vec2i, t: f32) -> vec2f {
    let a = ihash(i.x, i.y, 71) * 6.2831853;
    let s = ihash(i.y, i.x, 29) * 2.0 - 1.0;
    let q = a + t * (0.6 + s);
    return vec2f(cos(q), sin(q));
}

fn sea_noise(p: vec2f, t: f32) -> vec3f {
    let c = floor(p);
    let i = vec2i(c);
    let f = p - c;
    let u = f * f * f * (f * (f * 6.0 - vec2f(15.0)) + vec2f(10.0));
    let du = 30.0 * f * f * (f * (f - vec2f(2.0)) + vec2f(1.0));
    let ga = sea_turn(i, t);
    let gb = sea_turn(i + vec2i(1, 0), t);
    let gc = sea_turn(i + vec2i(0, 1), t);
    let gd = sea_turn(i + vec2i(1, 1), t);
    let va = dot(ga, f);
    let vb = dot(gb, f - vec2f(1.0, 0.0));
    let vc = dot(gc, f - vec2f(0.0, 1.0));
    let vd = dot(gd, f - vec2f(1.0, 1.0));
    let k = va - vb - vc + vd;
    let g = ga + u.x * (gb - ga) + u.y * (gc - ga) + u.x * u.y * (ga - gb - gc + gd) + du * (u.yx * k + vec2f(vb, vc) - vec2f(va));
    return vec3f(va + u.x * (vb - va) + u.y * (vc - va) + u.x * u.y * k, g);
}

fn sea_cells(p: vec2f, t: f32) -> vec2f {
    let c = floor(p);
    let f = p - c;
    var a = 8.0;
    var b = 8.0;
    for (var k = 0u; k < upto(9u); k++) {
        let e = vec2i(vec2u(k % 3u, k / 3u)) - 1;
        let i = vec2i(c) + e;
        let h = vec2f(ihash(i.x, i.y, 5), ihash(i.x, i.y, 11));
        let o = vec2f(0.5) + 0.42 * sin(vec2f(t * 0.9) + 6.2831853 * h);
        let d = vec2f(e) + o - f;
        let q = dot(d, d);
        if q < a {
            b = a;
            a = q;
        } else if q < b {
            b = q;
        }
    }
    return vec2f(sqrt(a), sqrt(b));
}

struct Phase { q: vec2f, w: f32 }

fn sea_phase(p: vec2f, vel: vec2f, t: f32, k: u32, span: f32, carry: f32) -> Phase {
    let x = t / span + 0.5 * f32(k);
    let c = floor(x);
    let f = x - c;
    return Phase(p - vel * ((f - 0.5) * span * carry) + vec2f(c * 3.17 + f32(k) * 11.3, f32(k) * 5.9 - c * 2.31), 1.0 - abs(2.0 * f - 1.0));
}

fn sea_slope(p: vec2f, w: Wet, t: f32, gap: f32) -> vec3f {
    var out = vec3f(0.0);
    for (var k = 0u; k < upto(2u); k++) {
        let h = sea_phase(p, w.vel, t, k, mix(1.1, 0.45, P.grit.x), 0.8);
        if h.w <= 0.001 {
            continue;
        }
        var g = vec3f(0.0);
        var wave = 0.21 * P.sea.y;
        var steep = 0.15;
        for (var o = 0u; o < upto(select(5u, 8u, P.sea.y > 1.5)); o++) {
            let seen = smoothstep(1.2, 3.0, wave / max(gap, 1e-5));
            if seen <= 0.0 {
                break;
            }
            let n = sea_noise(h.q / wave + vec2f(f32(o) * 7.3, f32(o) * 3.1), t * (1.2 / sqrt(P.sea.y) + f32(o)));
            let sharp = 1.0 - 1.6 * abs(n.x);
            g += vec3f(sharp * seen * select(0.0, 0.55, o == 1u) + n.x * select(0.0, 0.9, o == 0u), n.yz * (steep * seen * select(1.0, sharp + 0.45, o < 3u)));
            wave *= 0.48;
            steep *= 0.92;
        }
        out += g * h.w;
    }
    let broken = 1.0 - 0.72 * P.grit.x * smoothstep(0.04, 0.35, w.foam);
    return vec3f(out.x, out.yz * ((0.32 + 0.85 * w.wild) * P.murk.w * broken));
}

fn sea_strand(q: vec2f) -> vec2f {
    if P.dome.w > 9.0 {
        return q;
    }
    let c = cos(P.dome.w);
    let s = sin(P.dome.w);
    return vec2f(q.x * c - q.y * s, (q.x * s + q.y * c) * P.froth.y);
}

fn sea_lace(p: vec2f, w: Wet, t: f32, crest: f32, gap: f32) -> vec2f {
    let fleck = smoothstep(0.42, 0.92, crest) * smoothstep(0.1, 0.55, w.wild) * 0.62;
    let foam = max(w.foam, fleck);
    let white = P.froth.x;
    if max(max(foam, white), w.wild) < 0.02 {
        return vec2f(0.0);
    }
    let slow = smoothstep(0.5, 0.9, P.froth.w);
    let grit = P.grit.x * smoothstep(0.02, 0.16, max(w.foam, white * 0.4 * slow));
    let grain = smoothstep(0.0011, 0.0042, gap);
    var dots = 0.0;
    let churn = t * mix(0.55, 0.3, slow);
    if grit > 0.0 {
        for (var k = 0u; k < upto(2u); k++) {
            let h = sea_phase(p, w.vel, t, k, 0.36 + 0.36 * slow, 0.9);
            if h.w <= 0.001 {
                continue;
            }
            let e = sea_cells(h.q / 0.019 + vec2f(5.1, 2.2), churn * 2.2);
            let g = sea_cells(h.q / 0.0088 + vec2f(0.4, 7.3), churn * 3.0);
            let s = sea_cells(h.q / 0.004 + vec2f(8.8, 1.7), churn * 3.6);
            let one = max(max(1.0 - smoothstep(0.1, 0.5, e.x), 0.92 * (1.0 - smoothstep(0.1, 0.5, g.x))), 0.8 * mix(1.0 - smoothstep(0.1, 0.5, s.x), 0.4, grain));
            dots += one * smoothstep(-0.5, 0.15, sea_noise(h.q * 13.0, churn * 1.6).x + 0.7 * sea_noise(h.q * 37.0 + vec2f(1.7, 6.3), churn * 2.4).x) * h.w;
        }
    }
    var sum = vec2f(0.0);
    for (var k = 0u; k < upto(2u); k++) {
        let h = sea_phase(p, w.vel, t, k, 1.5, 0.92);
        if h.w <= 0.001 {
            continue;
        }
        let bend = sea_noise(h.q * 9.0, t * 0.8);
        let heap = smoothstep(-0.22, 0.3, sea_noise(sea_strand(h.q) * 1.9 + vec2f(3.3, 8.1), t * 0.3).x + 0.7 * sea_noise(sea_strand(h.q) * 5.6 + vec2f(6.4, 0.7), t * 0.5).x + 0.5 * sea_noise(sea_strand(h.q) * 14.0 + vec2f(1.4, 2.7), t * 0.7).x + 0.25 * (crest - 0.4));
        let d = min(pow(max(foam, white * (0.25 + 0.75 * heap)), 0.9), 0.84 + 0.08 * min(white, 1.0)) * (1.0 - 0.12 * P.grit.x * smoothstep(0.02, 0.16, w.foam));
        let fine = sea_noise(h.q * 41.0 + vec2f(1.7, 6.3), t * 1.9);
        let q = sea_strand(h.q + bend.yz * 0.013 + fine.yz * 0.0022);
        let a = sea_cells(q / 0.03, t);
        let b = sea_cells(q / 0.0115 + vec2f(3.7, 9.1), t * 1.4);
        let c = sea_cells(q / 0.0052 + vec2f(1.9, 4.6), t * 1.8);
        var web = 0.42 * (1.0 - smoothstep(0.0, 0.36, a.y - a.x)) + 0.36 * (1.0 - smoothstep(0.0, 0.42, b.y - b.x)) + 0.22 * mix(1.0 - smoothstep(0.0, 0.5, c.y - c.x), 0.5, grain);
        let wide = clamp(0.5 + 0.8 * sea_noise(h.q * 3.3 + vec2f(5.0), t * 0.6).x + 0.45 * bend.x + 0.3 * fine.x, 0.0, 1.0);
        web = mix(web, dots, grit);
        let v = web * 0.6 + wide * 0.4;
        let lane = vec2f(w.lane + f32(k) * 7.3 + bend.x * 0.012, h.q.x * sin(P.dome.w) + h.q.y * cos(P.dome.w));
        let hair = 1.0 - abs(sea_noise(vec2f(lane.x * 34.0 + fine.x * 0.5, lane.y * 4.0), t * 0.4).x) * 8.0;
        let thick = sea_noise(vec2f(lane.x * 3.1, lane.y * 0.9) + vec2f(8.1, 3.3), t * 0.3).x + 0.6 * sea_noise(vec2f(lane.x * 9.0, lane.y * 2.3) + vec2f(1.1, 6.4), t * 0.4).x;
        let thread = clamp(hair, 0.0, 1.0) * smoothstep(0.1, 0.55, thick) * smoothstep(0.25, 0.9, length(w.vel)) * smoothstep(0.0015, 0.0065, gap) * select(0.0, 0.2 + 0.4 * web, P.dome.w < 9.0) * P.froth.z;
        sum += vec2f(max(smoothstep(1.02 - 0.09 * P.froth.w - d, 1.12 + 0.12 * P.froth.w - d, v), thread), smoothstep(0.25, 0.75, web)) * h.w;
    }
    return clamp(sum, vec2f(0.0), vec2f(1.0));
}

fn sea_pull(q: vec2f, t: f32) -> vec2f {
    let a = sea_noise(q / 0.36, t * 1.1).yz * (0.0125 / 0.36);
    let b = sea_noise(q / 0.17 + vec2f(9.2, 1.4), t * 1.7).yz * (0.0056 / 0.17);
    let c = sea_noise(q / 0.083 + vec2f(2.2, 7.4), t * 2.6).yz * (0.0019 / 0.083);
    return a + b + c;
}

fn sea_focus(p: vec2f, w: Wet, t: f32, depth: f32) -> f32 {
    let k = clamp(depth / P.sea.y, 0.0, 2.2) * 0.25 * (0.75 + 0.5 * w.wild);
    if k < 0.004 {
        return 1.0;
    }
    var sum = 0.0;
    for (var i = 0u; i < upto(2u); i++) {
        let h = sea_phase(p / P.sea.y, w.vel / P.sea.y, t / sqrt(P.sea.y), i, 1.7, 0.7);
        if h.w <= 0.001 {
            continue;
        }
        let e = 0.008;
        let g = sea_pull(h.q, t);
        let gx = (sea_pull(h.q + vec2f(e, 0.0), t) - g) / e;
        let gy = (sea_pull(h.q + vec2f(0.0, e), t) - g) / e;
        let j = (1.0 - k * gx.x) * (1.0 - k * gy.y) - k * k * gx.y * gy.x;
        sum += min(1.0 / (abs(j) + 0.09), 8.0) * h.w;
    }
    return mix(1.0, sum * 0.62, smoothstep(0.004, 0.05, k));
}

fn sea_sun(p: vec3f) -> Shaft {
    var n = 0u;
    while n < P.flags.z && lamps[n].a.w != 0.0 {
        n++;
    }
    if n >= P.flags.z {
        return Shaft(vec3f(0.0), Y3);
    }
    let l = lamps[n];
    let u = rnd();
    let phi = 2.0 * PI * rnd();
    let q = l.a.xyz + l.b.xyz * (sqrt(u) * cos(phi) * l.b.w) + l.c.xyz * (sqrt(u) * sin(phi) * l.c.w);
    let ql = length(q);
    let to = q / ql;
    if to.y <= 0.02 {
        return Shaft(vec3f(0.0), Y3);
    }
    let area = PI * l.b.w * l.c.w / (ql * ql * ql);
    let s = to.xz / SEA_N;
    let dir = vec3f(s.x, sqrt(1.0 - dot(s, s)), s.y);
    let h = closest(p, dir, 2e-4, 200.0, true);
    if !h.found || mats[tmeta[h.tri].x].w.x < 0.5 {
        return Shaft(vec3f(0.0), dir);
    }
    let top = p + dir * h.t;
    if blocked(top + Y3 * 2e-3, to, 1e9) {
        return Shaft(vec3f(0.0), dir);
    }
    let w = sea_wet(h.tri, h.u, h.v);
    let light = l.d.xyz * (profile(l.d.w, u) * area);
    return Shaft(light * exp(-P.murk.xyz * h.t) * (sea_focus(top.xz, w, P.fog3.z, h.t) * (1.0 - 0.75 * min(w.foam, 1.0)) * 0.97), dir);
}

fn sea_nee(p: vec3f, lo: Lobes) -> vec3f {
    let s = sea_sun(p);
    if !any3(s.e) {
        return vec3f(0.0);
    }
    return lobes_eval(lo, s.dir).fc * s.e;
}

fn sea_glow(o: vec3f, d: vec3f, far: f32) -> vec3f {
    let ext = P.murk.xyz;
    let k = max(dot(ext, vec3f(0.3333)), 1e-3);
    let a = 1.0 - exp(-k * far);
    let s = min(-log(max(1.0 - rnd() * a, 1e-6)) / k, far);
    let pdf = k * exp(-k * s) / max(a, 1e-6);
    let p = o + d * s;
    let depth = max(P.sea.x - p.y, 0.0);
    var light = P.dome.xyz * exp(-ext * (depth * P.grit.y)) * 0.9;
    let sun = sea_sun(p);
    let c = dot(d, sun.dir);
    let g = 0.55;
    light += sun.e * ((1.0 - g * g) / (12.566371 * pow(max(1.0 + g * g - 2.0 * g * c, 1e-3), 1.5)) * select(1.7, 4.0, P.sea.y > 1.5));
    return P.milk.xyz * exp(-ext * s) * light / pdf;
}

fn sea_gap(o: vec3f) -> f32 {
    for (var i = 0u; i < upto(2u); i++) {
        let k = f32(i) * 2.0 - 1.0;
        let a = closest(o, Y3 * -k, 1e-5, 0.06, true);
        if a.found && mats[tmeta[a.tri].x].w.x > 0.5 {
            return a.t * k;
        }
    }
    return 1.0;
}

fn sea_edge(o: vec3f) -> vec2f {
    let gap = sea_gap(o) / (P.grit.z * 0.001);
    if gap >= 0.0 && gap < 1.0 {
        let k = (1.0 - gap) * (1.0 - gap);
        return vec2f(0.9 * k, 1.0 + 1.2 * k);
    }
    return vec2f(0.0, select(1.0, mix(0.2, 1.0, -gap / 0.6), gap < 0.0 && gap > -0.6));
}

fn sea_under(o: vec3f) -> bool {
    if o.y > P.sea.x + P.sea.w {
        return false;
    }
    var q = o;
    for (var i = 0u; i < upto(6u); i++) {
        let h = closest(q, Y3, 1e-5, 200.0, true);
        if !h.found {
            return false;
        }
        if mats[tmeta[h.tri].x].w.x > 0.5 {
            return true;
        }
        q = q + Y3 * (h.t + 1e-4);
    }
    return false;
}
