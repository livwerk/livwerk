use crate::args;
use crate::sdf::{self, Kind, Op, Part, Wind};
use crate::stage::{Obj, Stage, stage};
use crate::vox::{self, Shape};
use engine_api::{ApiError, Registry, Value, json};
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, normals};

pub struct Form(pub Vec<Part>);

impl Shape for Form {
    type Ctx = Vec<u32>;
    fn whole(&self) -> Vec<u32> {
        (0..self.0.len() as u32).collect()
    }
    fn narrow(&self, from: &Vec<u32>, c: V3, rho: f32, pad: f32) -> Result<Vec<u32>, bool> {
        sdf::narrow(&self.0, from, c, rho, pad)
    }
    fn at(&self, x: &Vec<u32>, p: V3) -> f32 {
        sdf::eval(&self.0, x, p)
    }
}

pub(crate) fn sweep_mesh(parts: Vec<Part>, mats: Vec<String>, h: f32, relax: u32, crease: f32) -> Result<Mesh, ApiError> {
    let (lo, hi) = parts.iter().filter(|p| p.op == Op::Add).fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| (vmin(l, sub(p.at, [p.reach; 3])), vmax(h, add(p.at, [p.reach; 3]))));
    if lo[0] > hi[0] {
        return Err(args::bad("parts", "needs at least one part with op: add", &json!(null)));
    }
    let ext = sub(hi, lo);
    let cells = ext.iter().map(|e| (e / h) as f64 + 4.0).product::<f64>();
    if cells > 6e10 || ext.iter().any(|e| e / h > 6000.0) {
        return Err(ApiError::new("too_big", format!("Grid too fine: {:.0} × {:.0} × {:.0}", ext[0] / h, ext[1] / h, ext[2] / h)).hint("Use a larger size for the overall form and refine locally with detail in sculpt.stroke"));
    }
    let f = Form(parts.into_iter().map(Part::seal).collect());
    let mut s = vox::iso(lo, hi, h, &f);
    if s.tris.is_empty() {
        return Err(ApiError::bad_args("Nothing is left: the parts are smaller than a grid cell or were cut away").with("cell", h).hint("Use a smaller size (grid cell)"));
    }
    vox::settle(&mut s, relax, &f);
    let mut m = Mesh::new();
    m.mats = mats;
    for p in &s.pos {
        m.push(*p, Y, [0.0; 2], [255; 4]);
    }
    let many = m.mats.len() > 1;
    for t in &s.tris {
        let c = mul(t.iter().fold([0.0; 3], |c, v| add(c, s.pos[*v as usize])), 1.0 / 3.0);
        let k = if many { s.ctx(c).map_or(0, |x| sdf::mat_at(&f.0, x, c)) } else { 0 };
        m.push_tri(t[0], t[1], t[2], k);
    }
    normals::auto(&mut m, crease);
    m.compact();
    Ok(m)
}

fn lock(a: &Value) -> Result<Vec<(Vec<V3>, Vec<f32>)>, ApiError> {
    let raw = args::v3s(a, "path", 2)?;
    let p = if args::b(a, "curve", true) { curve(&raw, false, 12) } else { raw };
    let mut r = args::floats(a, "r");
    if r.is_empty() {
        r = vec![0.05, 0.05, 0.005];
    }
    let r = spread(&if r.len() > 2 { curve(&r.iter().map(|x| [*x, 0.0, 0.0]).collect::<Vec<_>>(), false, 6).iter().map(|x| x[0].max(0.0)).collect() } else { r }, p.len());
    let n = args::u(a, "strands", 5).clamp(2, 24);
    let (twist, flat, seed) = (args::f(a, "twist", 0.6), args::f(a, "flat", 0.6).clamp(0.1, 1.0), args::u(a, "seed", 1));
    let (waves, amp) = (args::f(&a["wave"], "n", 0.0), args::f(&a["wave"], "amount", 0.0));
    let up = norm_or(args::v3(a, "up", Z)?, Z);
    let mut out = Vec::new();
    let mut nn = norm_or(sub(up, mul(norm(sub(p[1], p[0])), dot(up, norm(sub(p[1], p[0]))))), perp(norm(sub(p[1], p[0]))));
    let mut frame = Vec::with_capacity(p.len());
    for i in 0..p.len() {
        let t = norm(sub(p[(i + 1).min(p.len() - 1)], p[i.saturating_sub(1)]));
        nn = norm_or(sub(nn, mul(t, dot(nn, t))), nn);
        frame.push((nn, cross(t, nn)));
    }
    for k in 0..n {
        let h = |q: i32| crate::tnoise::h01(k as i32, q, 3, seed);
        let a0 = std::f32::consts::TAU * (k as f32 + 0.35 * h(1)) / n as f32;
        let (mut q, mut rr) = (Vec::new(), Vec::new());
        let end = 0.80 + 0.20 * h(2);
        for i in 0..p.len() {
            let t = i as f32 / (p.len() - 1) as f32;
            let s = (t / end).min(1.0);
            let ang = a0 + twist * std::f32::consts::TAU * t;
            let (x, y) = (ang.cos(), ang.sin());
            let w = (waves * t * std::f32::consts::TAU + 0.5 * h(3)).sin() * amp * (t * 6.0).min(1.0);
            let off = r[i] * 0.62 * (1.0 - 0.25 * t);
            q.push(add(p[i], add(mul(frame[i].1, x * off), mul(frame[i].0, y * off * flat + w))));
            rr.push(r[i] * (1.05 / (n as f32).sqrt() + 0.06) * (0.8 + 0.4 * h(4)) * if s > 0.72 { ((1.0 - s) / 0.28).max(0.0).sqrt() * 0.95 + 0.05 } else { 1.0 });
            if t >= end {
                break;
            }
        }
        out.push((q, rr));
    }
    Ok(out)
}

