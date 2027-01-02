use crate::args;
use crate::bake::{dilate, raster_with};
use crate::color::to_byte;
use crate::layer_mask::{At, Mask, masks};
use crate::stage::{Mat, Stage, Tex, stage};
use crate::tnoise::sm;
use engine_api::{ApiError, Registry, Value, json};
use engine_core_mesh::noise;
use engine_core_mesh::v::*;
use std::sync::Arc;

struct Layer {
    m: Mat,
    base: Option<Arc<Tex>>,
    normal: Option<Arc<Tex>>,
    data: Option<Arc<Tex>>,
    height: Option<Arc<Tex>>,
    emit: Option<Arc<Tex>>,
    brick: Option<Arc<Tex>>,
    tile: [f32; 2],
    masks: Vec<Mask>,
    mix: f32,
    keep_normal: bool,
    hold: [bool; 2],
    rot: f32,
    uv: bool,
    vary: f32,
    told: Told,
}

#[derive(Clone, Copy)]
struct Told {
    rough: f32,
    map: bool,
    metal: f32,
    emit: V3,
    bump: f32,
}

#[derive(Clone, Copy)]
struct Px {
    c: V3,
    n: V3,
    r: f32,
    m: f32,
    o: f32,
    e: V3,
    h: f32,
}

fn layer(st: &Stage, a: &Value) -> Result<Layer, ApiError> {
    let name = args::s(a, "mat", "");
    let mut m = st.mat(name);
    if !st.mats.contains_key(name) && !name.is_empty() {
        return Err(args::bad("layers", format!("names material {name}, which is not defined yet (look / mat.set)"), a));
    }
    if name.is_empty() && a["color"].is_null() {
        return Err(args::bad("layers", "needs mat (a material name) or color in every layer", a));
    }
    if !a["color"].is_null() {
        let c = args::color(a, "color", m.base)?;
        m.base = if m.base_tex.is_some() { [m.base[0] * c[0], m.base[1] * c[1], m.base[2] * c[2], 1.0] } else { c };
    }
    if let Some(r) = a["rough"].as_f64() {
        m.put("surf.rough", r as f32);
        m.put("surf.rough_map", 0.0);
    }
    if let Some(r) = a["metal"].as_f64() {
        m.put("surf.metal", r as f32);
        if a["rough"].is_number() { m.data_tex = None }
    }
    let t = |n: &Option<String>| n.as_ref().and_then(|n| st.texs.get(n)).cloned();
    let k = st.tiles.get(name).copied().unwrap_or([1.0; 2]);
    let tile = if a["tile"].is_number() { let x = args::pos(a, "tile", 1.0)?; [x, x * k[1] / k[0]] } else { k };
    let told = Told { rough: m.num("surf.rough"), map: m.num("surf.rough_map") > 0.5 && t(&m.data_tex).is_some(), metal: m.num("surf.metal"), emit: m.rgb("surf.emit_rgb"), bump: m.num("surf.normal") };
    Ok(Layer { told, base: t(&m.base_tex), normal: t(&m.normal_tex), data: t(&m.data_tex), emit: t(&m.emit_tex), brick: st.texs.get(&format!("{}.brick", m.base_tex.as_deref().and_then(|t| t.strip_suffix(".base")).unwrap_or(name))).cloned(), height: st.texs.get(&format!("{}.height", m.base_tex.as_deref().and_then(|t| t.strip_suffix(".base")).unwrap_or(name))).cloned(), tile, masks: masks(st, &a["mask"])?, mix: args::f(a, "mix", 1.0).clamp(0.0, 1.0), keep_normal: args::b(a, "tint", false), hold: ["rough", "metal"].map(|k| args::b(a, "only", false) && a[k].is_null()), rot: args::f(a, "rot", 0.0), uv: args::b(a, "uv", false), vary: args::f(a, "vary", 0.5).clamp(0.0, 1.0), m })
}

fn read(t: &Tex, uv: V2) -> [f32; 4] {
    crate::scene::sample(t, uv)
}

impl Layer {
    fn sharp(&mut self, step: f32) {
        let near = self.tile[0].min(self.tile[1]).max(1e-6);
        for t in [&mut self.base, &mut self.normal, &mut self.data, &mut self.emit, &mut self.height, &mut self.brick] {
            if let Some(x) = t.as_ref() {
                let level = (step / near * x.w as f32).log2().round().max(0.0) as u32;
                *t = Some(crate::mip::small(x, level));
            }
        }
    }

