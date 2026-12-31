use engine_core_base::fm;
use engine_jshost::MATH;

pub fn math(op: usize, x: f64, y: f64) -> f64 {
    match MATH.get(op).copied().unwrap_or("") {
        "sin" => fm::sin(x),
        "cos" => fm::cos(x),
        "tan" => fm::tan(x),
        "asin" => fm::asin(x),
        "acos" => fm::acos(x),
        "atan" => fm::atan(x),
        "exp" => fm::exp(x),
        "log" => fm::log(x),
        "tanh" => fm::tanh(x),
        "cbrt" => fm::cbrt(x),
        "atan2" => fm::atan2(x, y),
        "pow" => fm::pow(x, y),
        "sinf" => fm::sinf(x as f32) as f64,
        "cosf" => fm::cosf(x as f32) as f64,
        "tanf" => fm::tanf(x as f32) as f64,
        "asinf" => fm::asinf(x as f32) as f64,
        "acosf" => fm::acosf(x as f32) as f64,
        "atanf" => fm::atanf(x as f32) as f64,
        "expf" => fm::expf(x as f32) as f64,
        "logf" => fm::logf(x as f32) as f64,
        "tanhf" => fm::tanhf(x as f32) as f64,
        "cbrtf" => fm::cbrtf(x as f32) as f64,
        "atan2f" => fm::atan2f(x as f32, y as f32) as f64,
        "powf" => fm::powf(x as f32, y as f32) as f64,
        "std_sinf" => (x as f32).sin() as f64,
        "std_cosf" => (x as f32).cos() as f64,
        "std_atan2f" => (x as f32).atan2(y as f32) as f64,
        "std_asinf" => (x as f32).asin() as f64,
        _ => f64::NAN,
    }
}

pub fn rand(n: f64) -> f64 {
    (engine_core_mesh::noise::hash3(n as i32, 0x51ed, 0x2707, 0x9e37) >> 8) as f64 / 16_777_216.0
}
