pub const PI: f64 = core::f64::consts::PI;
pub const PIF: f32 = core::f32::consts::PI;

macro_rules! transcendental {
    ($( $(#[$m:meta])* $name:ident / $namef:ident; )*) => {$(
        $(#[$m])*
        #[inline]
        pub fn $name(x: f64) -> f64 {
            libm::$name(x)
        }
        $(#[$m])*
        #[inline]
        pub fn $namef(x: f32) -> f32 {
            libm::$namef(x)
        }
    )*};
}

transcendental! {
    sin / sinf;
    cos / cosf;
    tan / tanf;
    asin / asinf;
    acos / acosf;
    atan / atanf;
    exp / expf;
    log / logf;
    tanh / tanhf;
    cbrt / cbrtf;
}

#[inline]
pub fn atan2(y: f64, x: f64) -> f64 {
    libm::atan2(y, x)
}

#[inline]
pub fn atan2f(y: f32, x: f32) -> f32 {
    libm::atan2f(y, x)
}

#[inline]
pub fn pow(x: f64, y: f64) -> f64 {
    libm::pow(x, y)
}

#[inline]
pub fn powf(x: f32, y: f32) -> f32 {
    libm::powf(x, y)
}

#[inline]
pub fn sqrt(x: f64) -> f64 {
    x.sqrt()
}
#[inline]
pub fn sqrtf(x: f32) -> f32 {
    x.sqrt()
}
#[inline]
pub fn abs(x: f64) -> f64 {
    x.abs()
}
#[inline]
pub fn absf(x: f32) -> f32 {
    x.abs()
}
#[inline]
pub fn floor(x: f64) -> f64 {
    x.floor()
}
#[inline]
pub fn floorf(x: f32) -> f32 {
    x.floor()
}
#[inline]
pub fn ceil(x: f64) -> f64 {
    x.ceil()
}
#[inline]
pub fn ceilf(x: f32) -> f32 {
    x.ceil()
}
#[inline]
pub fn trunc(x: f64) -> f64 {
    x.trunc()
}
#[inline]
pub fn truncf(x: f32) -> f32 {
    x.trunc()
}
#[inline]
pub fn round(x: f64) -> f64 {
    x.round_ties_even()
}
#[inline]
pub fn roundf(x: f32) -> f32 {
    x.round_ties_even()
}

#[inline]
pub fn max(a: f64, b: f64) -> f64 {
    if a != b {
        if !a.is_nan() {
            return if b < a { a } else { b };
        }
        return a;
    }
    if b.is_sign_negative() { a } else { b }
}

#[inline]
pub fn min(a: f64, b: f64) -> f64 {
    if a != b {
        if !a.is_nan() {
            return if a < b { a } else { b };
        }
        return a;
    }
    if a.is_sign_negative() { a } else { b }
}

#[inline]
pub fn maxf(a: f32, b: f32) -> f32 {
    if a != b {
        if !a.is_nan() {
            return if b < a { a } else { b };
        }
        return a;
    }
    if b.is_sign_negative() { a } else { b }
}

#[inline]
pub fn minf(a: f32, b: f32) -> f32 {
    if a != b {
        if !a.is_nan() {
            return if a < b { a } else { b };
        }
        return a;
    }
    if a.is_sign_negative() { a } else { b }
}

#[inline]
pub fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

#[inline]
pub fn clampf(v: f32, lo: f32, hi: f32) -> f32 {
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

#[inline]
pub fn sign(x: f64) -> i32 {
    debug_assert!(!x.is_nan(), "Math.Sign(NaN) 在 C# 里抛 ArithmeticException");
    if x < 0.0 {
        -1
    } else if x > 0.0 {
        1
    } else {
        0
    }
}

#[inline]
pub fn signf(x: f32) -> i32 {
    debug_assert!(!x.is_nan(), "Math.Sign(NaN) 在 C# 里抛 ArithmeticException");
    if x < 0.0 {
        -1
    } else if x > 0.0 {
        1
    } else {
        0
    }
}