pub(crate) fn curve(p: &[V3], closed: bool, per: usize) -> Vec<V3> {
    let n = p.len();
    if n < 3 {
        return p.to_vec();
    }
    let at = |i: i64| if closed { p[i.rem_euclid(n as i64) as usize] } else { p[i.clamp(0, n as i64 - 1) as usize] };
    let segs = if closed { n } else { n - 1 };
    let mut out = Vec::with_capacity(segs * per + 1);
    for s in 0..segs as i64 {
        let (p0, p1, p2, p3) = (at(s - 1), at(s), at(s + 1), at(s + 2));
        let k = |a: V3, b: V3| engine_core_base::fm::sqrtf(dist(a, b)).max(1e-6);
        let (a, b, c) = (k(p0, p1), k(p1, p2), k(p2, p3));
        let m1 = add(mul(sub(sub(mul(sub(p1, p0), 1.0 / a), mul(sub(p2, p0), 1.0 / (a + b))), mul(sub(p2, p1), -1.0 / b)), b), [0.0; 3]);
        let m2 = add(mul(sub(sub(mul(sub(p2, p1), 1.0 / b), mul(sub(p3, p1), 1.0 / (b + c))), mul(sub(p3, p2), -1.0 / c)), b), [0.0; 3]);
        for i in 0..per {
            let t = i as f32 / per as f32;
            let (t2, t3) = (t * t, t * t * t);
            out.push(add(add(mul(p1, 2.0 * t3 - 3.0 * t2 + 1.0), mul(m1, t3 - 2.0 * t2 + t)), add(mul(p2, -2.0 * t3 + 3.0 * t2), mul(m2, t3 - t2))));
        }
    }
    out.push(if closed { p[0] } else { p[n - 1] });
    out
}

pub(crate) fn spread(v: &[f32], n: usize) -> Vec<f32> {
    (0..n).map(|i| {
        let x = i as f32 / (n - 1).max(1) as f32 * (v.len() - 1) as f32;
        let k = (x as usize).min(v.len().saturating_sub(2));
        v.get(k + 1).map_or(v[k], |b| v[k] + (b - v[k]) * (x - k as f32))
    }).collect()
}

fn axis_of(s: &str, key: &str, v: &Value) -> Result<usize, ApiError> {
    ["x", "y", "z"].iter().position(|x| *x == s).ok_or_else(|| args::bad(key, "must be x, y or z", v))
}

