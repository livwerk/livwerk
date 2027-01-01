use crate::scene::RScene;
use engine_core_trace::lamps::Ready;
use engine_core_trace::{Frame, Shot};
use engine_core_base::fm;
use engine_core_mesh::v::*;

pub struct Toon {
    pub bands: u32,
    pub outline: f32,
    pub line: V3,
    pub rim: f32,
    pub ambient: f32,
    pub aa: u32,
    pub crease: f32,
    pub thin: f32,
    pub flat: Option<V3>,
    pub ground: u32,
}

struct Px {
    rgb: V3,
    alpha: f32,
    n: V3,
    depth: f32,
    id: u32,
    albedo: V3,
    p: V3,
}

fn shade(shot: &Shot, sc: &RScene, o: &Toon, orig: V3, d: V3, far: f32, amb: V3) -> Px {
    let Some(hit) = sc.bvh.closest(orig, d, 1e-4, far, &mut |t, u, v, _| sc.solid_at(t, u, v)) else {
        let bg = if shot.backdrop { shot.setup.sky.env[1] } else { [0.0; 3] };
        return Px { rgb: bg, alpha: 0.0, n: [0.0; 3], depth: far, id: 0, albedo: [0.0; 3], p: [0.0; 3] };
    };
    let s = sc.surf(&hit);
    let mut n = sc.shading_normal(&s);
    if dot(n, d) > 0.0 {
        n = mul(n, -1.0);
    }
    if let Some(rgb) = o.flat {
        return Px { rgb, alpha: 1.0, n, depth: hit.t, id: sc.obj_at(hit.tri) + 1, albedo: rgb, p: s.p };
    }
    let base = sc.base(&s);
    let alb = [base[0], base[1], base[2]];
    let p = madd(s.p, s.ng, if dot(s.ng, d) > 0.0 { -1e-4 } else { 1e-4 } * (1.0 + len(s.p)));
    let mut light = amb;
    let q = |x: f32| if o.bands <= 1 { if x > 0.0 { 1.0 } else { 0.0 } } else { fm::floorf(x * (o.bands - 1) as f32 + 0.5) / (o.bands - 1) as f32 };
    for l in &shot.lamps {
        let (to, c, dmax) = match l {
            Ready::Dir { to, e, .. } => (*to, mul(*e, 1.0 / fm::PIF), 1e9),
            Ready::Local { pos, e, .. } => {
                let v = sub(*pos, p);
                let dd = fm::sqrtf(dot(v, v).max(1e-6));
                (mul(v, 1.0 / dd), mul(*e, 1.0 / (fm::PIF * dd * dd)), dd - 1e-3)
            }
        };
        let ndl = dot(n, to);
        let lit = if ndl > 0.0 && !shot.sc.blocked(p, to, 1e-4, dmax) { q(ndl) } else { 0.0 };
        light = madd(light, c, lit * 0.5);
    }
    let f = 1.0 - dot(n, mul(d, -1.0)).max(0.0);
    let rimk = f * f * f * f;
    let mut rgb = [alb[0] * light[0], alb[1] * light[1], alb[2] * light[2]];
    if rimk > 0.35 {
        rgb = madd(rgb, [1.0; 3], o.rim);
    }
    rgb = add(rgb, sc.emit(&s));
    Px { rgb, alpha: 1.0, n, depth: hit.t, id: sc.obj_at(hit.tri) + 1, albedo: alb, p: s.p }
}

fn steps(shot: &Shot, a: &Px, b: &Px, h: f32) -> bool {
    let cam = &shot.setup.cam;
    let px = 2.0 * cam.ortho.unwrap_or(cam.tan_half * a.depth.min(b.depth)) / h;
    let d = sub(b.p, a.p);
    dot(d, a.n).abs().min(dot(d, b.n).abs()) > px * 3.5
}

