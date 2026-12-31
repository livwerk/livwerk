use crate::cam::Cam;
use crate::scene::RScene;
use crate::space::World;
use crate::stage::{Stage, Tex};
use crate::view::Mode;
use crate::{color, ink};
use engine_core_base::fm;
use engine_core_mesh::noise::hash3;
use engine_core_mesh::v::*;
use engine_core_trace::bvh::Bvh as Tree;
use std::collections::HashSet;

pub struct Look<'a> {
    pub st: &'a Stage,
    pub w: &'a World,
    pub sc: &'a RScene,
    pub lo: V3,
    pub hi: V3,
}

pub fn side(view: &str, lo: V3, hi: V3, aspect: f32) -> (Cam, f32) {
    let (c, e) = (mul(add(lo, hi), 0.5), sub(hi, lo));
    let (d, up) = match view {
        "right" => (X, Y),
        "left" => ([-1.0, 0.0, 0.0], Y),
        "back" => ([0.0, 0.0, -1.0], Y),
        "top" => (Y, [0.0, 0.0, -1.0]),
        _ => (Z, Y),
    };
    let r = len(e) * 0.5 + 1e-4;
    let mut cam = Cam::look(madd(c, d, r * 3.0), c, up, 30.0);
    let fit = |a: V3| (0..3).map(|k| a[k].abs() * e[k] * 0.5).sum::<f32>();
    let (tall, half) = (fit(cam.up), (fit(cam.up).max(fit(cam.right) / aspect) * 1.12).max(1e-4));
    cam.ortho = Some(half);
    if view != "top" {
        cam.pos = madd(cam.pos, Y, (half * 0.82 - tall).max(0.0));
    }
    let deep = fit(d);
    (cam, (r * 3.0 - deep * 1.02 - r * 0.01).max(1e-4))
}

pub fn eye(look: &Look, az: Option<(f32, f32)>, aspect: f32) -> (Cam, f32) {
    let (c, e) = (mul(add(look.lo, look.hi), 0.5), sub(look.hi, look.lo));
    let r = (len(e) * 0.5).max(1e-4);
    let flat = e[1] < 0.35 * e[0].max(e[2]);
    let tan = fm::tanf(rad(17.0));
    let mut pts: Vec<V3> = look.w.nodes.iter().filter(|n| (0..3).all(|k| n.put.lo[k] >= look.lo[k] - r * 0.01 && n.put.hi[k] <= look.hi[k] + r * 0.01)).flat_map(|n| (0..8).map(|k| [0, 1, 2].map(|a| if k >> a & 1 == 0 { n.put.lo[a] } else { n.put.hi[a] }))).collect();
    if pts.is_empty() {
        pts = (0..8).map(|k| [0, 1, 2].map(|a| if k >> a & 1 == 0 { look.lo[a] } else { look.hi[a] })).collect();
    }
    let place = |(a, l): (f32, f32)| {
        let d = [fm::sinf(rad(a)) * fm::cosf(rad(l)), fm::sinf(rad(l)), fm::cosf(rad(a)) * fm::cosf(rad(l))];
        let cam = Cam::look(add(c, d), c, Y, 34.0);
        let (mut at, mut far) = (c, r * 2.0);
        for _ in 0..3 {
            let (mut lo, mut hi, mut want) = ([f32::MAX; 2], [f32::MIN; 2], 0f32);
            for p in &pts {
                let q = sub(*p, at);
                let (x, y, z) = (dot(q, cam.right), dot(q, cam.up), dot(q, d));
                let k = (far - z).max(r * 0.05);
                (lo, hi) = ([lo[0].min(x / k), lo[1].min(y / k)], [hi[0].max(x / k), hi[1].max(y / k)]);
                want = want.max((y.abs() / tan).max(x.abs() / (tan * aspect)) + z);
            }
            at = madd(madd(at, cam.right, (lo[0] + hi[0]) * 0.5 * far), cam.up, (lo[1] + hi[1]) * 0.5 * far);
            far = want;
        }
        (Cam::look(madd(at, d, far * 1.05), at, Y, 34.0), (far * 1.05 - r * 1.25).max(1e-3))
    };
    if let Some(a) = az {
        return place(a);
    }
    let el = if flat { 34.0 } else { 20.0 };
    let seen = |cam: &Cam, near: f32| {
        let far = r * 40.0 + 1000.0;
        crate::par::rows(40, &|y| (0..60).filter(|x| {
            let (o, d) = cam.ray((*x as f32 + 0.5) / 30.0 - 1.0, 1.0 - (y as f32 + 0.5) / 20.0, aspect);
            look.w.cast(o, d, near, far, |_| true).is_some_and(|h| { let p = madd(o, d, h.0); (0..3).all(|k| p[k] >= look.lo[k] - r * 0.02 && p[k] <= look.hi[k] + r * 0.02) })
        }).count()).into_iter().sum::<usize>()
    };
    let list = [35.0f32, -35.0, 145.0, -145.0].map(|a| { let (cam, near) = place((a, el)); (seen(&cam, near), cam, near) });
    let most = list.iter().map(|x| x.0).max().unwrap_or(0);
    let (_, (_, cam, near)) = list.into_iter().enumerate().find(|(i, x)| x.0 * 100 >= most * if *i < 2 { 70 } else { 92 }).expect("至少有一个");
    (cam, near)
}