    fn plane(&self, uv: V2) -> ([f32; 4], [f32; 4], [f32; 4], f32, V3) {
        let b = self.base.as_ref().map_or([1.0; 4], |t| read(t, uv));
        let n = self.normal.as_ref().map_or([0.5, 0.5, 1.0, 1.0], |t| read(t, uv));
        let d = self.data.as_ref().map_or([1.0; 4], |t| read(t, uv));
        let h = self.height.as_ref().map_or(0.5, |t| read(t, uv)[0]);
        let e = self.emit.as_ref().map_or([1.0; 3], |t| { let x = read(t, uv); [x[0], x[1], x[2]] });
        (b, n, d, h, e)
    }

    fn at(&self, a: &At<'_>) -> Px {
        let Told { rough: rough0, map, metal, emit: e0, bump: ns } = self.told;
        let mut out = Px { c: [0.0; 3], n: [0.0; 3], r: 0.0, m: 0.0, o: 0.0, e: [0.0; 3], h: 0.0 };
        let mut add_in = |uv: V2, w: f32, tu: V3, tv: V3, axis: V3| {
            let (b, n, d, h, e) = self.plane(uv);
            let nn = [(n[0] * 2.0 - 1.0) * ns, (n[1] * 2.0 - 1.0) * ns, 1.0];
            let _ = axis;
            out.c = madd(out.c, [b[0] * self.m.base[0], b[1] * self.m.base[1], b[2] * self.m.base[2]], w);
            out.n = madd(out.n, add(mul(tu, nn[0]), mul(tv, nn[1])), w);
            out.r += w * if map { d[0] } else { rough0 };
            out.m += w * if self.data.is_some() { d[3] * metal } else { metal };
            out.o += w * if self.data.is_some() { d[2] } else { 1.0 };
            out.e = madd(out.e, [e[0] * e0[0], e[1] * e0[1], e[2] * e0[2]], w);
            out.h += w * h;
        };
        if self.uv {
            let (tu, tv) = a.way.unwrap_or_else(|| (perp(a.n), cross(a.n, perp(a.n))));
            add_in(a.uv, 1.0, tu, tv, a.n);
            return out;
        }
        let w3 = a.n.map(|x| { let y = x.abs(); y * y * y * y });
        let s = w3[0] + w3[1] + w3[2];
        let (sn, cs) = (engine_core_base::fm::sinf(rad(self.rot)), engine_core_base::fm::cosf(rad(self.rot)));
        for k in 0..3 {
            let w = w3[k] / s;
            if w < 0.02 {
                continue;
            }
            let (i, j) = [(2, 1), (0, 2), (0, 1)][k];
            let f = if a.n[k] < 0.0 && k != 1 { -1.0 } else { 1.0 };
            let (x, y) = (f * a.p[i], a.p[j]);
            let (tu, tv) = ({ let mut t = [0.0; 3]; t[i] = f; t }, { let mut t = [0.0; 3]; t[j] = 1.0; t });
            let (u, v) = ((x * cs - y * sn) / self.tile[0], -(x * sn + y * cs) / self.tile[1]);
            let (tu, tv) = (sub(mul(tu, cs), mul(tv, sn)), add(mul(tu, sn), mul(tv, cs)));
            if self.vary > 0.0 {
                let q = noise::fbm(mul(a.p, 0.7 / self.tile[0]), 2, 2.0, 0.5, 77 + k as u32) * 6.0;
                let (l, t) = (q.floor(), q - q.floor());
                let o = |i: f32| [noise::perlin([i * 3.17, 0.5, 0.5], 5) * 7.0, noise::perlin([i * 2.71, 9.5, 0.5], 6) * 7.0];
                let (a0, b0) = (o(l), o(l + 1.0));
                let t = sm(0.35, 0.65, t);
                if t < 0.999 { add_in([u + a0[0], v + a0[1]], w * (1.0 - t), tu, tv, a.n) }
                if t > 0.001 { add_in([u + b0[0], v + b0[1]], w * t, tu, tv, a.n) }
            } else {
                add_in([u, v], w, tu, tv, a.n);
            }
        }
        if self.vary > 0.0 {
            let g = 1.0 + self.vary * 0.35 * noise::fbm(mul(a.p, 0.45 / self.tile[0]), 4, 2.0, 0.5, 91);
            out.c = mul(out.c, g);
        }
        out
    }
}

pub fn run(st: &mut Stage, a: &Value) -> Result<Value, ApiError> {
    run_with(st, a, &[])
}

