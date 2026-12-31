use crate::sdf::{self, Kind, Op, Part};
use crate::stroke::{Brush, Profile, Stroke};
use crate::tnoise::h01;
use engine_core_base::fm;
use engine_core_mesh::v::*;

pub struct Grip {
    pub at: V3,
    pub dir: V3,
    pub r: f32,
}

pub struct Opts {
    pub w: Xf,
    pub len: f32,
    pub curl: [[f32; 3]; 4],
    pub spread: f32,
    pub thumb: Thumb,
    pub grip: Option<Grip>,
    pub touch: Option<crate::ray::Bvh>,
    pub thick: f32,
    pub arm: Option<(Vec<V3>, Vec<f32>)>,
    pub age: f32,
    pub seed: u32,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Thumb {
    Open,
    Relaxed,
    Over,
    Along,
    Clamp,
}

pub struct Bone {
    pub j: [V3; 4],
    pub d: [V3; 3],
    pub back: [V3; 3],
    pub r: f32,
}

const MCP: [V3; 4] = [[0.112, 0.455, -0.006], [0.036, 0.478, -0.016], [-0.042, 0.456, -0.010], [-0.114, 0.412, 0.004]];
const LEN: [[f32; 3]; 4] = [[0.232, 0.140, 0.104], [0.256, 0.162, 0.110], [0.238, 0.150, 0.108], [0.186, 0.108, 0.094]];
const RAD: [f32; 4] = [0.0475, 0.0490, 0.0460, 0.0400];

pub struct Made {
    pub parts: Vec<Part>,
    pub fingers: Vec<Bone>,
    pub strokes: Vec<Stroke>,
}

fn line_gap(p: V3, g: &Grip) -> f32 {
    let q = sub(p, g.at);
    len(sub(q, mul(g.dir, dot(q, g.dir)))) - g.r
}

fn seg_gap(p: V3, a: V3, b: V3) -> f32 {
    let e = sub(b, a);
    let t = (dot(sub(p, a), e) / dot(e, e).max(1e-20)).clamp(0.0, 1.0);
    dist(p, madd(a, e, t))
}

fn bend(f: V3, z: V3, deg: f32) -> (V3, V3) {
    let (s, c) = (fm::sinf(rad(deg)), fm::cosf(rad(deg)));
    let d = add(mul(f, c), mul(z, s));
    (d, sub(mul(f, s), mul(z, c)))
}

fn finger(i: usize, o: &Opts, gap: Option<&dyn Fn(V3) -> f32>) -> Bone {
    let sp = rad(o.spread * [1.5, 0.35, -0.9, -2.3][i]);
    let f = norm([fm::sinf(sp), fm::cosf(sp), 0.0]);
    let r = RAD[i] * o.thick;
    let vary = |k: i32| (h01(i as i32, k, 7, o.seed) - 0.5) * 7.0;
    let (mut p, mut a) = (MCP[i], 0.0f32);
    let mut b = Bone { j: [p; 4], d: [Y; 3], back: [Z; 3], r };
    for k in 0..3 {
        let l = LEN[i][k];
        let most = [95.0, 108.0, 72.0][k];
        let mut turn = (o.curl[i][k] + vary(k as i32)).clamp(-15.0, most);
        if let Some(gap) = gap {
            let rr = r * [0.98, 0.90, 0.80][k];
            turn = 0.0;
            let start = if k == 0 { -12.0 } else { 4.0 };
            let mut t = start;
            while t <= most {
                let d = bend(f, Z, a + t).0;
                if (1..=8).all(|s| gap(madd(p, d, l * s as f32 / 8.0)) >= rr) { turn = t } else { break }
                t += 1.0;
            }
            if t <= start {
                turn = start;
            }
        }
        a += turn;
        let (d, back) = bend(f, Z, a);
        (b.d[k], b.back[k]) = (d, back);
        p = madd(p, d, l);
        b.j[k + 1] = p;
    }
    b
}

struct Kit<'a> {
    o: &'a Opts,
    parts: Vec<Part>,
}

