use engine_api::{ApiError, Value};
use engine_core_mesh::{V2, V3, Xf};

pub fn bad(key: &str, why: impl Into<String>, v: &Value) -> ApiError {
    ApiError::bad_args(format!("Argument {key} {}", why.into())).with("param", key).with("got", v.clone())
}

pub fn f(a: &Value, key: &str, default: f32) -> f32 {
    a[key].as_f64().map(|x| x as f32).unwrap_or(default)
}

pub fn u(a: &Value, key: &str, default: u32) -> u32 {
    a[key].as_f64().map(|x| if x < 0.0 { 0 } else { x as u32 }).unwrap_or(default)
}

pub fn b(a: &Value, key: &str, default: bool) -> bool {
    a[key].as_bool().unwrap_or(default)
}

pub fn s<'a>(a: &'a Value, key: &str, default: &'a str) -> &'a str {
    a[key].as_str().unwrap_or(default)
}

pub fn pos(a: &Value, key: &str, default: f32) -> Result<f32, ApiError> {
    let x = f(a, key, default);
    if x > 0.0 && x.is_finite() { Ok(x) } else { Err(bad(key, "must be positive", &a[key])) }
}

fn nums<const N: usize>(v: &Value) -> Option<[f32; N]> {
    let arr = v.as_array().filter(|x| x.len() == N)?;
    let mut out = [0f32; N];
    for (i, x) in arr.iter().enumerate() {
        out[i] = x.as_f64()? as f32;
    }
    Some(out)
}

pub fn v3(a: &Value, key: &str, default: V3) -> Result<V3, ApiError> {
    match &a[key] {
        Value::Null => Ok(default),
        Value::Number(n) => Ok([n.as_f64().unwrap_or(0.0) as f32; 3]),
        v => nums::<3>(v).ok_or_else(|| bad(key, "must be [x, y, z] or a number", v)),
    }
}

pub fn color(a: &Value, key: &str, default: [f32; 4]) -> Result<[f32; 4], ApiError> {
    match &a[key] {
        Value::Null => Ok(default),
        Value::String(sx) => {
            let h = sx.trim_start_matches('#');
            let byte = |i: usize| h.get(i..i + 2).and_then(|x| u8::from_str_radix(x, 16).ok());
            match (h.len(), byte(0), byte(2), byte(4)) {
                (6, Some(r), Some(g), Some(bl)) => Ok([crate::color::to_linear(r), crate::color::to_linear(g), crate::color::to_linear(bl), 1.0]),
                _ => Err(bad(key, "color must be \"#rrggbb\" or [r, g, b]", &a[key])),
            }
        }
        v => nums::<4>(v).or_else(|| nums::<3>(v).map(|c| [c[0], c[1], c[2], 1.0])).ok_or_else(|| bad(key, "color must be linear [r, g, b] (0 … 1) or \"#rrggbb\"", v)),
    }
}

pub fn v2s(a: &Value, key: &str, least: usize) -> Result<Vec<V2>, ApiError> {
    let v = &a[key];
    let out: Option<Vec<V2>> = v.as_array().map(|l| l.iter().map(nums::<2>).collect()).unwrap_or(None);
    out.filter(|o| o.len() >= least).ok_or_else(|| bad(key, format!("requires at least {least} [x, y] pairs"), v))
}

pub fn v3s(a: &Value, key: &str, least: usize) -> Result<Vec<V3>, ApiError> {
    let v = &a[key];
    let out: Option<Vec<V3>> = v.as_array().map(|l| l.iter().map(nums::<3>).collect()).unwrap_or(None);
    out.filter(|o| o.len() >= least).ok_or_else(|| bad(key, format!("requires at least {least} [x, y, z] points"), v))
}

pub fn strs(a: &Value, key: &str) -> Vec<String> {
    match &a[key] {
        Value::String(x) => vec![x.clone()],
        Value::Array(l) => l.iter().filter_map(|x| x.as_str().map(str::to_string)).collect(),
        _ => Vec::new(),
    }
}

pub fn floats(a: &Value, key: &str) -> Vec<f32> {
    match &a[key] {
        Value::Number(n) => vec![n.as_f64().unwrap_or(0.0) as f32],
        Value::Array(l) => l.iter().filter_map(|x| x.as_f64().map(|x| x as f32)).collect(),
        _ => Vec::new(),
    }
}

pub fn place(a: &Value) -> Result<Xf, ApiError> {
    Ok(Xf::trs(v3(a, "at", [0.0; 3])?, v3(a, "rot", [0.0; 3])?, v3(a, "scale", [1.0; 3])?))
}

pub fn path(a: &Value, key: &str) -> Result<std::path::PathBuf, ApiError> {
    a[key].as_str().filter(|p| !p.is_empty()).map(std::path::PathBuf::from).ok_or_else(|| bad(key, "must be a file path", &a[key]))
}
