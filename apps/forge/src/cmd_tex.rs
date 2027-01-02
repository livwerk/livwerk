use crate::args;
use crate::color;
use crate::stage::{Tex, stage};
use engine_api::{Registry, json};
use engine_core_mesh::noise;

const KINDS: &str = "checker(棋盘格)、stripes(横条)、bricks(砖)、noise(连绵的云状)、cells(一格一格的斑块)、gradient(从上到下渐变)、flat(纯色)";

pub fn register(reg: &mut Registry) {
    reg.command("tex.make", "用代码画一张贴图:两种颜色按花样混。kind:checker、stripes、bricks、noise、cells、gradient、flat", |ctx, a| {
        let id = args::s(a, "id", "");
        let size = args::u(a, "size", 256).clamp(1, 8192);
        let (c0, c1) = (args::color(a, "a", [0.8, 0.8, 0.8, 1.0])?, args::color(a, "b", [0.2, 0.2, 0.2, 1.0])?);
        let (n, seed, kind) = (args::f(a, "n", 8.0).max(1e-3), args::u(a, "seed", 1), args::s(a, "kind", "checker"));
        let srgb = args::b(a, "srgb", true);
        let f: Box<dyn Fn(f32, f32) -> f32> = match kind {
            "checker" => Box::new(move |u, v| (((u * n).floor() as i64 + (v * n).floor() as i64).rem_euclid(2)) as f32),
            "stripes" => Box::new(move |_, v| ((v * n).floor() as i64).rem_euclid(2) as f32),
            "bricks" => Box::new(move |u, v| {
                let row = (v * n).floor();
                let (x, y) = ((u * n * 0.5 + if (row as i64).rem_euclid(2) == 0 { 0.0 } else { 0.5 }).rem_euclid(1.0), (v * n).rem_euclid(1.0));
                if x < 0.04 || y < 0.08 { 1.0 } else { 0.0 }
            }),
            "noise" => Box::new(move |u, v| (0.5 + 0.5 * noise::fbm([u * n, v * n, 0.5], 5, 2.0, 0.5, seed)).clamp(0.0, 1.0)),
            "cells" => Box::new(move |u, v| noise::cells([u * n, v * n, 0.5], seed).2),
            "gradient" => Box::new(|_, v| v),
            "flat" => Box::new(|_, _| 0.0),
            _ => return Err(args::bad("kind", format!("is unknown. Available: {KINDS}"), &a["kind"])),
        };
        let mut t = Tex::new(size, size, srgb);
        for y in 0..size {
            for x in 0..size {
                let k = f((x as f32 + 0.5) / size as f32, (y as f32 + 0.5) / size as f32);
                let c: [f32; 4] = core::array::from_fn(|i| c0[i] + (c1[i] - c0[i]) * k);
                let b = |x: f32| if srgb { color::to_byte(x) } else { (x.clamp(0.0, 1.0) * 255.0 + 0.5) as u8 };
                t.put(x, y, [b(c[0]), b(c[1]), b(c[2]), (c[3].clamp(0.0, 1.0) * 255.0 + 0.5) as u8]);
            }
        }
        stage(ctx).texs.insert(id.to_string(), std::sync::Arc::new(t));
        Ok(json!({"id": id, "size": [size, size]}))
    })
    .arg("id", "string", "贴图名")
    .opt("kind", "string", "\"checker\"", KINDS)
    .opt("size", "number", "256", "边长(像素)")
    .opt("a", "[number, number, number] | string", "浅灰", "第一种颜色")
    .opt("b", "[number, number, number] | string", "深灰", "第二种颜色")
    .opt("n", "number", "8", "花样在整张图上重复几次(噪声类是疏密)")
    .opt("seed", "number", "1", "随机种子(噪声类)")
    .opt("srgb", "boolean", "true", "颜色贴图给 true;当粗糙度这类数据用给 false")
    .ret("{id: string, size: [number, number]}")
    .example(r##"{"id": "tiles", "kind": "bricks", "a": "#9c5a3c", "b": "#d8d0c0", "n": 6}"##);
}
