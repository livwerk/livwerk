use crate::args;
use crate::stage::stage;
use crate::tnoise::sm;
use engine_api::{Registry, json};
use engine_core_base::fm;
use engine_core_mesh::noise;
use engine_core_mesh::v::*;

pub fn register(reg: &mut Registry) {
    reg.command("bake.grime", "把旧污刷进顶点色(乘在材质上,不占贴图、不动 UV):遮蔽处发暗、凹缝积灰、檐下的黑垢、往下淌的水痕、朝上的面落灰。平铺材质的大东西、实例化的构件用它最省 —— 光照简单的网页查看器里也立刻有体积感。网格要够密(顶点上才存得下颜色);小物件要细的用 bake.layers", |ctx, a| {
        let st = stage(ctx);
        let id = args::s(a, "id", "").to_string();
        let ob = st.obj(&id)?;
        let mut w = ob.mesh.clone();
        w.transform(ob.places()[0]);
        let (lo, hi) = w.bounds();
        let diag = dist(lo, hi);
        let reach = args::f(a, "reach", diag * 0.15).max(1e-6);
        let n = args::u(a, "samples", 24).clamp(4, 256);
        let mut soup: Vec<[V3; 3]> = (0..w.nt()).map(|t| w.tri_pos(t)).collect();
        for k in args::strs(a, "with") {
            let m = st.obj(&k)?.whole();
            soup.extend((0..m.nt()).map(|t| m.tri_pos(t)));
        }
        let bvh = crate::ray::Bvh::build(&soup);
        let conv = crate::bake2::convexity_even(&w, args::f(a, "curve", diag * 0.015).max(1e-6), 2);
        let c = args::color(a, "color", [0.10, 0.085, 0.065, 1.0])?;
        let k = |key: &str, d: f32| args::f(a, key, d).clamp(0.0, 1.0);
        let (kao, kcav, kst, kshel, kdust) = (k("ao", 0.75), k("cavity", 0.5), k("streaks", 0.35), k("shelter", 0.45), k("dust", 0.0));
        let (scale, seed) = (args::pos(a, "scale", 12.0 / diag.max(1e-6))?, args::u(a, "seed", 1));
        let eps = diag * 1e-4;
        let col: Vec<[f32; 3]> = crate::par::rows(w.nv().div_ceil(1024) as u32, &|r| {
            (r as usize * 1024..((r as usize + 1) * 1024).min(w.nv())).map(|v| {
                let (p, nn) = (w.pos[v], norm_or(w.nrm[v], Y));
                let o = madd(p, nn, eps);
                let (t, b) = { let t = perp(nn); (t, cross(nn, t)) };
                let mut open = 0f32;
                for s in 0..n {
                    let u1 = (s as f32 + 0.5) / n as f32;
                    let ph = 2.399_963 * s as f32 + crate::tnoise::h01(v as i32, 1, 1, 7) * 6.283;
                    let r = fm::sqrtf(u1);
                    let d = norm(add(add(mul(t, r * fm::cosf(ph)), mul(b, r * fm::sinf(ph))), mul(nn, fm::sqrtf(1.0 - u1))));
                    open += bvh.hit(o, d, 0.0, reach).map_or(1.0, |h| (h.t / reach).min(1.0) * 0.6);
                }
                let ao = 1.0 - open / n as f32;
                let wall = sm(0.8, 0.35, nn[1].abs());
                let q = [p[0] * scale, p[1] * scale * 0.07, p[2] * scale];
                let line = sm(0.46, 0.68, 0.5 + 0.7 * noise::fbm(q, 5, 2.0, 0.55, seed));
                let blot = sm(0.35, 0.7, 0.5 + 0.7 * noise::fbm(mul(p, scale * 0.4), 5, 2.0, 0.55, seed + 9));
                let under = if kshel > 0.0 { bvh.hit(madd(o, nn, reach * 0.02), Y, 0.0, reach).map_or(0.0, |h| 1.0 - h.t / reach) } else { 0.0 };
                let m = [kao * sm(0.12, 0.85, ao), kcav * sm(0.05, 0.6, -conv[v]), kst * line * wall, kshel * under * (0.4 + 0.6 * blot), kdust * sm(0.5, 0.95, nn[1]) * blot];
                let f = m.iter().fold(1.0, |f, x| f * (1.0 - x));
                [0, 1, 2].map(|i| c[i] + (1.0 - c[i]) * f)
            }).collect::<Vec<_>>()
        }).into_iter().flatten().collect();
        let mean = col.iter().map(|c| c[1]).sum::<f32>() / col.len().max(1) as f32;
        let ob = st.obj_mut(&id)?;
        for (x, c) in ob.mesh.col.iter_mut().zip(&col) {
            (0..3).for_each(|i| x[i] = (x[i] as f32 * c[i] + 0.5) as u8);
        }
        Ok(json!({"id": id, "verts": col.len(), "mean": mean, "reach": reach}))
    })
    .arg("id", "string", "物体(实例物体刷的是原型,每一份都一样)")
    .opt("color", "[number, number, number] | string", "深褐", "污迹的颜色")
    .opt("ao", "number", "0.75", "遮蔽处发暗多少(0 … 1)")
    .opt("cavity", "number", "0.5", "凹缝积灰多少")
    .opt("shelter", "number", "0.45", "檐下、线脚底下的黑垢多少")
    .opt("streaks", "number", "0.35", "立面上往下淌的水痕多少")
    .opt("dust", "number", "0", "朝上的面落灰多少")
    .opt("reach", "number", "对角线的 15%", "多远以内算遮挡(米)")
    .opt("scale", "number", "12 / 对角线", "痕迹每米几道")
    .opt("curve", "number", "对角线的 1.5%", "凹缝的曲率半径多少米时到头")
    .opt("samples", "number", "24", "每个顶点几条光线")
    .opt("with", "string | string[]", "无", "还有哪些物体挡着")
    .opt("seed", "number", "1", "随机种子")
    .ret("{id: string, verts: number, mean: number, reach: number}")
    .example(r#"{"id": "bay", "ao": 0.8, "streaks": 0.5}"#);
}