impl Kit<'_> {
    fn put(&mut self, kind: Kind, op: Op, blend: f32, b: Xf, reach: f32) {
        let xf = self.o.w.mul(b);
        let l = self.o.len;
        self.parts.push(Part { kind, op, blend: blend * l, inv: xf.inverse().unwrap_or(Xf::ID), shrink: l, grow: 0.0, noise: None, mat: 0, at: xf.t, reach: reach * l, loose: 1.0 });
    }

    fn limb(&mut self, p: Vec<V3>, r: Vec<f32>, blend: f32, flat: f32, up: V3) {
        let c = mul(p.iter().fold([0.0; 3], |s, x| add(s, *x)), 1.0 / p.len() as f32);
        let reach = p.iter().zip(&r).map(|(x, r)| dist(*x, c) + r).fold(0f32, f32::max);
        let q = p.iter().map(|x| sub(*x, c)).collect();
        self.put(sdf::limb(q, r, flat, up), Op::Add, blend, Xf::translate(c), reach);
    }

    fn ball(&mut self, op: Op, at: V3, r: V3, axes: (V3, V3, V3), blend: f32) {
        self.put(Kind::Ball(r), op, blend, Xf { x: axes.0, y: axes.1, z: axes.2, t: at }, r[0].max(r[1]).max(r[2]));
    }

    fn tip(&mut self, a: V3, d: V3, back: V3, l: f32, r: f32) {
        let x = norm(cross(d, back));
        let ax = (x, d, back);
        self.ball(Op::Add, madd(madd(a, d, l * 0.60), back, -r * 0.30), [r * 0.88, l * 0.42, r * 0.66], ax, r * 0.35);
    }
}

fn line(p: Vec<V3>, w: &Xf, r: f32, depth: f32, detail: f32) -> Stroke {
    Stroke { brush: Brush::Crease, path: p.into_iter().map(|x| w.point(x)).collect(), r: vec![r * 0.6, r, r * 0.6], depth: vec![depth * 0.4, depth, depth * 0.4], strength: 1.0, profile: Profile::Sharp, detail, ray: None, snap: true, through: false, mirror: Vec::new(), mv: [0.0; 3], rot: [0.0; 3], scale: 1.0, iters: 1, freq: 1.0, seed: 1, pinch: 0.3, stamp: None, value: 1.0, along: None }
}