pub fn render(shot: &Shot, sc: &RScene, w: u32, h: u32, o: &Toon) -> Frame {
    let aa = o.aa.clamp(1, 4);
    let (bw, bh) = (w * aa, h * aa);
    let aspect = w as f32 / h as f32;
    let far = len(sub(sc.hi, sc.lo)) * 50.0 + 1e4;
    let env = shot.setup.sky.env;
    let amb = mul(add(add(env[0], env[1]), env[2]), o.ambient / 3.0);
    let rows = crate::par::rows(bh, &|y| {
        (0..bw).map(|x| {
            let (orig, d) = shot.setup.cam.ray((x as f32 + 0.5) / bw as f32 * 2.0 - 1.0, 1.0 - (y as f32 + 0.5) / bh as f32 * 2.0, aspect);
            shade(shot, sc, o, orig, d, far, amb)
        }).collect::<Vec<_>>()
    });
    let px: Vec<Px> = rows.into_iter().flatten().collect();
    let (bwu, bhu) = (bw as usize, bh as usize);
    let cos_c = fm::cosf(o.crease.to_radians());
    let mut edge = vec![0u8; bwu * bhu];
    for y in 0..bhu {
        for x in 0..bwu {
            let a = &px[y * bwu + x];
            for (dx, dy) in [(1usize, 0usize), (0, 1)] {
                if x + dx >= bwu || y + dy >= bhu {
                    continue;
                }
                let b = &px[(y + dy) * bwu + x + dx];
                let at = &mut edge[y * bwu + x];
                let own = |p: &Px| if p.id == o.ground { 0 } else { p.id };
                if own(a) == 0 && own(b) == 0 {
                    continue;
                }
                if a.id != b.id || a.id > 0 && steps(shot, a, b, bh as f32) {
                    *at = 2;
                } else if a.id > 0 && dot(a.n, b.n) < cos_c {
                    *at = (*at).max(1);
                }
            }
        }
    }
    let raw = edge.clone();
    for y in 0..bhu {
        for x in 0..bwu {
            if raw[y * bwu + x] > 0 {
                let near = (y.saturating_sub(3)..(y + 4).min(bhu)).flat_map(|j| (x.saturating_sub(3)..(x + 4).min(bwu)).map(move |i| (i, j))).filter(|(i, j)| raw[j * bwu + i] > 0).count();
                if near < 6 {
                    edge[y * bwu + x] = 0;
                }
            }
        }
    }
    let mut thick: Vec<bool> = edge.iter().map(|e| *e > 0 && o.outline > 0.0).collect();
    for y in 0..bhu as i64 {
        for x in 0..bwu as i64 {
            let kind = edge[y as usize * bwu + x as usize];
            let r = (o.outline * aa as f32 * 0.5).max(0.0) * if kind == 1 { o.thin } else { 1.0 };
            let ri = fm::ceilf(r) as i64;
            if ri == 0 || kind == 0 {
                continue;
            }
            for dy in -ri..=ri {
                for dx in -ri..=ri {
                    let (xx, yy) = (x + dx, y + dy);
                    if xx >= 0 && yy >= 0 && xx < bwu as i64 && yy < bhu as i64 && ((dx * dx + dy * dy) as f32) <= r * r + 0.25 {
                        thick[yy as usize * bwu + xx as usize] = true;
                    }
                }
            }
        }
    }
    let mut f = Frame { w, h, rgb: Vec::new(), alpha: Vec::new(), albedo: Vec::new(), normal: Vec::new(), depth: Vec::new(), id: Vec::new(), spot: Vec::new(), pure: Vec::new() };
    let k = 1.0 / (aa * aa) as f32;
    let a = aa as usize;
    for y in 0..h as usize {
        for x in 0..w as usize {
            let (mut c, mut al, mut alb, mut nn) = ([0f32; 3], 0f32, [0f32; 3], [0f32; 3]);
            for sy in 0..a {
                for sx in 0..a {
                    let i = (y * a + sy) * bwu + x * a + sx;
                    let line = thick[i] && o.outline > 0.0;
                    c = add(c, if line { o.line } else { px[i].rgb });
                    al += if line { 1.0 } else { px[i].alpha };
                    alb = add(alb, px[i].albedo);
                    nn = add(nn, px[i].n);
                }
            }
            let c0 = &px[y * a * bwu + x * a];
            f.rgb.push(mul(c, k));
            f.alpha.push(al * k);
            f.albedo.push(mul(alb, k));
            f.normal.push(norm_or(nn, [0.0; 3]));
            f.depth.push(c0.depth);
            f.id.push(c0.id);
        }
    }
    f
}
