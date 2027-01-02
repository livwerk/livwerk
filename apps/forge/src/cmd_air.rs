use crate::args;
use crate::stage::stage;
use engine_api::{ApiError, Registry, Value, json};
use engine_core_base::fm;

pub fn for_web(air: &Value) -> Value {
    let mut out = air.clone();
    for (group, key) in [("sun", "azimuth"), ("wind", "from")] {
        if let Some(x) = air[group][key].as_f64() {
            out[group][key] = json!(-x);
        }
    }
    for at in ["/start/eye/0", "/start/look/0"] {
        if let Some(x) = out.pointer_mut(at) {
            *x = json!(-x.as_f64().unwrap_or(0.0));
        }
    }
    if let Some(l) = out.pointer_mut("/sea/waves").and_then(Value::as_array_mut) {
        l.iter_mut().for_each(|w| if let Some(x) = w[0].as_f64() { w[0] = json!(-x) });
    }
    if let (Some(a), Some(b)) = (air.pointer("/inside/low/0").and_then(Value::as_f64), air.pointer("/inside/high/0").and_then(Value::as_f64)) {
        (out["inside"]["low"][0], out["inside"]["high"][0]) = (json!(-b), json!(-a));
    }
    out
}

fn rgbe(c: [f32; 3]) -> [u8; 4] {
    let top = c[0].max(c[1]).max(c[2]);
    if top < 1e-30 {
        return [0; 4];
    }
    let e = (fm::floorf(fm::logf(top) / core::f32::consts::LN_2) as i32 + 1).clamp(-127, 127);
    let k = 2f32.powi(8 - e);
    let b = c.map(|x| (x.max(0.0) * k).min(255.0) as u8);
    [b[0], b[1], b[2], (e + 128) as u8]
}

pub fn register(reg: &mut Registry) {
    reg.command("air.set", "记下天空、雾、海、风的参数和起始机位(start: eye、look、lens),存 GLB 时写进场景的 extras.livwerk.air", |ctx, a| {
        let st = stage(ctx);
        if a["air"].is_object() {
            st.air = a["air"].clone();
        }
        if a["start"].is_object() && st.air.is_object() {
            st.air["start"] = a["start"].clone();
        }
        Ok(json!({}))
    }).open().inner();

    reg.command("air.dome", "照天空参数算一张全景 HDR(大气散射、云、星),给出太阳的方向和颜色", |_, a| {
        let path = args::path(a, "path")?;
        let air = crate::air::Air::read(&a["air"]);
        let beam = air.beam();
        let sun = air.sun;
        let fresh = !path.exists();
        if fresh {
            let h = args::u(a, "size", 1024).clamp(64, 4096) as usize;
            let w = h * 2;
            let px = crate::gpu::sky(&air, w, h).unwrap_or_else(|_| crate::air_cloud::picture(&crate::air::Sky::new(air), w, h));
            let mut out = format!("#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y {h} +X {w}\n").into_bytes();
            px.iter().for_each(|c| out.extend(rgbe(*c)));
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir).map_err(|e| crate::cmd_io::io_err("create folder", dir, e))?;
            }
            std::fs::write(&path, out).map_err(|e: std::io::Error| -> ApiError { crate::cmd_io::io_err("write sky", &path, e) })?;
        }
        Ok(json!({"path": path.display().to_string(), "fresh": fresh, "sun": {"to": sun, "rgb": beam}}))
    }).open().inner().readonly();
}