pub fn build(o: &Opts) -> Made {
    let inv = o.w.inverse().unwrap_or(Xf::ID);
    let g = o.grip.as_ref().map(|g| Grip { at: inv.point(g.at), dir: norm(inv.dir(g.dir)), r: g.r / o.len });
    let near = |p: V3| -> f32 {
        let a = g.as_ref().map_or(f32::INFINITY, |g| line_gap(p, g));
        let b = o.touch.as_ref().and_then(|b| b.nearest(o.w.point(p), o.len)).map_or(f32::INFINITY, |x| fm::sqrtf(x.2) / o.len);
        a.min(b)
    };
    let held = g.is_some() || o.touch.is_some();
    let fs: Vec<Bone> = (0..4).map(|i| finger(i, o, if held { Some(&near) } else { None })).collect();
    let mut k = Kit { o, parts: Vec::new() };
    let t = o.thick;
    k.limb(vec![[0.0, -0.05, 0.0], [0.0, 0.05, 0.0]], vec![0.104 * t, 0.110 * t], 0.03, 0.72, Z);
    k.ball(Op::Add, [0.0, 0.085, 0.0], [0.108 * t, 0.10, 0.056 * t], (X, Y, Z), 0.04);
    k.put(Kind::Box([0.120 * t, 0.165, 0.030 * t], 0.030), Op::Add, 0.045, Xf::translate([-0.004, 0.275, 0.0]), 0.21);
    for (i, f) in fs.iter().enumerate() {
        let x = MCP[i][0];
        k.limb(vec![[x * 0.62, 0.07, -0.002], [x * 0.86, 0.27, -0.012], f.j[0]], vec![0.046 * t, 0.040 * t, f.r * 0.98], 0.035, 1.0, Z);
    }
    k.ball(Op::Add, [0.082, 0.200, 0.036], [0.062 * t, 0.125, 0.046 * t], (norm([0.95, -0.30, 0.0]), norm([0.30, 0.95, 0.0]), Z), 0.045);
    k.ball(Op::Add, [-0.106, 0.190, 0.022], [0.044 * t, 0.150, 0.042 * t], (X, Y, Z), 0.045);
    k.ball(Op::Add, [0.0, 0.425, 0.022], [0.150 * t, 0.046, 0.030 * t], (norm([1.0, 0.18, 0.0]), norm([-0.18, 1.0, 0.0]), Z), 0.035);
    k.ball(Op::Cut, [-0.006, 0.285, 0.082], [0.050, 0.095, 0.034], (X, Y, Z), 0.045);
    k.ball(Op::Add, [-0.082 * t, -0.030, -0.040 * t], [0.030, 0.034, 0.024], (X, Y, Z), 0.03);
    for (i, f) in fs.iter().enumerate() {
        let r = f.r;
        let lat = norm(cross(f.d[0], f.back[0]));
        let mid = |a: V3, b: V3, t: f32| lerp(a, b, t);
        let j = &f.j;
        let bow = |a: V3, b: V3, q: f32, n: V3, h: f32| madd(mid(a, b, q), n, h * r);
        k.limb(
            vec![j[0], bow(j[0], j[1], 0.30, f.back[0], 0.02), bow(j[0], j[1], 0.68, f.back[0], -0.05), j[1], bow(j[1], j[2], 0.5, f.back[1], -0.05), j[2], mid(j[2], j[3], 0.55), madd(j[3], f.d[2], -r * 0.62)],
            [1.06, 1.01, 0.93, 0.96, 0.85, 0.85, 0.76, 0.60].iter().map(|x| x * r).collect(),
            r * 0.32,
            1.0,
            Z,
        );
        for (q, s) in [(0, 0.86f32), (1, 0.78)] {
            let l = LEN[i][q];
            let ax = (norm(cross(f.d[q], f.back[q])), f.d[q], f.back[q]);
            k.ball(Op::Add, madd(mid(j[q], j[q + 1], 0.52), f.back[q], -r * 0.36), [r * s, l * 0.34, r * 0.62], ax, r * 0.35);
        }
        for (q, s) in [(1, 1.0f32), (2, 0.84)] {
            let n = norm(add(f.back[q - 1], f.back[q]));
            let d = norm(add(f.d[q - 1], f.d[q]));
            k.ball(Op::Add, madd(j[q], n, r * 0.26 * s), [r * 0.80 * s, r * 0.78 * s, r * 0.66 * s], (norm(cross(d, n)), d, n), r * 0.28);
        }
        k.tip(j[2], f.d[2], f.back[2], LEN[i][2], r * 0.84);
        k.ball(Op::Add, madd(j[0], norm(add(Z, mul(f.back[0], -1.0))), -r * 0.62), [r * 0.86, r * 0.95, r * 0.52], (lat, norm(add(Y, f.d[0])), Z), r * 0.45);
        k.limb(vec![[MCP[i][0] * 0.42, 0.11, -0.052 * t], [MCP[i][0] * 0.80, 0.30, -0.050 * t], madd(j[0], Z, -r * 0.98)], vec![0.008, 0.0095, 0.011], 0.020, 1.0, Z);
    }
    for i in 0..3 {
        let (a, b) = (&fs[i], &fs[i + 1]);
        let at = |f: &Bone, l: f32| madd(madd(f.j[0], f.d[0], l * 0.30), f.back[0], -f.r * 0.25);
        let top = |f: &Bone| madd(f.j[0], norm_or(sub(Y, mul(f.d[0], 0.3)), Y), -f.r * 0.22);
        k.limb(vec![top(a), top(b)], vec![a.r * 0.84, b.r * 0.84], a.r * 0.45, 1.0, Z);
        k.limb(vec![at(a, LEN[i][0]), at(b, LEN[i + 1][0])], vec![a.r * 0.50, b.r * 0.50], a.r * 0.55, 1.0, Z);
    }
    let (cmc, rt) = (if o.thumb == Thumb::Over { [0.084, 0.172, 0.058] } else { [0.070, 0.095, 0.022] }, 0.0540 * t);
    let index = &fs[0];
    let (mcp, ip, tip, out) = match o.thumb {
        Thumb::Open => ([0.168, 0.225, 0.040], [0.262, 0.345, 0.046], [0.322, 0.455, 0.040], norm([0.4, -0.2, -0.9])),
        Thumb::Along => ([0.160, 0.240, 0.026], [0.178, 0.398, 0.030], [0.182, 0.525, 0.026], norm([0.9, 0.0, -0.45])),
        Thumb::Clamp => ([0.150, 0.205, 0.100], [0.152, 0.250, 0.268], [0.128, 0.268, 0.410], norm([0.15, -1.0, 0.1])),
        Thumb::Relaxed => ([0.158, 0.232, 0.058], [0.206, 0.372, 0.086], [0.204, 0.488, 0.098], norm([0.75, -0.15, -0.4])),
        Thumb::Over => {
            let ax = g.as_ref().map_or(norm([0.95, 0.25, 0.15]), |g| if g.dir[0] >= 0.0 { g.dir } else { mul(g.dir, -1.0) });
            let mid = g.as_ref().map_or(lerp(index.j[1], fs[1].j[3], 0.5), |g| g.at);
            let block = |p: V3| -> f32 {
                let i = [&fs[0], &fs[1]].iter().map(|f| (0..3).map(|q| seg_gap(p, f.j[q], f.j[q + 1])).fold(f32::INFINITY, f32::min) - f.r * 0.58).fold(f32::INFINITY, f32::min);
                i.min(g.as_ref().map_or(f32::INFINITY, |g| line_gap(p, g)))
            };
            let spin = |v: V3, deg: f32| rotate(v, ax, deg);
            let rise = (dot(sub(lerp(lerp(index.j[2], index.j[3], 0.5), fs[1].j[3], 0.45), cmc), ax) / 0.49).clamp(-0.4, 0.62);
            let flat = |v: V3| norm_or(sub(v, mul(ax, dot(v, ax))), perp(ax));
            let to = sub(mid, cmc);
            let away = len(sub(to, mul(ax, dot(to, ax)))).max(1e-3);
            let open = fm::asinf(((g.as_ref().map_or(0.05, |g| g.r) + rt * 1.05) / away).clamp(0.0, 0.98)).to_degrees();
            let way = -1.0;
            let (mut p, mut d) = (cmc, add(mul(ax, rise), mul(spin(flat(to), open), fm::sqrtf(1.0 - rise * rise))));
            let mut j = [cmc; 4];
            for (q, (l, most, r)) in [(0.170f32, 0.0f32, 0.0f32), (0.182, 85.0, 0.80), (0.142, 66.0, 0.76)].into_iter().enumerate() {
                let (mut best, mut a) = (d, 0.0);
                while a <= most {
                    let e = spin(d, way * a);
                    if q > 0 && !(2..=8).all(|s| block(madd(p, e, l * s as f32 / 8.0)) >= rt * r) {
                        break;
                    }
                    (best, a) = (e, a + 1.0);
                }
                d = best;
                p = madd(p, d, l);
                j[q + 1] = p;
            }
            let f = &fs[0];
            let goal = madd(lerp(f.j[2], f.j[3], 0.64), f.back[2], f.r * 0.58 + rt * 0.76);
            let ls = [0.225f32, 0.196, 0.156];
            let push = |p: V3, need: f32| -> V3 {
                let e = 0.003;
                let b = block(p);
                if b >= need {
                    return [0.0; 3];
                }
                let n: V3 = [block(add(p, [e, 0.0, 0.0])) - b, block(add(p, [0.0, e, 0.0])) - b, block(add(p, [0.0, 0.0, e])) - b];
                mul(norm_or(n, Z), need - b)
            };
            let walk = |j: &mut [V3; 4]| {
                for q in 0..3 {
                    j[q + 1] = madd(j[q], norm_or(sub(j[q + 1], j[q]), Y), ls[q]);
                }
            };
            for _ in 0..160 {
                j[3] = goal;
                for q in (1..3).rev() {
                    j[q] = madd(j[q + 1], norm_or(sub(j[q], j[q + 1]), Y), ls[q]);
                }
                j[0] = cmc;
                walk(&mut j);
                j[2] = lerp(j[2], lerp(j[1], j[3], ls[1] / (ls[1] + ls[2])), 0.22);
                for q in 1..3 {
                    for s in 1..=6 {
                        let u = s as f32 / 6.0;
                        let v = push(lerp(j[q], j[q + 1], u), rt * 0.80);
                        j[q] = madd(j[q], v, 0.6 * (1.0 - u) + 0.1);
                        j[q + 1] = madd(j[q + 1], v, 0.6 * u);
                    }
                }
                walk(&mut j);
            }
            let c = sub(lerp(j[2], j[3], 0.5), mid);
            (j[1], j[2], j[3], norm_or(sub(c, mul(ax, dot(c, ax))), X))
        }
    };
    k.limb(vec![cmc, lerp(cmc, mcp, 0.5), mcp, lerp(mcp, ip, 0.5), ip, lerp(ip, tip, 0.5), madd(tip, norm(sub(tip, ip)), -rt * 0.55)], [1.06, 1.10, 1.03, 0.92, 0.96, 0.92, 0.66].iter().map(|x| x * rt).collect(), 0.030, 1.0, Z);
    let (d1, d2) = (norm(sub(ip, mcp)), norm(sub(tip, ip)));
    let back = norm_or(sub(out, mul(d2, dot(out, d2))), X);
    let b1 = norm_or(sub(out, mul(d1, dot(out, d1))), X);
    k.ball(Op::Add, madd(ip, norm(add(back, b1)), rt * 0.42), [rt * 0.72, rt * 0.74, rt * 0.48], (norm(cross(d1, b1)), d1, b1), rt * 0.28);
    k.ball(Op::Add, madd(lerp(mcp, ip, 0.55), b1, -rt * 0.34), [rt * 0.84, dist(mcp, ip) * 0.34, rt * 0.60], (norm(cross(d1, b1)), d1, b1), rt * 0.35);
    k.tip(ip, d2, back, dist(ip, tip), rt * 0.98);
    let web = lerp(index.j[0], cmc, 0.42);
    k.limb(vec![lerp(cmc, mcp, 0.80), add(web, [0.030, 0.0, 0.010])], vec![0.030, 0.026], 0.055, 1.0, Z);
    if let Some((p, r)) = &o.arm {
        let l = o.len;
        let mut q: Vec<V3> = vec![[0.0, 0.03, 0.0], [0.0, -0.05, 0.0]];
        let mut rr = vec![0.084 * t, 0.094 * t];
        q.extend(p.iter().map(|x| inv.point(*x)));
        rr.extend(r.iter().map(|x| x / l));
        let c: Vec<V3> = crate::cmd_form::curve(&q, false, 8);
        let n = c.len();
        let cr = crate::cmd_form::curve(&rr.iter().map(|x| [*x, 0.0, 0.0]).collect::<Vec<_>>(), false, 8);
        k.limb(c, crate::cmd_form::spread(&cr.iter().map(|x| x[0].max(0.0)).collect::<Vec<_>>(), n), 0.06, 1.0, Z);
    }
    let mut strokes = Vec::new();
    let l = o.len;
    let (cr, dt) = (0.013 * l, 0.0042 * l);
    for f in &fs {
        let r = f.r;
        for (q, n, gap) in [(1usize, 3i32, 0.34f32), (2, 2, 0.26)] {
            let b = norm(add(f.back[q - 1], f.back[q]));
            let d = norm(add(f.d[q - 1], f.d[q]));
            let x = norm(cross(d, b));
            let s = if q == 1 { 1.0 } else { 0.84 };
            for i in 0..n {
                let c = madd(f.j[q], d, (i as f32 - (n - 1) as f32 * 0.5) * gap * r);
                let bow = (i as f32 - (n - 1) as f32 * 0.5) * 0.10 * r;
                strokes.push(line(vec![madd(madd(c, b, r * 0.75 * s), x, -r * 0.55 * s), madd(madd(c, b, r * 1.05 * s), d, bow), madd(madd(c, b, r * 0.75 * s), x, r * 0.55 * s)], &o.w, cr * 0.7, -0.0011 * l * o.age, dt));
            }
            strokes.push(line(vec![madd(madd(f.j[q], b, -r * 0.55), x, -r * 0.75), madd(f.j[q], b, -r * 0.95), madd(madd(f.j[q], b, -r * 0.55), x, r * 0.75)], &o.w, cr, -0.0036 * l * o.age, dt));
        }
    }
    let nail = |a: V3, d: V3, b: V3, len: f32, r: f32| -> Stroke {
        let x = norm(cross(d, b));
        let at = |u: f32, v: f32| madd(madd(madd(a, d, len * v), x, r * u), b, r * fm::sqrtf((1.0 - u * u).max(0.05)));
        let mut s = line((0..=18).map(|i| { let t = i as f32 / 18.0 * 2.0 - 1.0; at(-0.60 * t.signum() * (1.0 - (1.0 - t.abs()).powf(2.2)), 0.40 + 0.58 * t.abs().powf(2.2)) }).collect(), &o.w, 0.0085 * l, -0.0040 * l, dt * 0.7);
        (s.r, s.depth, s.pinch) = (vec![0.0085 * l], vec![-0.0040 * l], 0.1);
        s
    };
    if o.age > 0.0 {
        fs.iter().enumerate().for_each(|(i, f)| strokes.push(nail(f.j[2], f.d[2], f.back[2], LEN[i][2], f.r * 0.72)));
        strokes.push(nail(ip, d2, back, dist(ip, tip), rt * 0.84));
    }
    strokes.push(line(vec![[0.105, 0.36, 0.05], [0.045, 0.30, 0.05], [0.028, 0.20, 0.05], [0.030, 0.10, 0.05]], &o.w, cr * 1.1, -0.0065 * l * o.age, dt));
    strokes.push(line(vec![[0.120, 0.375, 0.05], [0.02, 0.335, 0.05], [-0.09, 0.31, 0.05]], &o.w, cr, -0.0050 * l * o.age, dt));
    Made { parts: k.parts, fingers: fs, strokes }
}
