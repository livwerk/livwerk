use std::collections::BTreeMap;

pub enum Data {
    F(Vec<f64>),
    I(Vec<i64>),
    S(Vec<String>),
}

pub struct Arr {
    pub shape: Vec<usize>,
    pub data: Data,
}

impl Arr {
    pub fn len(&self) -> usize {
        match &self.data {
            Data::F(v) => v.len(),
            Data::I(v) => v.len(),
            Data::S(v) => v.len(),
        }
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn f32s(&self) -> Option<Vec<f32>> {
        match &self.data {
            Data::F(v) => Some(v.iter().map(|x| *x as f32).collect()),
            Data::I(v) => Some(v.iter().map(|x| *x as f32).collect()),
            Data::S(_) => None,
        }
    }
    pub fn f64s(&self) -> Option<Vec<f64>> {
        match &self.data {
            Data::F(v) => Some(v.clone()),
            Data::I(v) => Some(v.iter().map(|x| *x as f64).collect()),
            Data::S(_) => None,
        }
    }
    pub fn ints(&self) -> Option<&[i64]> {
        match &self.data {
            Data::I(v) => Some(v),
            _ => None,
        }
    }
    pub fn strs(&self) -> Option<&[String]> {
        match &self.data {
            Data::S(v) => Some(v),
            _ => None,
        }
    }
}

fn field<'a>(h: &'a str, key: &str) -> Option<&'a str> {
    let at = h.find(&format!("'{key}'"))? + key.len() + 2;
    Some(h[at..].trim_start().strip_prefix(':')?.trim_start())
}

pub fn npy(raw: &[u8]) -> Result<Arr, String> {
    if raw.len() < 10 || &raw[..6] != b"\x93NUMPY" {
        return Err("不是 .npy(开头不对)".into());
    }
    let (hl, start) = if raw[6] == 1 { (u16::from_le_bytes([raw[8], raw[9]]) as usize, 10) } else { (u32::from_le_bytes([raw[8], raw[9], raw[10], raw[11]]) as usize, 12) };
    let h = std::str::from_utf8(raw.get(start..start + hl).ok_or("头被截断了")?).map_err(|_| "头不是 UTF-8")?;
    let descr = field(h, "descr").and_then(|s| s.strip_prefix('\'')).and_then(|s| s.split('\'').next()).ok_or("头里没有 descr")?;
    if field(h, "fortran_order").is_some_and(|s| s.starts_with("True")) {
        return Err("Fortran 次序的数组不认".into());
    }
    let sh = field(h, "shape").and_then(|s| s.strip_prefix('(')).and_then(|s| s.split(')').next()).ok_or("头里没有 shape")?;
    let shape: Vec<usize> = sh.split(',').map(str::trim).filter(|s| !s.is_empty()).map(|s| s.parse::<usize>()).collect::<Result<_, _>>().map_err(|_| format!("shape 认不得:{sh}"))?;
    let n: usize = shape.iter().product();
    let body = &raw[start + hl..];
    if descr.starts_with('>') {
        return Err(format!("大端的数组不认:{descr}"));
    }
    let kind = descr.trim_start_matches(['<', '|', '=']);
    let (t, w) = kind.split_at(1);
    let w: usize = w.parse().map_err(|_| format!("类型认不得:{descr}"))?;
    let need = if t == "U" { n * w * 4 } else { n * w };
    if body.len() < need {
        return Err(format!("数据不够:要 {need} 字节,只有 {}", body.len()));
    }
    let le = |k: usize| -> u64 { (0..w).fold(0u64, |acc, b| acc | (body[k * w + b] as u64) << (8 * b)) };
    let data = match (t, w) {
        ("f", 4) => Data::F((0..n).map(|k| f32::from_bits(le(k) as u32) as f64).collect()),
        ("f", 8) => Data::F((0..n).map(|k| f64::from_bits(le(k))).collect()),
        ("i", 1 | 2 | 4 | 8) => Data::I((0..n).map(|k| { let s = 64 - 8 * w as u32; ((le(k) << s) as i64) >> s }).collect()),
        ("u", 1 | 2 | 4 | 8) | ("b", 1) => Data::I((0..n).map(|k| le(k) as i64).collect()),
        ("U", _) => Data::S((0..n).map(|k| {
            (0..w).map(|c| { let o = (k * w + c) * 4; u32::from_le_bytes([body[o], body[o + 1], body[o + 2], body[o + 3]]) }).take_while(|c| *c != 0).filter_map(char::from_u32).collect()
        }).collect()),
        _ => return Err(format!("类型不认:{descr}(object / pickle 的数组读不了)")),
    };
    Ok(Arr { shape, data })
}

pub fn read(bytes: &[u8]) -> Result<BTreeMap<String, Arr>, String> {
    let z = engine_assets::mmdzip::Zip::open(bytes)?;
    let mut out = BTreeMap::new();
    for (i, e) in z.entries.iter().enumerate() {
        let name = e.name.strip_suffix(".npy").unwrap_or(&e.name).to_string();
        let raw = z.read(i)?;
        out.insert(name.clone(), npy(&raw).map_err(|x| format!("{name}:{x}"))?);
    }
    Ok(out)
}