fn kind(st: &Stage, a: &Value) -> Result<(Kind, V3, V3), ApiError> {
    let round = args::f(a, "round", 0.0).max(0.0);
    Ok(match args::s(a, "kind", "ball") {
        "ball" => {
            let r = args::v3(a, "r", [0.5; 3])?;
            (Kind::Ball(r), mul(r, -1.0), r)
        }
        "box" => {
            let h = mul(args::v3(a, "size", [1.0; 3])?, 0.5);
            (Kind::Box(h, round.min(h[0]).min(h[1]).min(h[2])), mul(h, -1.0), h)
        }
        "cylinder" => {
            let (r, h) = (args::pos(a, "r", 0.5)?, args::pos(a, "h", 1.0)?);
            let top = args::f(a, "r_top", r).max(0.0);
            let m = r.max(top);
            (Kind::Cylinder { r, top, h, round }, [-m, -h * 0.5, -m], [m, h * 0.5, m])
        }
        "torus" => {
            let (r, t) = (args::pos(a, "r", 0.5)?, args::pos(a, "tube", 0.1)?);
            (Kind::Torus { r, tube: t }, [-r - t, -t, -r - t], [r + t, t, r + t])
        }
        "limb" => {
            let closed = args::b(a, "closed", false);
            let raw = args::v3s(a, "path", 1)?;
            let p = if args::b(a, "curve", true) { curve(&raw, closed, 8) } else { raw };
            let mut r = args::floats(a, "r");
            if r.is_empty() {
                r = vec![0.1];
            }
            let r: Vec<f32> = if r.len() > 2 { spread(&curve(&r.iter().map(|x| [*x, 0.0, 0.0]).collect::<Vec<_>>(), false, 6).iter().map(|x| x[0].max(0.0)).collect::<Vec<_>>(), p.len()) } else { spread(&r, p.len()) };
            let big = r.iter().copied().fold(0f32, f32::max);
            let flat = args::f(a, "flat", 1.0).clamp(0.05, 1.0);
            let (lo, hi) = p.iter().fold((p[0], p[0]), |(l, h), q| (vmin(l, *q), vmax(h, *q)));
            let mut k = sdf::limb(p, r, flat, norm_or(args::v3(a, "up", Z)?, Z));
            if let Kind::Limb { butt, .. } = &mut k {
                *butt = args::b(a, "butt", false) && !closed;
            }
            (k, sub(lo, [big; 3]), add(hi, [big; 3]))
        }
        "lathe" => {
            let mut v = args::v2s(a, "profile", 2)?;
            let (f, l) = (v[0], v[v.len() - 1]);
            if f == l {
                v.pop();
            } else {
                if l[0] > 0.0 { v.push([0.0, l[1]]) }
                if f[0] > 0.0 { v.push([0.0, f[1]]) }
            }
            let r = v.iter().map(|p| p[0]).fold(0f32, f32::max);
            let (y0, y1) = v.iter().fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(p[1]), h.max(p[1])));
            (Kind::Lathe(v, match args::u(a, "segs", 0) { n @ 3..=16 => n, _ => 0 }), [-r, y0, -r], [r, y1, r])
        }
        "extrude" => {
            let v = args::v2s(a, "outline", 3)?;
            let half = args::pos(a, "depth", 0.1)? * 0.5;
            let (lo, hi) = v.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(l, h), p| ([l[0].min(p[0]), l[1].min(p[1])], [h[0].max(p[0]), h[1].max(p[1])]));
            (Kind::Extrude { outline: v, half, round: round.min(half) }, [lo[0], lo[1], -half], [hi[0], hi[1], half])
        }
        "half" => (Kind::Half, [f32::NEG_INFINITY; 3], [f32::INFINITY; 3]),
        "mesh" => {
            let ob = st.obj(args::s(a, "id", ""))?;
            let mut m = ob.mesh.clone();
            m.transform(ob.xf);
            let mut tris = Vec::new();
            crate::fuse::solid_soup(&m, 1e-3, &mut tris);
            let (lo, hi) = m.bounds();
            (Kind::Mesh { bvh: crate::ray::Bvh::build(&tris), wind: Wind::new(&tris), tris }, lo, hi)
        }
        _ => return Err(args::bad("parts", "kind must be ball, limb, lock, box, cylinder, torus, lathe, extrude, half or mesh", &a["kind"])),
    })
}