pub fn run_with(st: &mut Stage, a: &Value, trails: &[(usize, f32, crate::drip::Trails)]) -> Result<Value, ApiError> {
    let id = args::s(a, "id", "").to_string();
    let list = a["layers"].as_array().filter(|l| !l.is_empty()).ok_or_else(|| args::bad("layers", "must be a list of layers", &a["layers"]))?;
    let mut layers = list.iter().enumerate().map(|(i, l)| layer(st, l).map_err(|e| e.with("layer", i))).collect::<Result<Vec<_>, _>>()?;
    let size = args::u(a, "size", 2048).clamp(64, 8192);
    let place = st.obj(&id)?.places()[0];
    let into = args::s(a, "into", &id).to_string();
    let mut m = st.obj(&id)?.mesh.clone();
    let keep_uv = args::b(a, "keep_uv", false);
    let mut charts = 0;
    let carry = !keep_uv && layers.iter().any(|l| l.uv);
    if carry {
        m.uv2 = m.uv.clone();
    }
    if !keep_uv {
        let u = crate::fastuv::atlas(&m, false, size, 6, args::f(a, "cone", 70.0));
        (charts, m) = (u.charts, u.mesh);
    }
    let mut w = m.clone();
    w.transform(place);
    let (lo, hi) = w.bounds();
    let diag = dist(lo, hi);
    let (spot, seams) = (w.attr(crate::wear::SPOT), args::b(a, "seams", false));
    let need = |k: u8| layers.iter().any(|l| l.masks.iter().any(|m| m.kind == k));
    let cs = args::f(a, "curve", diag * 0.01).max(1e-6);
    let conv = if need(4) || need(5) { crate::bake2::convexity_even(&w, cs, args::u(a, "curve_smooth", 2)) } else { Vec::new() };
    let aot = if need(6) || args::b(a, "ao", true) {
        let occ: Vec<[V3; 3]> = (0..w.nt()).map(|t| w.tri_pos(t)).collect();
        Some(crate::bake2::ao(&w, &w.uv, &occ, (size / 2).min(2048), 4, args::u(a, "samples", 32).clamp(4, 512), args::f(a, "reach", diag * 0.08)).0)
    } else {
        None
    };
    let reach = |k: u8| layers.iter().flat_map(|l| &l.masks).filter(|m| m.kind == k).map(|m| m.lo.max(m.hi)).fold(0f32, f32::max);
    let rims = [(12, false), (13, true)].map(|(k, hollow)| Some(reach(k).max(if hollow { reach(17) } else { reach(18) * 1.5 + if layers[0].brick.is_some() && reach(18) > 0.0 { 0.4 } else { 0.0 } })).filter(|r| *r > 0.0).map(|r| crate::rims::Rims::new(&w, r, hollow)));
    let cells = raster_with(&w, &w.uv, size, &|_| true);
    let n = size as usize;
    let step = (w.area() as f32 / cells.iter().flatten().count().max(1) as f32).sqrt();
    layers.iter_mut().filter(|l| l.uv).for_each(|l| l.sharp(step));
    layers.iter_mut().flat_map(|l| &mut l.masks).for_each(|m| m.step = step);
    let sharp = args::f(a, "sharp", 0.25).clamp(0.01, 2.0);
    let rows = crate::par::rows(size, &|y| {
        (0..n).map(|x| {
            let c = cells[y as usize * n + x]?;
            let [i0, i1, i2] = w.tri(c.tri as usize);
            let b = [1.0 - c.u - c.v, c.u, c.v];
            let (p, nn) = crate::bake2::at(&w, c);
            let of = if carry { &w.uv2 } else { &w.uv };
            let uv = [0, 1].map(|k| of[i0][k] * b[0] + of[i1][k] * b[1] + of[i2][k] * b[2]);
            let way = crate::scene::frame(&[w.pos[i0], w.pos[i1], w.pos[i2]], &[of[i0], of[i1], of[i2]], nn).map(|(t, b)| (norm_or(t, perp(nn)), norm_or(mul(b, -1.0), Y)));
            let cv = if conv.is_empty() { 0.0 } else { conv[i0] * b[0] + conv[i1] * b[1] + conv[i2] * b[2] };
            let at = At { p, n: nn, uv, cav: (-cv).max(0.0), edge: cv.max(0.0), ao: aot.as_ref().map_or(1.0, |t| read(t, [(x as f32 + 0.5) / n as f32, (y as f32 + 0.5) / n as f32])[0]), rims: [rims[0].as_ref(), rims[1].as_ref()], low: (p[1] - lo[1]) / (hi[1] - lo[1]).max(1e-6), way, wet: Default::default(), spot: spot.map_or(p, |s| { let v = &w.attrs[s].vals; [0, 1, 2].map(|k| v[i0][k] * b[0] + v[i1][k] * b[1] + v[i2][k] * b[2]) }), h: None, brick: layers[0].brick.as_ref().map(|t| { let q = read(t, uv); [q[0], q[1], q[2]] }) };
            let mut o = layers[0].at(&at);
            let at = At { h: (seams && layers[0].height.is_some()).then_some(o.h), ..at };
            for (i, l) in layers.iter().enumerate().skip(1) {
                let drip = trails.iter().find(|t| t.0 == i);
                let at = drip.map_or(at, |t| At { wet: t.2.at(p, t.1), ..at });
                let mut k = l.masks.iter().fold(l.mix, |k, m| if k <= 0.0005 { 0.0 } else { k * m.at(&at) });
                if k <= 0.0005 {
                    continue;
                }
                let mut q = l.at(&at);
                if drip.is_some() {
                    q.c = mul(q.c, at.wet.tone);
                }
                if l.height.is_some() && k < 1.0 {
                    let d = (q.h - o.h) * 0.5 + (k * 2.0 - 1.0);
                    k = sm(-sharp, sharp, d) * k.min(0.25) * 4.0;
                    k = k.min(1.0);
                }
                let f = |a: f32, b: f32| a + (b - a) * k;
                o = Px { c: lerp(o.c, q.c, k), n: if l.keep_normal { o.n } else { lerp(o.n, q.n, k) }, r: if l.hold[0] { o.r } else { f(o.r, q.r) }, m: if l.hold[1] { o.m } else { f(o.m, q.m) }, o: f(o.o, q.o), e: lerp(o.e, q.e, k), h: f(o.h, q.h) };
            }
            let g = norm_or(add(o.n, nn), nn);
            let tp = [w.pos[i0], w.pos[i1], w.pos[i2]];
            let tuv = [w.uv[i0], w.uv[i1], w.uv[i2]];
            let mut e = [0.0, 0.0, 1.0];
            if let Some((tu, bv)) = crate::scene::frame(&tp, &tuv, nn) {
                let up = mul(bv, -1.0);
                let cz = dot(g, nn).max(0.05);
                let d = madd(g, nn, -dot(g, nn));
                let (tt, tb, bb, dt, db) = (dot(tu, tu), dot(tu, up), dot(up, up), dot(d, tu), dot(d, up));
                let det = tt * bb - tb * tb;
                if det.abs() > 1e-12 {
                    e = norm_or([(dt * bb - db * tb) / det, (db * tt - dt * tb) / det, cz], Z);
                }
            }
            let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            let s = |v: f32| (v * 127.5 + 128.0).clamp(0.0, 255.0) as u8;
            Some(([to_byte(o.c[0]), to_byte(o.c[1]), to_byte(o.c[2]), 255], [s(e[0]), s(e[1]), s(e[2]), 255], [q(o.r), 128, q(o.o * (0.35 + 0.65 * at.ao)), q(o.m)], o.e))
        }).collect::<Vec<_>>()
    });
    let peak = rows.iter().flatten().flatten().map(|p| p.3[0].max(p.3[1]).max(p.3[2])).fold(0f32, f32::max);
    let mut out = [Tex::new(size, size, true), Tex::new(size, size, false), Tex::new(size, size, false), Tex::new(size, size, true)];
    let mut cov = vec![false; n * n];
    for (i, p) in rows.into_iter().flatten().enumerate() {
        let Some(p) = p else { continue };
        cov[i] = true;
        out[0].px[i * 4..i * 4 + 4].copy_from_slice(&p.0);
        out[1].px[i * 4..i * 4 + 4].copy_from_slice(&p.1);
        out[2].px[i * 4..i * 4 + 4].copy_from_slice(&p.2);
        let e = p.3.map(|x| to_byte(x / peak.max(1e-6)));
        out[3].px[i * 4..i * 4 + 4].copy_from_slice(&[e[0], e[1], e[2], 255]);
    }
    let covered = cov.iter().filter(|x| **x).count() as f32 / (n * n) as f32;
    let used = if peak > 0.0 { 4 } else { 3 };
    crate::team::scope(|s| out[..used].iter_mut().for_each(|t| { s.spawn(|| dilate(t, &mut cov.clone(), 8)); }));
    let mut mt = Mat { base: [1.0; 4], base_tex: Some(format!("{into}.base")), normal_tex: Some(format!("{into}.normal")), data_tex: Some(format!("{into}.data")), ..Mat::default() };
    ["surf.rough_map", "surf.metal", "surf.normal"].iter().for_each(|k| mt.put(k, 1.0));
    let [b, nr, d, e] = out;
    st.texs.insert(format!("{into}.base"), Arc::new(b));
    st.texs.insert(format!("{into}.normal"), Arc::new(nr));
    st.texs.insert(format!("{into}.data"), Arc::new(d));
    if peak > 0.0 {
        st.texs.insert(format!("{into}.emit"), Arc::new(e));
        mt.emit_tex = Some(format!("{into}.emit"));
        let _ = mt.set("surf.emit_rgb", &[peak; 3]);
    }
    st.mats.insert(into.clone(), mt);
    if carry {
        m.uv2 = Vec::new();
    }
    m.mats = vec![into.clone()];
    m.tri_mat.iter_mut().for_each(|x| *x = 0);
    st.obj_mut(&id)?.mesh = m;
    Ok(json!({"id": id, "mat": into, "size": [size, size], "charts": charts, "covered": covered, "texels_per_m": engine_core_base::fm::sqrtf(covered * (size * size) as f32 / w.area().max(1e-9) as f32)}))
}

