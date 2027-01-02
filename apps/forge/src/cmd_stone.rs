use crate::args;
use crate::sm::Sm;
use crate::stage::{Obj, stage};
use crate::stone::{self, Joints, Weather};
use crate::tnoise::h01;
use crate::vox::{self, Shape};
use engine_api::{ApiError, Registry, Value, json};
use engine_core_base::fm;
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, noise, normals};

struct Rock {
    planes: Vec<(V3, f32)>,
    r: V3,
    rough: f32,
    freq: f32,
    seed: u32,
    slope: f32,
}

impl Shape for Rock {
    type Ctx = ();
    fn whole(&self) {}
    fn narrow(&self, x: &(), c: V3, rho: f32, _: f32) -> Result<(), bool> {
        let d = self.at(x, c);
        if d.abs() > rho * self.slope { Err(d < 0.0) } else { Ok(()) }
    }
    fn at(&self, _: &(), p: V3) -> f32 {
        let q = [p[0] / self.r[0], p[1] / self.r[1], p[2] / self.r[2]];
        let s = self.r[0].min(self.r[1]).min(self.r[2]);
        let mut d = (len(q) - 1.0) * s;
        for (n, h) in &self.planes {
            let e = (dot(q, *n) - h) * s;
            let k = s * 0.06;
            let t = (k - (d - e).abs()).max(0.0) / k;
            d = d.max(e) + t * t * k * 0.25;
        }
        if d.abs() < self.rough * 4.0 { d + noise::fbm(mul(p, self.freq), 5, 2.0, 0.55, self.seed) * self.rough * 1.6 } else { d }
    }
}

fn cutter(m: &Mesh, a: &Value, mat: &str) -> Result<Mesh, ApiError> {
    let (at, n) = (args::v3(a, "at", [0.0; 3])?, norm_or(args::v3(a, "normal", X)?, X));
    let (lo, hi) = m.bounds();
    let c = |k: usize| [0, 1, 2].map(|x| if k >> x & 1 == 0 { lo[x] } else { hi[x] });
    let u = if n[1].abs() > 0.8 { norm(cross(n, Z)) } else { norm(cross(Y, n)) };
    let v = cross(n, u);
    let (mut l, mut h) = ([f32::MAX; 3], [f32::MIN; 3]);
    for k in 0..8 {
        let q = sub(c(k), at);
        let q = [dot(q, u), dot(q, v), dot(q, n)];
        (l, h) = (vmin(l, q), vmax(h, q));
    }
    let pad = dist(lo, hi) * 0.05 + 1e-3;
    let (w, t) = (h[0] - l[0] + 2.0 * pad, h[1] - l[1] + 2.0 * pad);
    let cell = args::f(a, "detail", w.max(t) / 90.0).max(w.max(t) / 500.0);
    let (nu, nv) = (((w / cell) as usize).clamp(2, 500), ((t / cell) as usize).clamp(2, 500));
    let rough = args::f(a, "rough", w.min(t) * 0.05);
    let seed = args::u(a, "seed", 1);
    let (course, block) = (args::f(a, "course", 0.0), args::f(a, "block", args::f(a, "course", 0.0) * 1.8));
    let top = h[2].max(0.0) + pad * 4.0 + rough * 4.0 + block * 2.0;
    let height = |p: V3| -> f32 {
        let q = mul(p, 1.0 / w.min(t).max(1e-6));
        let mut x = noise::fbm(mul(q, 2.5), 6, 2.0, 0.55, seed) * 1.7 * rough;
        if course > 0.0 {
            let row = (p[1] / course + noise::fbm(mul(p, 0.6 / course), 2, 2.0, 0.5, seed + 3) * 0.25).floor() as i32;
            let col = (dot(p, u) / block + 0.5 * (row & 1) as f32).floor() as i32;
            let step = noise::fbm([row as f32 * 0.31, seed as f32, 0.5], 2, 2.0, 0.5, seed + 5) * 1.4 + (h01(row, col, 1, seed) - 0.5) * 0.9;
            x = x * 0.35 + step * block;
        }
        x
    };
    let mut g = Mesh::new();
    let k = g.mat(mat);
    let row = nu + 1;
    for j in 0..=nv {
        for i in 0..=nu {
            let p = madd(madd(at, u, l[0] - pad + w * i as f32 / nu as f32), v, l[1] - pad + t * j as f32 / nv as f32);
            g.push(madd(p, n, height(p)), Y, [0.0; 2], [255; 4]);
        }
    }
    let base = g.nv() as u32;
    for j in 0..=nv {
        for i in 0..=nu {
            let p = madd(madd(at, u, l[0] - pad + w * i as f32 / nu as f32), v, l[1] - pad + t * j as f32 / nv as f32);
            g.push(madd(p, n, top), Y, [0.0; 2], [255; 4]);
        }
    }
    let id = |i: usize, j: usize| (j * row + i) as u32;
    let mut quad = |a: u32, b: u32, c: u32, d: u32| { g.push_tri(a, b, c, k); g.push_tri(a, c, d, k) };
    for j in 0..nv {
        for i in 0..nu {
            let (a, b, c, d) = (id(i, j), id(i + 1, j), id(i + 1, j + 1), id(i, j + 1));
            quad(a, d, c, b);
            quad(a + base, b + base, c + base, d + base);
        }
    }
    for i in 0..nu {
        quad(id(i, 0), id(i + 1, 0), id(i + 1, 0) + base, id(i, 0) + base);
        quad(id(i + 1, nv), id(i, nv), id(i, nv) + base, id(i + 1, nv) + base);
    }
    for j in 0..nv {
        quad(id(0, j + 1), id(0, j), id(0, j) + base, id(0, j + 1) + base);
        quad(id(nu, j), id(nu, j + 1), id(nu, j + 1) + base, id(nu, j) + base);
    }
    if g.volume() < 0.0 {
        g.flip();
    }
    normals::auto(&mut g, 40.0);
    Ok(g)
}

