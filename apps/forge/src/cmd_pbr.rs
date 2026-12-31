use crate::args;
use crate::color::{lut, to_byte};
use crate::stage::{Stage, Tex, stage};
use engine_api::{ApiError, Registry, Value, json};
use engine_core_mesh::v::*;
use std::sync::Arc;

pub struct Maps {
    pub n: usize,
    pub m: usize,
    pub h: Vec<f32>,
    pub c: Vec<V3>,
    pub r: Vec<f32>,
    pub metal: Vec<f32>,
    pub way: Vec<f32>,
}

fn blur(v: &[f32], n: usize, m: usize, r: usize) -> Vec<f32> {
    let pass = |v: &[f32], n: usize, m: usize| -> Vec<f32> {
        let rows = crate::par::rows_if(n * m > 40_000, m as u32, &|y| {
            let l = &v[y as usize * n..(y as usize + 1) * n];
            let r = r.min(n / 2 - 1);
            let mut s: f64 = (0..=2 * r).map(|i| l[(i + n - r) % n] as f64).sum();
            (0..n).map(|x| { let o = (s / (2 * r + 1) as f64) as f32; s += l[(x + r + 1) % n] as f64 - l[(x + n - r) % n] as f64; o }).collect::<Vec<_>>()
        });
        crate::par::rows_if(n * m > 40_000, n.div_ceil(64) as u32, &|b| {
            let (from, to) = (b as usize * 64, (b as usize * 64 + 64).min(n));
            let mut t = vec![0f32; (to - from) * m];
            rows.iter().enumerate().for_each(|(y, l)| l[from..to].iter().enumerate().for_each(|(x, k)| t[x * m + y] = *k));
            t
        }).concat()
    };
    let once = |v: &[f32]| pass(&pass(v, n, m), m, n);
    once(&once(v))
}

pub fn store(st: &mut Stage, id: &str, k: &Maps, tile: [f32; 2], relief: f32, ao: f32) {
    let (n, m) = (k.n, k.m);
    let low = blur(&k.h, n, m, (n / 40).max(2));
    let tight = blur(&k.h, n, m, (n / 170).max(1));
    let (dx, dy) = (relief / (tile[0] / n as f32), relief / (tile[1] / m as f32));
    let rows = crate::par::rows_if(n * m > 40_000, m as u32, &|y| {
        let y = y as usize;
        (0..n).map(|x| {
            let at = |i: usize, j: usize| k.h[(j % m) * n + i % n];
            let i = y * n + x;
            let gx = (at(x + 1, y) - at(x + n - 1, y)) * 0.5 * dx;
            let gy = (at(x, y + 1) - at(x, y + m - 1)) * 0.5 * dy;
            let nn = norm([-gx, gy, 1.0]);
            let e = |v: f32| ((v * 0.5 + 0.5) * 255.0 + 0.5) as u8;
            let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            let cav = (1.0 - (((low[i] - k.h[i]) * 1.3).max(0.0) + ((tight[i] - k.h[i]) * 1.6).max(0.0)) * ao).clamp(0.15, 1.0);
            let c = mul(k.c[i], 0.55 + 0.45 * cav);
            ([to_byte(c[0]), to_byte(c[1]), to_byte(c[2]), 255], [e(nn[0]), e(nn[1]), e(nn[2]), 255], [q(k.r[i]), k.way.get(i).map_or(128, |w| q(*w)), q(cav), q(k.metal[i])], { let g = q(k.h[i]); [g, g, g, 255] })
        }).collect::<Vec<_>>()
    });
    let mut out = [Tex::new(n as u32, m as u32, true), Tex::new(n as u32, m as u32, false), Tex::new(n as u32, m as u32, false), Tex::new(n as u32, m as u32, false)];
    let pick: [fn(&([u8; 4], [u8; 4], [u8; 4], [u8; 4])) -> [u8; 4]; 4] = [|p| p.0, |p| p.1, |p| p.2, |p| p.3];
    crate::team::scope(|s| for (t, f) in out.iter_mut().zip(pick) {
        let rows = &rows;
        s.spawn(move || t.px.chunks_exact_mut(4).zip(rows.iter().flatten()).for_each(|(x, p)| x.copy_from_slice(&f(p))));
    });
    for (t, name) in out.into_iter().zip(["base", "normal", "data", "height"]) {
        st.texs.insert(format!("{id}.{name}"), Arc::new(t));
    }
    let mut mt = st.mat(id);
    (mt.base, mt.base_tex, mt.normal_tex, mt.data_tex) = ([1.0; 4], Some(format!("{id}.base")), Some(format!("{id}.normal")), Some(format!("{id}.data")));
    for p in ["surf.rough_map", "surf.metal", "surf.normal"] {
        mt.put(p, 1.0);
    }
    st.mats.insert(id.to_string(), mt);
    st.tiles.insert(id.to_string(), tile);
}