fn put(px: &[V3], w: u32, h: u32) -> Tex {
    let mut t = Tex::new(w, h, true);
    px.iter().enumerate().for_each(|(i, c)| t.put(i as u32 % w, i as u32 / w, [color::to_byte(c[0]), color::to_byte(c[1]), color::to_byte(c[2]), 255]));
    t
}

pub fn shaded(look: &Look, cam: &Cam, near: f32, w: u32, h: u32, mode: Mode) -> Tex {
    let calm = |x: f32| if x > 0.6 { 0.6 + (x - 0.6) / (1.0 + (x - 0.6) * 1.9) } else { x };
    let px = crate::view::render_from(look.sc, cam, w, h, 2, mode, near);
    put(&if mode == Mode::Shaded { px.into_iter().map(|c| c.map(calm)).collect() } else { px }, w, h)
}

fn hue(k: u32) -> V3 {
    let h = hash3(k as i32, 7, 3, 11);
    let a = (h & 1023) as f32 / 1023.0 * 6.0;
    let (s, v) = (0.45 + 0.35 * ((h >> 10) & 255) as f32 / 255.0, 0.45 + 0.4 * ((h >> 18) & 255) as f32 / 255.0);
    let f = |n: f32| { let q = (n + a) % 6.0; v - v * s * q.min(4.0 - q).clamp(0.0, 1.0) };
    [f(5.0), f(3.0), f(1.0)]
}

fn plain(look: &Look, i: u32) -> V3 {
    let n = &look.w.nodes[i as usize];
    let o = look.st.objs.peek(&look.w.ids[n.id as usize]);
    let base = o.and_then(|o| { let m = o.mesh.mats.get(*o.mesh.tri_mat.get(*n.put.s.from.first()? as usize)? as usize)?; look.st.mats.peek(m) }).map_or([0.6; 4], |m| m.base);
    [base[0], base[1], base[2]].map(|x| x * 0.85 + 0.06)
}

pub struct Scene<'a> {
    pub look: &'a Look<'a>,
    pub own: Option<HashSet<u32>>,
    pub off: Vec<V3>,
}

impl Scene<'_> {
    pub fn paint(&self, cam: &Cam, near: f32, w: u32, h: u32, cut: Option<(usize, f32)>, tint: &(dyn Fn(u32) -> V3 + Sync)) -> Tex {
        let wd = self.look.w;
        let list: Vec<u32> = (0..wd.nodes.len() as u32).filter(|i| self.own.as_ref().is_none_or(|o| o.contains(i))).collect();
        let shift = |i: u32| self.off.get(i as usize).copied().unwrap_or([0.0; 3]);
        let tree = Tree::build(&list.iter().map(|i| { let (p, s) = (&wd.nodes[*i as usize].put, shift(*i)); (add(p.lo, s), add(p.hi, s)) }).collect::<Vec<_>>());
        let aspect = w as f32 / h as f32;
        let sun = norm(add(add(mul(cam.right, 0.5), mul(cam.up, 0.8)), mul(cam.fwd, -0.7)));
        let one = |x: f32, y: f32| -> V3 {
            let (o, d) = cam.ray(x / w as f32 * 2.0 - 1.0, 1.0 - y / h as f32 * 2.0, aspect);
            let back = [0.80, 0.82, 0.85];
            let mut from = near;
            if let Some((u, at)) = cut {
                if d[u].abs() < 1e-6 {
                    return back;
                }
                from = ((at - o[u]) / d[u]).max(1e-4);
                let p = madd(o, d, from);
                let mut inside: Option<(f32, u32)> = None;
                wd.near(p, p, |i| if self.own.as_ref().is_none_or(|o| o.contains(&i)) { let q = &wd.nodes[i as usize].put; if q.within(p) && inside.is_none_or(|b| q.size() < b.0) { inside = Some((q.size(), i)) } });
                if let Some((_, i)) = inside {
                    return hue(wd.nodes[i as usize].name);
                }
            }
            let mut best = None;
            tree.walk_from(o, engine_core_trace::bvh::recip(d), from, 1e9, |k, far| {
                let i = list[k as usize];
                let h = wd.nodes[i as usize].put.hit(sub(o, shift(i)), d, from, far)?;
                best = Some((h.1, i));
                Some(h.0)
            });
            let Some((n, i)) = best else { return back };
            let n = if dot(n, d) > 0.0 { mul(n, -1.0) } else { n };
            let k = 0.42 + 0.62 * dot(n, sun).max(0.0) + 0.1 * n[1];
            let c = mul(tint(i), k);
            if cut.is_some() { [0, 1, 2].map(|q| c[q] * 0.35 + back[q] * 0.55) } else { c }
        };
        put(&soft(w, h, &one), w, h)
    }
}