pub(crate) fn build(st: &Stage, a: &Value, blend0: f32, mats: &mut Vec<String>, mat0: &str) -> Result<Vec<Part>, ApiError> {
    let mut out = Vec::new();
    let list = a["parts"].as_array().filter(|l| !l.is_empty()).ok_or_else(|| args::bad("parts", "must be a list of parts", &a["parts"]))?;
    for (i, p) in list.iter().enumerate() {
        let tag = |e: ApiError| e.with("part", i);
        let op = match args::s(p, "op", "add") {
            "add" => Op::Add,
            "cut" => Op::Cut,
            "keep" => Op::Keep,
            _ => return Err(tag(args::bad("parts", "op must be add, cut or keep", &p["op"]))),
        };
        let mat = args::s(p, "mat", mat0).to_string();
        let mat = mats.iter().position(|m| *m == mat).unwrap_or_else(|| { mats.push(mat); mats.len() - 1 }) as u16;
        let noise = p["noise"].as_object().map(|_| (args::f(&p["noise"], "amount", 0.01), args::f(&p["noise"], "freq", 4.0), args::u(&p["noise"], "octaves", 4).clamp(1, 8), args::u(&p["noise"], "seed", 1)));
        let blend = args::f(p, "blend", blend0).max(0.0);
        let grow = args::f(p, "grow", 0.0);
        let mut places = vec![args::place(p).map_err(tag)?];
        if let Some(n) = p["repeat"]["n"].as_u64() {
            let (k, c) = (axis_of(args::s(&p["repeat"], "axis", "y"), "repeat", &p["repeat"])?, args::v3(&p["repeat"], "about", [0.0; 3])?);
            let all = args::f(&p["repeat"], "deg", 360.0);
            let ax = [X, Y, Z][k];
            let base = places[0];
            let div = if all >= 359.9 { n } else { n.saturating_sub(1).max(1) };
            places = (0..n.min(2000)).map(|i| Xf::translate(c).mul(Xf::rotate(ax, all * i as f32 / div as f32)).mul(Xf::translate(mul(c, -1.0))).mul(base)).collect();
        }
        for s in args::strs(if p["sym"].is_null() { a } else { p }, "sym") {
            let k = axis_of(&s, "sym", &p["sym"])?;
            let mut m = [1.0f32; 3];
            m[k] = -1.0;
            let more: Vec<Xf> = places.iter().map(|x| Xf::scale(m).mul(*x)).collect();
            places.extend(more);
        }
        if args::s(p, "kind", "") == "lock" {
            for (q, r) in lock(p).map_err(tag)? {
                let big = r.iter().copied().fold(0f32, f32::max);
                let (lo, hi) = q.iter().fold((q[0], q[0]), |(l, h), x| (vmin(l, *x), vmax(h, *x)));
                for xf in &places {
                    let e = add(mul(sub(hi, lo), 0.5), [big; 3]);
                    let reach = (0..8).map(|k| len(xf.dir([0, 1, 2].map(|a| if k >> a & 1 == 0 { e[a] } else { -e[a] })))).fold(0f32, f32::max);
                    out.push(Part { kind: sdf::limb(q.clone(), r.clone(), 1.0, Z), op, blend: if p["blend"].is_number() { blend } else { big * 0.35 }, inv: xf.inverse().unwrap_or(Xf::ID), shrink: len(xf.x).min(len(xf.y)).min(len(xf.z)), grow, noise, mat, at: xf.point(mul(add(lo, hi), 0.5)), reach, loose: 1.0 });
                }
            }
            continue;
        }
        for xf in places {
            let (kind, lo, hi) = kind(st, p).map_err(tag)?;
            let inv = xf.inverse().ok_or_else(|| tag(args::bad("scale", "must not be 0", &p["scale"])))?;
            let shrink = len(xf.x).min(len(xf.y)).min(len(xf.z));
            let (mut at, mut reach) = ([0.0; 3], f32::INFINITY);
            if lo[0].is_finite() {
                at = xf.point(mul(add(lo, hi), 0.5));
                let e = mul(sub(hi, lo), 0.5);
                reach = (0..8).map(|k| len(xf.dir([0, 1, 2].map(|a| if k >> a & 1 == 0 { e[a] } else { -e[a] })))).fold(0f32, f32::max) + grow.max(0.0) + noise.map_or(0.0, |n| n.0.abs());
            } else if op == Op::Add {
                return Err(tag(args::bad("parts", "half is an infinite half-space and only works with op: cut or keep", &p["kind"])));
            }
            out.push(Part { kind, op, blend, inv, shrink, grow, noise, mat, at, reach, loose: 1.0 });
        }
    }
    Ok(out)
}

