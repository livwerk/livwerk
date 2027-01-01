use crate::args;
use engine_api::{ApiError, Registry, Value, json};

fn load(a: &Value, key: &str) -> Result<(u32, u32, Vec<u8>), ApiError> {
    let p = args::path(a, key)?;
    let bytes = std::fs::read(&p).map_err(|e| crate::cmd_io::io_err("read image", &p, e))?;
    let im = engine_assets::img::decode(&bytes).map_err(|e| ApiError::new("bad_file", format!("{}: {e}", p.display())))?;
    Ok((im.width, im.height, im.data))
}

fn diff(x: &(u32, u32, Vec<u8>), y: &(u32, u32, Vec<u8>)) -> Value {
    let (mut s2, mut s1, mut mx, mut off) = (0f64, 0f64, 0f64, 0usize);
    let n = (x.0 * x.1) as usize;
    for i in 0..n {
        let mut big = false;
        for c in 0..3 {
            let d = (x.2[i * 4 + c] as f64 - y.2[i * 4 + c] as f64).abs() / 255.0;
            s2 += d * d;
            s1 += d;
            mx = mx.max(d);
            big |= d > 2.5 / 255.0;
        }
        off += big as usize;
    }
    let rmse = (s2 / (n * 3) as f64).sqrt();
    json!({"rmse": rmse, "mean_abs": s1 / (n * 3) as f64, "max": mx, "differ_share": off as f64 / n as f64, "psnr": if rmse > 0.0 { -20.0 * rmse.log10() } else { f64::INFINITY }})
}

pub fn register(reg: &mut Registry) {
    reg.command("img.compare", "两张图(PNG / JPG,一样大)差多少:颜色(0 … 1,按存下来的字节比)的均方根差、平均绝对差、最大差、差得看得出的像素占几成、峰值信噪比。给了 ref 再分别量 a、b 离 ref 多远(对着一张很多采样的参考图比噪点和偏差)", |_, a| {
        let x = load(a, "a")?;
        let y = load(a, "b")?;
        if (x.0, x.1) != (y.0, y.1) {
            return Err(ApiError::bad_args(format!("The images differ in size: {} × {} and {} × {}", x.0, x.1, y.0, y.1)));
        }
        let mut out = json!({"size": [x.0, x.1], "a_b": diff(&x, &y), "same_bytes": x.2 == y.2});
        if a["ref"].is_string() {
            let r = load(a, "ref")?;
            if (r.0, r.1) != (x.0, x.1) {
                return Err(ApiError::bad_args("The reference image differs in size from a and b"));
            }
            out["a_ref"] = diff(&x, &r);
            out["b_ref"] = diff(&y, &r);
        }
        Ok(out)
    })
    .arg("a", "string", "一张图")
    .arg("b", "string", "另一张图")
    .opt("ref", "string", "无", "参考图")
    .ret("{size: [number, number], same_bytes: boolean, a_b: {rmse: number, mean_abs: number, max: number, differ_share: number, psnr: number}, a_ref?: object, b_ref?: object}")
    .readonly()
    .example(r#"{"a": "gpu.png", "b": "cpu.png", "ref": "cpu_4096.png"}"#);
}