const RET: &str = "{id: string, tile: number, size: [number, number], textures: string[]}";

fn done(id: &str, tile: f32, n: usize, m: usize) -> Value {
    let names = ["base", "normal", "data", "height"].map(|k| format!("{id}.{k}"));
    json!({"id": id, "tile": tile, "size": [n, m], "textures": names})
}

fn seamless(m: &mut Maps, band: f32) {
    let go = |n: usize, m: usize, f: &mut dyn FnMut(usize, usize, usize, f32)| {
        let b = ((n as f32 * band) as usize).clamp(2, n / 2);
        for y in 0..m {
            for x in 0..b {
                f(y, x, n - b + x, (x as f32 + 0.5) / b as f32);
            }
        }
        n - b
    };
    let lum: Vec<f32> = m.c.iter().map(|c| 0.3 * c[0] + 0.6 * c[1] + 0.1 * c[2]).collect();
    let (w, h) = (m.n, m.m);
    let blend = |a: f32, b: f32, t: f32| { let k = ((t - 0.5) * 2.4 + (b - a) * 2.0 * (1.0 - (t * 2.0 - 1.0).abs()) + 0.5).clamp(0.0, 1.0); k * k * (3.0 - 2.0 * k) };
    let mut put: Vec<(usize, usize, f32)> = Vec::new();
    let nw = go(w, h, &mut |y, x, o, t| put.push((y * w + x, y * w + o, blend(lum[y * w + o], lum[y * w + x], t))));
    let mix = |m: &mut Maps, put: &[(usize, usize, f32)]| for &(i, j, k) in put {
        m.c[i] = lerp(m.c[j], m.c[i], k);
        m.h[i] = m.h[j] + (m.h[i] - m.h[j]) * k;
        m.r[i] = m.r[j] + (m.r[i] - m.r[j]) * k;
        m.metal[i] = m.metal[j] + (m.metal[i] - m.metal[j]) * k;
    };
    mix(m, &put);
    let lum: Vec<f32> = m.c.iter().map(|c| 0.3 * c[0] + 0.6 * c[1] + 0.1 * c[2]).collect();
    put.clear();
    let nh = go(h, w, &mut |x, y, o, t| put.push((y * w + x, o * w + x, blend(lum[o * w + x], lum[y * w + x], t))));
    mix(m, &put);
    let cut = |v: &[f32]| -> Vec<f32> { (0..nh).flat_map(|y| v[y * w..y * w + nw].to_vec()).collect() };
    (m.h, m.r, m.metal) = (cut(&m.h), cut(&m.r), cut(&m.metal));
    m.c = (0..nh).flat_map(|y| m.c[y * w..y * w + nw].to_vec()).collect();
    (m.n, m.m) = (nw, nh);
}