pub fn register(reg: &mut Registry) {
    crate::cmd_mesh::placed(reg.command("sculpt.form", "捏大形:一串零件(球、粗细渐变的肢、方块、柱、旋转体、挤出、现成物体)按顺序揉成一个封闭的实体,接缝按 blend 米圆滑地融在一起 —— 人、动物、头像、树根、石头、衣褶的底子都这样起,再用 sculpt.stroke 细化。三角形匀称、处处封闭,直接能雕能打印", |ctx, a| {
        let id = args::s(a, "id", "").to_string();
        let mat = args::s(a, "mat", "default").to_string();
        let xf = args::place(a)?;
        let mut mats = Vec::new();
        let st = stage(ctx);
        let parts = build(st, a, args::f(a, "blend", 0.0).max(0.0), &mut mats, &mat)?;
        let (lo, hi) = parts.iter().filter(|p| p.op == Op::Add).fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| (vmin(l, sub(p.at, [p.reach; 3])), vmax(h, add(p.at, [p.reach; 3]))));
        let ext = sub(hi, lo);
        let h = if a["size"].is_number() { args::pos(a, "size", 0.01)? } else { ext[0].max(ext[1]).max(ext[2]) / args::pos(a, "res", 160.0)? };
        let mut m = sweep_mesh(parts, mats, h, args::u(a, "relax", 3).min(20), args::f(a, "crease", 60.0))?;
        if ["at", "rot", "scale"].iter().any(|k| !a[*k].is_null()) {
            let mut put = Mesh::new();
            put.append(&m, xf);
            m = put;
        }
        let st = stage(ctx);
        let ob = st.objs.entry(id.clone()).or_insert_with(|| Obj::new(Mesh::new()));
        ob.mesh = m;
        ob.xf = Xf::ID;
        let mut out = crate::cmd_mesh::brief(&id, &ob.mesh);
        out["cell"] = json!(h);
        out["solid"] = crate::cmd_mesh::solid(&ob.mesh);
        Ok(out)
    })
    .arg("id", "string", "物体名(已有的换掉)")
    .arg("parts", "{kind: \"ball\" | \"limb\" | \"lock\" | \"box\" | \"cylinder\" | \"torus\" | \"lathe\" | \"extrude\" | \"half\" | \"mesh\", op?: \"add\" | \"cut\" | \"keep\", blend?: number, mat?: string, at?: [number, number, number], rot?: [number, number, number], scale?: number | [number, number, number], r?: number | number[], path?: [number, number, number][], curve?: boolean, closed?: boolean, flat?: number, up?: [number, number, number], butt?: boolean, size?: number | [number, number, number], round?: number, h?: number, r_top?: number, tube?: number, profile?: [number, number][], segs?: number, outline?: [number, number][], depth?: number, id?: string, grow?: number, strands?: number, twist?: number, wave?: {n?: number, amount?: number}, seed?: number, noise?: {amount?: number, freq?: number, octaves?: number, seed?: number}, sym?: string | string[], repeat?: {n: number, axis?: string, about?: [number, number, number], deg?: number}}[]", "零件,按顺序揉。op:add 加 / cut 挖 / keep 只留重合;blend 和前面融多宽。ball {r:半径或三个半轴};limb {path, r:一个或沿路几个半径, flat 压扁, up 往哪压, butt 两头切平};lock 一绺 {path, strands 几股, twist 绞几圈, flat, wave:{n, amount}};box {size, round};cylinder {r, r_top, h, round};torus {r, tube};lathe {profile:[[半径, 高]…], segs:3 … 16 = 几棱,不给 = 圆};extrude {outline:[[x, y]…], depth}(沿 z,居中);half(y < 0 的半空间);mesh {id}。都能给 at / rot / scale、grow 胖出多少米、noise 起伏、sym = \"x\" 左右各一份、repeat 绕轴排一圈")
    .opt("blend", "number", "0", "没单独写 blend 的零件融多宽(米)")
    .opt("size", "number", "按 res", "格子边长(米):比它细的形出不来")
    .opt("res", "number", "160", "没给 size 时:最长边分几格")
    .opt("sym", "string | string[]", "无", "全部零件左右对称:\"x\"(关于 x = 0)")
    .opt("relax", "number", "3", "提取之后抹匀几遍(每遍都贴回原形)")
    .opt("crease", "number", "60", "折角超过几度算硬边"))
    .ret("{id: string, verts: number, tris: number, size: [number, number, number], cell: number, solid: {closed: boolean, volume: number | null}}")
    .example(r#"{"id": "head", "blend": 0.03, "size": 0.004, "parts": [{"kind": "ball", "r": [0.075, 0.1, 0.09], "at": [0, 0.1, 0]}, {"kind": "limb", "path": [[0, -0.08, -0.02], [0, 0.03, -0.01]], "r": [0.06, 0.05]}, {"kind": "ball", "r": 0.02, "at": [0.03, 0.11, 0.085], "op": "cut", "blend": 0.015, "sym": "x"}]}"#);
}