pub fn soft(w: u32, h: u32, one: &(dyn Fn(f32, f32) -> V3 + Sync)) -> Vec<V3> {
    let first: Vec<V3> = crate::par::rows(h, &|y| (0..w).map(|x| one(x as f32 + 0.5, y as f32 + 0.5)).collect::<Vec<_>>()).into_iter().flatten().collect();
    let g = |c: V3| [fm::sqrtf(c[0].max(0.0)), fm::sqrtf(c[1].max(0.0)), fm::sqrtf(c[2].max(0.0))];
    let least = if crate::live::on() { 0.17 } else { 0.1 };
    crate::par::rows(h, &|y| (0..w).map(|x| {
        let me = first[(y * w + x) as usize];
        let rough = [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)].iter().any(|(i, j)| {
            let (a, b) = (x as i32 + i, y as i32 + j);
            a >= 0 && b >= 0 && a < w as i32 && b < h as i32 && { let (p, q) = (g(me), g(first[(b as u32 * w + a as u32) as usize])); (0..3).any(|k| (p[k] - q[k]).abs() > least) }
        });
        if !rough {
            return me;
        }
        let at: &[(f32, f32)] = if crate::live::on() { &[(0.8, 0.75)] } else { &[(0.17, 0.33), (0.83, 0.17), (0.5, 0.86)] };
        let more = at.iter().fold([0.0; 3], |s, (i, j)| add(s, one(x as f32 + i, y as f32 + j)));
        mul(add(more, me), 1.0 / (at.len() + 1) as f32)
    }).collect::<Vec<_>>()).into_iter().flatten().collect()
}

pub fn parts(look: &Look, cam: &Cam, near: f32, w: u32, h: u32) -> Tex {
    Scene { look, own: None, off: Vec::new() }.paint(cam, near, w, h, None, &|i| hue(look.w.nodes[i as usize].name))
}

pub fn section(look: &Look, own: Option<HashSet<u32>>, u: usize, at: f32, w: u32, h: u32) -> (Tex, Cam) {
    let (cam, _) = side(["right", "top", "front"][u], look.lo, look.hi, w as f32 / h as f32);
    (Scene { look, own, off: Vec::new() }.paint(&cam, 1e-4, w, h, Some((u, at)), &|i| plain(look, i)), cam)
}

pub fn explode(look: &Look, own: &[u32], w: u32, h: u32) -> Tex {
    let top = look.w.sum(own);
    let deep = if own.iter().all(|i| look.w.name(*i as usize).starts_with(&top)) { top.matches('.').count() + 1 } else { 0 };
    let head = |i: u32| { let n = look.w.name(i as usize); n.match_indices('.').nth(deep).map_or(n, |x| &n[..x.0]).to_string() };
    let mut by: std::collections::BTreeMap<String, (V3, V3)> = Default::default();
    for i in own {
        let p = &look.w.nodes[*i as usize].put;
        by.entry(head(*i)).and_modify(|b| *b = (vmin(b.0, p.lo), vmax(b.1, p.hi))).or_insert((p.lo, p.hi));
    }
    let (lo, hi) = by.values().fold(([f32::MAX; 3], [f32::MIN; 3]), |(a, b), x| (vmin(a, x.0), vmax(b, x.1)));
    let mid = mul(add(lo, hi), 0.5);
    let mut off = vec![[0.0; 3]; look.w.nodes.len()];
    let (mut a, mut b) = ([f32::MAX; 3], [f32::MIN; 3]);
    for i in own {
        let (l, h) = by[&head(*i)];
        let s = mul(sub(mul(add(l, h), 0.5), mid), 0.9);
        off[*i as usize] = s;
        let p = &look.w.nodes[*i as usize].put;
        (a, b) = (vmin(a, add(p.lo, s)), vmax(b, add(p.hi, s)));
    }
    let wide = Look { lo: a, hi: b, ..*look };
    let (cam, _) = eye(&wide, Some((35.0, 22.0)), w as f32 / h as f32);
    Scene { look, own: Some(own.iter().copied().collect()), off }.paint(&cam, 1e-3, w, h, None, &|i| plain(look, i))
}

pub fn spot(cam: &Cam, p: V3, w: u32, h: u32) -> Option<[f32; 2]> {
    let v = sub(p, cam.pos);
    let (x, y, z) = (dot(v, cam.right), dot(v, cam.up), dot(v, cam.fwd));
    let k = cam.ortho.unwrap_or(z * cam.tan_half);
    if k <= 0.0 {
        return None;
    }
    let q = [(x / (k * w as f32 / h as f32) + 1.0) * 0.5 * w as f32, (1.0 - y / k) * 0.5 * h as f32];
    (q[0] > 0.0 && q[1] > 0.0 && q[0] < w as f32 && q[1] < h as f32).then_some(q)
}

pub fn titled(mut t: Tex, s: &str) -> Tex {
    ink::tag(&mut t, 0, 0, 15.0, s);
    t
}