pub fn register(reg: &mut Registry) {
    reg.command("bake.layers", "给一个物体叠材质并烘成它独有的一套贴图:底层铺满,上面每层按遮罩露出来(凹处积灰、棱上磨亮、朝上长苔、往下淌水痕、成片剥落),各层三个方向投影(不拉伸、看不出接缝),平铺的重复自动打散,交界按高度咬合。出底色 / 法线 / 粗糙金属遮蔽(有自发光的另出一张),GLB 里别的查看器看到的一样。自动展 UV(原来的 UV 和材质换掉)", |ctx, a| run(stage(ctx), a))
        .arg("id", "string", "物体")
        .arg("layers", "{mat?: string, color?: string | [number, number, number], tile?: number, rot?: number, mix?: number, rough?: number, metal?: number, tint?: boolean, uv?: boolean, vary?: number, mask?: object | object[]}[]", "从底到面的层:mat 材质名;color 染色(没给 mat = 纯色);tile 几米铺一遍;rot 转几度;mix 最多盖多少;rough / metal 盖过材质的;tint = 只染色;vary 打散重复(0 … 1,缺省 0.5);uv = 用物体原来的 UV(要 keep_uv)。mask 一个或几个相乘:{kind, lo, hi, scale, seed, invert, amount}。kind:noise 云状、cells 成块、streaks 竖淌的痕、up / down 朝上 / 朝下的面、height 高度 y、cavity 凹缝、edge 凸棱、ao 遮蔽、tex 一张图、seams 板缝(course 高、block 宽、width 缝半宽、around:[x, z])、plates 每块深浅不同")
        .opt("size", "number", "2048", "贴图边长")
        .opt("into", "string", "物体名", "出来的材质叫什么")
        .opt("keep_uv", "boolean", "false", "用物体现在的 UV(已经展好、不重叠时)")
        .opt("ao", "boolean", "true", "把物体自己的遮蔽烘进去")
        .opt("reach", "number", "对角线的 8%", "遮蔽看多远(米)")
        .opt("samples", "number", "32", "遮蔽每点几条光线")
        .opt("curve", "number", "对角线的 1%", "cavity / edge:曲率半径多少米时到头(小 = 只认尖的棱和窄的缝)")
        .opt("curve_smooth", "number", "2", "cavity / edge:沿网格抹几遍(大 = 晕得宽)")
        .opt("sharp", "number", "0.25", "层与层交界多硬(小 = 硬)")
        .opt("cone", "number", "70", "展 UV:一块里的面至多偏多少度")
        .ret("{id: string, mat: string, size: [number, number], charts: number, covered: number, texels_per_m: number}")
        .example(r##"{"id": "bust", "size": 2048, "layers": [{"mat": "marble"}, {"color": "#5a4a35", "rough": 0.95, "tint": true, "mix": 0.8, "mask": {"kind": "cavity"}}, {"color": "#3d3a33", "tint": true, "mix": 0.5, "mask": {"kind": "streaks", "scale": 8}}]}"##);
}
