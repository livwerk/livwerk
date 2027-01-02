use serde_json::Value;

#[derive(Clone, Copy)]
pub struct Fnv(pub u64);

impl Default for Fnv {
    fn default() -> Fnv {
        Fnv(0xcbf2_9ce4_8422_2325)
    }
}

impl Fnv {
    pub fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 ^= *b as u64;
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    pub fn hex(&self) -> String {
        format!("{:016x}", self.0)
    }
    pub fn of(bytes: &[u8]) -> String {
        let mut h = Fnv::default();
        h.write(bytes);
        h.hex()
    }
}

fn short32(v: f32) -> f64 {
    let bits = v.to_bits();
    let (ex, m) = ((bits >> 23) & 0xff, (bits & 0x007f_ffff) | 0x0080_0000);
    if ex != 0 {
        let frac_bits = 150 - ex as i32 - m.trailing_zeros() as i32;
        if frac_bits <= 0 {
            if ex < 151 {
                return v as f64;
            }
        } else {
            let mut buf = zmij::Buffer::new();
            let s = buf.format_finite(v);
            let plain = s.find('.').is_some_and(|dot| !s.contains('e') && (s.len() - dot) as i32 != frac_bits);
            if plain && let Ok(x) = s.parse() {
                return x;
            }
        }
    }
    format!("{v}").parse().unwrap_or(v as f64)
}

pub fn num32(v: f32) -> Value {
    if !v.is_finite() {
        return Value::Null;
    }
    let short = short32(v);
    let exact = if (short as f32).to_bits() == v.to_bits() { short } else { v as f64 };
    serde_json::Number::from_f64(exact).map_or(Value::Null, Value::Number)
}

pub fn vec32(v: &[f32]) -> Value {
    Value::Array(v.iter().map(|x| num32(*x)).collect())
}
