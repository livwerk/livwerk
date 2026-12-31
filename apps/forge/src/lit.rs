use crate::cam::Cam;
use crate::scene::RScene;
use crate::stage::Alpha;
use crate::tnoise::sm;
use engine_core_base::fm;
use engine_core_mesh::v::*;
use engine_core_trace::scene::Surf;


struct Lamp {
    to: V3,
    rgb: V3,
    dark: bool,
}

fn lamps(cam: &Cam) -> [Lamp; 3] {
    let to = |r: f32, u: f32, f: f32| norm(add(add(mul(cam.right, r), mul(cam.up, u)), mul(cam.fwd, f)));
    [
        Lamp { to: to(-0.6, 0.9, -0.62), rgb: [0.92, 0.885, 0.83], dark: true },
        Lamp { to: to(0.85, 0.12, -0.6), rgb: [0.17, 0.195, 0.235], dark: false },
        Lamp { to: to(0.35, 0.55, 0.9), rgb: [0.42, 0.45, 0.5], dark: false },
    ]
}

fn solid(sc: &RScene, t: u32, u: f32, v: f32) -> bool {
    let m = &sc.sc.mats[sc.mat_at(t) as usize];
    m.alpha != Alpha::Blend && m.transmit <= 0.3 && sc.solid_at(t, u, v)
}

fn open(sc: &RScene, p: V3, n: V3, reach: f32, many: u32) -> f32 {
    let t = perp(n);
    let b = cross(n, t);
    let live = crate::live::on();
    let (many, reach) = if live { (if many > 10 { 3 } else { 2 }, reach * 0.4) } else { (many, reach) };
    let shut = (0..many).map(|i| {
        let (out, a) = (fm::sqrtf((i as f32 + 0.5) / many as f32), i as f32 * 2.399_963);
        let d = norm(add(add(mul(t, out * fm::cosf(a)), mul(b, out * fm::sinf(a))), mul(n, fm::sqrtf((1.0 - out * out).max(0.0)))));
        if live {
            return if sc.bvh.dark(p, d, 1e-4, reach, &mut |t, u, v, _| solid(sc, t, u, v)) { 0.7 } else { 0.0 };
        }
        sc.bvh.closest(p, d, 1e-4, reach, &mut |t, u, v, _| solid(sc, t, u, v)).map_or(0.0, |h| 1.0 - (h.t / reach).powi(2))
    }).sum::<f32>() / many as f32;
    1.0 - shut
}

fn sky(r: V3, rough: f32, key: V3) -> V3 {
    let k = sm(-0.35 - rough * 0.5, 0.45 + rough * 0.5, r[1]);
    let c = lerp([0.2, 0.19, 0.18], [0.62, 0.66, 0.72], k);
    let near = (0.965 - rough * 0.55).max(0.2);
    add(c, mul([2.6, 2.5, 2.35], sm(near, near + 0.02 + rough * 0.4, dot(r, key)) * (1.0 - rough).powi(2)))
}

pub fn reach(sc: &RScene) -> f32 {
    len(sub(sc.hi, sc.lo)).max(1e-3) * 0.22
}

pub fn shade(sc: &RScene, cam: &Cam, d: V3, far: f32, s: &Surf, n: V3, albedo: V3) -> V3 {
    let (rough, metal) = sc.rough_metal(s);
    let rough = rough.clamp(0.05, 1.0);
    let (f0, diff) = (lerp([0.04; 3], albedo, metal), mul(albedo, 1.0 - metal));
    let up = if dot(s.ng, d) > 0.0 { mul(s.ng, -1.0) } else { s.ng };
    let p = madd(s.p, up, 1e-4 * (1.0 + len(s.p)));
    let l = lamps(cam);
    let ao = open(sc, p, n, reach(sc), 7);
    let had = |a: V3, b: V3| [a[0] * b[0], a[1] * b[1], a[2] * b[2]];
    let mut c = mul(had(diff, lerp([0.3, 0.285, 0.27], [0.5, 0.53, 0.58], n[1] * 0.5 + 0.5)), ao * 0.82);
    let see = -dot(n, d);
    let a2 = (rough * rough).powi(2);
    for x in &l {
        let cos = dot(n, x.to);
        if cos <= 0.0 || x.dark && dot(up, x.to) <= 0.0 || x.dark && sc.bvh.dark(p, x.to, 1e-4, far, &mut |t, u, v, _| solid(sc, t, u, v)) {
            continue;
        }
        let k = if x.dark { cos } else { cos * (0.35 + 0.65 * ao) };
        let h = norm(sub(x.to, d));
        let (nh, vh) = (dot(n, h).max(0.0), (-dot(d, h)).max(0.0));
        let w = nh * nh * (a2 - 1.0) + 1.0;
        let gloss = (a2 / (w * w * 4.0 * (cos.max(see).max(0.1)))).min(6.0);
        let f = add(f0, mul(sub([1.0; 3], f0), (1.0 - vh).powi(5)));
        c = add(c, mul(had(x.rgb, add(diff, mul(f, gloss * 0.6))), k));
    }
    let r = madd(d, n, 2.0 * see);
    let f = add(f0, mul(sub([1.0; 3], f0), (1.0 - see.clamp(0.0, 1.0)).powi(5) * (1.0 - rough).powi(2)));
    c = add(c, mul(had(f, sky(r, rough, l[0].to)), 0.4 + 0.6 * ao));
    c.map(|x| if x > 0.65 { 0.65 + (x - 0.65) / (1.0 + (x - 0.65) * 1.9) } else { x })
}

pub fn back(sc: &RScene, cam: &Cam, o: V3, d: V3, sy: f32, far: f32) -> V3 {
    let k = 0.5 + 0.5 * sy;
    let c = lerp([0.33, 0.33, 0.335], [0.46, 0.475, 0.5], k);
    let low = sc.lo[1];
    if d[1] > -1e-3 || o[1] < low {
        return c;
    }
    let p = madd(o, d, (low - o[1]) / d[1]);
    let (mid, wide) = (mul(add(sc.lo, sc.hi), 0.5), len(sub(sc.hi, sc.lo)) * 0.5);
    let off = fm::sqrtf((p[0] - mid[0]).powi(2) + (p[2] - mid[2]).powi(2)) / wide.max(1e-6);
    let fade = sm(2.6, 1.0, off);
    if fade <= 0.0 {
        return c;
    }
    let p = madd(p, Y, 1e-4 * (1.0 + len(p)));
    let l = lamps(cam);
    let dark = if l[0].to[1] > 0.0 && sc.bvh.dark(p, l[0].to, 1e-4, far, &mut |t, u, v, _| solid(sc, t, u, v)) { 0.3 } else { 0.0 };
    mul(c, 1.0 - fade * (dark + 0.55 * (1.0 - open(sc, p, Y, reach(sc), 24))).min(0.8))
}