pub fn register(reg: &mut Registry) {
    reg.command("stone.weather", "做旧:棱角磨圆、崩掉小块、裂缝、麻坑、成片剥落、表面起伏 —— 真的改网格(棱和缝附近自动加密,平的地方不动),同一个 seed 出同一个结果。任何网格都行:石块、柱子、墙、雕像、水泥。sculpt.mask 遮住的地方不动。UV 会丢,之后 uv.box 或 bake.layers", |ctx, a| {
        let st = stage(ctx);
        let id = args::s(a, "id", "").to_string();
        let ob = st.obj_mut(&id)?;
        let mut m = Sm::new(&ob.mesh, ob.xf);
        let before = m.tris.len();
        let (lo, hi) = m.pos.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| (vmin(l, *p), vmax(h, *p)));
        let e = sub(hi, lo);
        let mut s = e;
        s.sort_by(f32::total_cmp);
        let size = s[1].max(s[2] * 0.05);
        let wear = args::f(a, "wear", size * 0.02).max(0.0);
        let chip = args::pos(a, "chip", (size * 0.06).max(wear * 1.5).max(1e-6))?;
        let crack_w = args::pos(a, "crack_width", size * 0.006)?;
        let pit = args::pos(a, "pit", size * 0.012)?;
        let o = Weather {
            wear, chip, crack_w, pit,
            chips: args::f(a, "chips", 0.6 / chip * 0.35).max(0.0),
            cracks: args::f(a, "cracks", 0.0).clamp(0.0, 1.0),
            crack_d: args::f(a, "crack_depth", crack_w * 2.5).max(0.0),
            crack_s: args::pos(a, "crack_size", size * 0.6)?,
            pits: args::f(a, "pits", 0.0).clamp(0.0, 1.0),
            rough: args::f(a, "rough", 0.0).max(0.0),
            rough_s: args::pos(a, "rough_size", size * 0.12)?,
            spall: args::f(a, "spall", 0.0).clamp(0.0, 1.0),
            spall_d: args::f(a, "spall_depth", size * 0.02).max(0.0),
            spall_s: args::pos(a, "spall_size", size * 0.8)?,
            detail: args::pos(a, "detail", if wear > 0.0 { wear * 0.6 } else { size * 0.01 })?,
            seed: args::u(a, "seed", 1),
            limit: m.pos.len().max(args::u(a, "max_tris", 400_000) as usize / 2),
            tint: args::f(a, "tint", 0.45).clamp(0.0, 1.0),
            angle: args::f(a, "angle", 28.0),
        };
        let (edges, chips) = stone::weather(&mut m, &o);
        ob.mesh = m.mesh(args::f(a, "crease", 38.0));
        ob.xf = Xf::ID;
        let mut out = crate::cmd_mesh::brief(&id, &ob.mesh);
        out["before"] = json!(before);
        out["edges"] = json!(edges);
        out["chips"] = json!(chips);
        out["detail"] = json!(o.detail);
        out["solid"] = crate::cmd_mesh::solid(&ob.mesh);
        if m.pos.len() >= o.limit {
            out["warnings"] = json!([format!("{id}: triangle limit reached, fine detail is incomplete. Raise max_tris or use a coarser detail")]);
        }
        Ok(out)
    })
    .arg("id", "string", "物体")
    .opt("wear", "number", "尺寸的 2%", "棱角磨掉多宽(米);0 = 不磨")
    .opt("chips", "number", "按 chip", "每米棱上崩几处;0 = 不崩")
    .opt("chip", "number", "尺寸的 6%", "崩口多大(半径,米;大小不一,偶尔有大的)")
    .opt("cracks", "number", "0", "裂缝铺满多少(0 … 1;0.4 = 断断续续几条)")
    .opt("crack_width", "number", "尺寸的 0.6%", "裂缝半宽(米)")
    .opt("crack_depth", "number", "2.5 × crack_width", "裂缝深(米)")
    .opt("crack_size", "number", "尺寸的 60%", "裂缝之间隔多远(米)")
    .opt("pits", "number", "0", "麻坑的密度(0 … 1)")
    .opt("pit", "number", "尺寸的 1.2%", "麻坑半径(米)")
    .opt("spall", "number", "0", "表层剥落的面积(0 … 1)")
    .opt("spall_depth", "number", "尺寸的 2%", "剥掉多厚(米)")
    .opt("spall_size", "number", "尺寸的 80%", "一片有多大(米)")
    .opt("rough", "number", "0", "整个表面起伏多少米(会全面加密)")
    .opt("rough_size", "number", "尺寸的 12%", "起伏的疏密(米)")
    .opt("detail", "number", "0.6 × wear", "棱、缝附近的三角形边长(米):小 = 精细但多")
    .opt("max_tris", "number", "400000", "至多加到多少三角形")
    .opt("tint", "number", "0.45", "裂缝、坑、崩口的顶点色压暗多少")
    .opt("angle", "number", "28", "折角超过几度算棱")
    .opt("seed", "number", "1", "随机种子")
    .opt("crease", "number", "38", "之后重算法线的硬边门槛")
    .ret("{id: string, verts: number, tris: number, size: [number, number, number], before: number, edges: number, chips: number, detail: number, solid: {closed: boolean, volume: number | null}, warnings?: string[]}")
    .example(r#"{"id": "block", "wear": 0.02, "chips": 3, "chip": 0.05, "cracks": 0.35, "seed": 7}"#);

    reg.command("stone.joints", "砌石缝:在任意网格的表面刻出一层一层错缝的石块(真的凹下去),各块进出一点点、长短不一。圆的东西(塔、井、椭圆外墙)给 around 就沿圆周砌", |ctx, a| {
        let st = stage(ctx);
        let id = args::s(a, "id", "").to_string();
        let ob = st.obj_mut(&id)?;
        let mut m = Sm::new(&ob.mesh, ob.xf);
        let course = args::pos(a, "course", 0.5)?;
        let width = args::pos(a, "width", course * 0.03)?;
        let c = args::floats(a, "around");
        let o = Joints { course, block: args::pos(a, "block", course * 2.0)?, vary: args::f(a, "vary", 0.5).clamp(0.0, 0.9), width, depth: args::f(a, "depth", width * 1.5), uneven: args::f(a, "uneven", width * 0.6), detail: args::pos(a, "detail", width * 0.6)?, base: args::f(a, "base", 0.0), around: (c.len() == 2).then(|| [c[0], c[1]]), seed: args::u(a, "seed", 1), limit: m.pos.len().max(args::u(a, "max_tris", 1_000_000) as usize / 2), tint: args::f(a, "tint", 0.5).clamp(0.0, 1.0) };
        stone::joints(&mut m, &o);
        ob.mesh = m.mesh(args::f(a, "crease", 38.0));
        ob.xf = Xf::ID;
        let mut out = crate::cmd_mesh::brief(&id, &ob.mesh);
        if m.pos.len() >= o.limit {
            out["warnings"] = json!([format!("{id}: triangle limit reached, some joints are missing. Raise max_tris or use a coarser width / detail; for large walls a material grid is cheaper")]);
        }
        Ok(out)
    })
    .arg("id", "string", "物体")
    .opt("course", "number", "0.5", "一层多高(米)")
    .opt("block", "number", "2 × course", "石块平均多长(米)")
    .opt("vary", "number", "0.5", "长短差多少(0 … 0.9)")
    .opt("width", "number", "course 的 3%", "缝的半宽(米)")
    .opt("depth", "number", "1.5 × width", "缝深(米)")
    .opt("uneven", "number", "0.6 × width", "各块进出差多少(米)")
    .opt("base", "number", "0", "第一层从哪个高度(y)起")
    .opt("around", "[number, number]", "无", "沿圆周砌:圆心的 [x, z]")
    .opt("detail", "number", "0.6 × width", "缝附近的三角形边长(米)")
    .opt("max_tris", "number", "1000000", "至多加到多少三角形")
    .opt("tint", "number", "0.5", "缝里的顶点色压暗多少")
    .opt("seed", "number", "1", "随机种子")
    .opt("crease", "number", "38", "之后重算法线的硬边门槛")
    .ret("{id: string, verts: number, tris: number, size: [number, number, number], warnings?: string[]}")
    .example(r#"{"id": "tower", "course": 0.4, "block": 0.9, "around": [0, 0]}"#);

    reg.command("stone.break", "断开:用一个粗糙的断面把物体切掉一截(断墙、断柱、残缺的边、劈开的石头)。normal 指向被切掉的那一侧;给 course 断面就按砖石的层一级一级参差着断。结果照样封闭", |ctx, a| {
        let st = stage(ctx);
        let id = args::s(a, "id", "").to_string();
        let ob = st.obj(&id)?;
        let mut m = ob.mesh.clone();
        m.transform(ob.xf);
        let mat = args::s(a, "mat", m.mats.first().map_or("default", |s| s.as_str())).to_string();
        let c = cutter(&m, a, &mat)?;
        let crease = args::f(a, "crease", 40.0);
        let into = args::s(a, "into", "").to_string();
        let cut = |op| crate::boolean::boolean(&format!("Breaking {id}"), &m, &c, op, crease);
        if !into.is_empty() {
            let off = cut(crate::boolean::Op::Intersect)?;
            st.objs.insert(into.clone(), Obj::new(off));
        }
        let r = cut(crate::boolean::Op::Subtract)?;
        if r.nt() == 0 {
            return Err(ApiError::bad_args("Everything was cut away").hint("normal points to the side to remove; at is a point on the cut"));
        }
        let ob = st.obj_mut(&id)?;
        (ob.mesh, ob.xf) = (r, Xf::ID);
        let mut out = crate::cmd_mesh::brief(&id, &ob.mesh);
        out["solid"] = crate::cmd_mesh::solid(&ob.mesh);
        Ok(out)
    })
    .arg("id", "string", "物体(封闭的实体)")
    .arg("at", "[number, number, number]", "断面过哪一点")
    .opt("normal", "[number, number, number]", "[1, 0, 0]", "断面朝哪:指向被切掉的那一侧")
    .opt("rough", "number", "断面短边的 5%", "断面起伏多少米")
    .opt("course", "number", "0", "砖石一层多高(米):断面按层参差;0 = 整块石头那样断")
    .opt("block", "number", "1.8 × course", "参差的进退有多大(米)")
    .opt("detail", "number", "断面的 1/90", "断面的格子(米)")
    .opt("mat", "string", "物体原来的第一种材质", "断面用什么材质(露出来的新茬)")
    .opt("into", "string", "无", "切下来的那块另存成哪个物体")
    .opt("seed", "number", "1", "随机种子")
    .opt("crease", "number", "40", "之后重算法线的硬边门槛")
    .ret("{id: string, verts: number, tris: number, size: [number, number, number], solid: {closed: boolean, volume: number | null}}")
    .example(r#"{"id": "wall", "at": [2, 0, 0], "normal": [1, 0.3, 0], "course": 0.3, "mat": "rubble"}"#);

    crate::cmd_mesh::placed(reg.command("stone.rock", "石头:一块带劈裂面的天然石头(碎石、落石、假山、垫脚石)。封闭的实体;几块不同 seed 的做原型,crowd 撒开就看不出重复", |ctx, a| {
        let r = mul(args::v3(a, "size", [1.0; 3])?, 0.5);
        if r.iter().any(|x| *x <= 0.0) {
            return Err(args::bad("size", "must be positive", &a["size"]));
        }
        let seed = args::u(a, "seed", 1);
        let n = args::u(a, "facets", 12).min(64);
        let big = r[0].max(r[1]).max(r[2]);
        let planes = (0..n).map(|i| {
            let z = 1.0 - 2.0 * (i as f32 + h01(i as i32, 1, 1, seed)) / n as f32;
            let t = 2.399_963 * i as f32 + h01(i as i32, 2, 2, seed) * 1.5;
            let k = fm::sqrtf((1.0 - z * z).max(0.0));
            ([k * fm::cosf(t), z, k * fm::sinf(t)], 0.62 + 0.3 * h01(i as i32, 3, 3, seed))
        }).collect();
        let s = Rock { planes, r, rough: args::f(a, "rough", big * 0.035).max(0.0), freq: args::f(a, "freq", 2.4 / big), seed, slope: 0.0 };
        let s = Rock { slope: 1.6 * big / r[0].min(r[1]).min(r[2]) + s.rough * s.freq * 3.0, ..s };
        let h = args::pos(a, "detail", big / 18.0)?;
        if big / h > 400.0 {
            return Err(args::bad("detail", "is too fine (at most 1/400 of the radius)", &a["detail"]));
        }
        let ext = add(r, [s.rough * 2.0; 3]);
        let mut g = vox::iso(mul(ext, -1.0), ext, h, &s);
        vox::settle(&mut g, 2, &s);
        let mut m = Mesh::new();
        let k = m.mat(args::s(a, "mat", "default"));
        g.pos.iter().for_each(|p| { m.push(*p, Y, [0.0; 2], [255; 4]); });
        g.tris.iter().for_each(|t| m.push_tri(t[0], t[1], t[2], k));
        normals::auto(&mut m, args::f(a, "crease", 32.0));
        crate::cmd_mesh::add(ctx, a, m)
    })
    .arg("id", "string", "物体名(已有就接进去)")
    .opt("size", "number | [number, number, number]", "1", "长宽高(米)")
    .opt("facets", "number", "12", "劈裂面几个(0 = 卵石)")
    .opt("rough", "number", "尺寸的 1.7%", "表面起伏(米)")
    .opt("freq", "number", "按尺寸", "起伏每米几个")
    .opt("detail", "number", "半径的 1/18", "格子边长(米)")
    .opt("crease", "number", "32", "折角超过几度算硬边")
    .opt("seed", "number", "1", "随机种子"))
    .example(r#"{"id": "rock1", "size": [0.8, 0.5, 0.6], "seed": 4, "mat": "stone"}"#);
}