fn from_image(st: &mut Stage, a: &Value) -> Result<Value, ApiError> {
    let id = args::s(a, "id", "").to_string();
    let t = match st.texs.get(args::s(a, "tex", "")) {
        Some(t) => t.as_ref().clone(),
        None => {
            let path = args::path(a, "path")?;
            let bytes = std::fs::read(&path).map_err(|e| crate::cmd_io::io_err("read image", &path, e))?;
            let im = crate::imgfile::decode(&bytes, &path).map_err(|e| ApiError::new("bad_file", e).with("path", path.display().to_string()))?;
            Tex { w: im.w, h: im.h, px: im.px, srgb: true }
        }
    };
    let t = crate::imgfile::shrink(t, args::u(a, "size", 2048).clamp(64, 8192));
    let (n, m) = (t.w as usize, t.h as usize);
    if n < 32 || m < 32 {
        return Err(ApiError::bad_args(format!("图太小:{n} × {m}")));
    }
    let lut = lut();
    let mut c: Vec<V3> = t.px.chunks_exact(4).map(|p| [lut[p[0] as usize], lut[p[1] as usize], lut[p[2] as usize]]).collect();
    let luma = |c: &[V3]| -> Vec<f32> { c.iter().map(|c| engine_core_base::fm::sqrtf(0.3 * c[0] + 0.6 * c[1] + 0.1 * c[2])).collect() };
    let flat = args::f(a, "flatten", 0.7).clamp(0.0, 1.0);
    if flat > 0.0 {
        let l = luma(&c);
        let low = blur(&l, n, m, n / 6);
        let mean = l.iter().sum::<f32>() / l.len() as f32;
        for (c, lo) in c.iter_mut().zip(&low) {
            let k = (mean / lo.max(0.02)).clamp(0.4, 2.5);
            *c = mul(*c, 1.0 + (k * k - 1.0) * flat).map(|x| x.min(1.0));
        }
    }
    let l = luma(&c);
    let bands: Vec<Vec<f32>> = [n / 256, n / 90, n / 32, n / 11].iter().map(|r| blur(&l, n, m, (*r).max(1))).collect();
    let dir = if args::b(a, "invert", false) { -1.0 } else { 1.0 };
    let detail = args::f(a, "detail", 0.5).clamp(0.0, 1.0);
    let w = [0.7 * detail, 0.6 + 0.4 * detail, 1.0, 1.3 - detail * 0.6];
    let mut h: Vec<f32> = (0..n * m).map(|i| {
        let d = [l[i] - bands[0][i], bands[0][i] - bands[1][i], bands[1][i] - bands[2][i], bands[2][i] - bands[3][i]];
        d.iter().zip(w).map(|(d, w)| d * w).sum::<f32>() * dir
    }).collect();
    let sd = engine_core_base::fm::sqrtf(h.iter().map(|x| x * x).sum::<f32>() / h.len() as f32).max(1e-4);
    h.iter_mut().for_each(|x| *x = (0.5 + *x / sd * 0.16).clamp(0.0, 1.0));
    let r = args::floats(a, "rough");
    let (r0, r1) = (r.first().copied().unwrap_or(0.65), r.get(1).or(r.first()).copied().unwrap_or(0.95));
    let rough = h.iter().map(|x| r1 + (r0 - r1) * x).collect();
    let metal = args::f(a, "metal", 0.0).clamp(0.0, 1.0);
    let mut k = Maps { n, m, metal: vec![metal; n * m], way: Vec::new(), h, c, r: rough };
    if args::b(a, "seamless", true) {
        seamless(&mut k, args::f(a, "band", 0.2).clamp(0.02, 0.5));
    }
    let tile = args::pos(a, "tile", 1.0)?;
    let ty = tile * k.m as f32 / k.n as f32;
    store(st, &id, &k, [tile, ty], args::f(a, "relief", tile * 0.012).max(0.0), args::f(a, "ao", 0.8).max(0.0));
    Ok(done(&id, tile, k.n, k.m))
}

pub fn register(reg: &mut Registry) {
    reg.command("tex.from_image", "从一张图(照片、AI 生的材质图)推出一整套材质:先抹掉大块的明暗不匀(flatten),再从明暗推高度、法线、粗糙、凹处,边上融成无缝,挂好成同名材质。正对着拍、光线均匀的图最好", |ctx, a| from_image(stage(ctx), a))
        .arg("id", "string", "材质名(也是四张贴图名的开头)")
        .opt("path", "string", "无", "图片文件(PNG / JPG …);和 tex 二选一")
        .opt("tex", "string", "无", "已经读进来的贴图名")
        .opt("tile", "number", "1", "这张图横着是多少米")
        .opt("size", "number", "2048", "最长边至多多少像素")
        .opt("seamless", "boolean", "true", "边上融成无缝(图会小一圈);false = 原样(招牌、画、已经无缝的图)")
        .opt("band", "number", "0.2", "融边占图的几成")
        .opt("flatten", "number", "0.7", "抹掉大块明暗不匀的程度(0 … 1)")
        .opt("relief", "number", "tile 的 1.2%", "高低差多少米")
        .opt("detail", "number", "0.5", "高度偏细节(1)还是偏大块(0)")
        .opt("invert", "boolean", "false", "亮的地方是凹的")
        .opt("rough", "number | [number, number]", "[0.65, 0.95]", "粗糙度:[高处, 低处]")
        .opt("metal", "number", "0", "金属度")
        .opt("ao", "number", "0.8", "凹处压暗多少")
        .ret(RET)
        .example(r#"{"id": "wall", "path": "art/old_wall.jpg", "tile": 2.5}"#);
}
