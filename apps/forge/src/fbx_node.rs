#[derive(Clone, Debug)]
pub enum Prop {
    I(i64),
    F(f64),
    S(String),
    B(Vec<u8>),
    Is(Vec<i64>),
    Fs(Vec<f64>),
}

#[derive(Clone, Debug, Default)]
pub struct Node {
    pub name: String,
    pub props: Vec<Prop>,
    pub kids: Vec<Node>,
}

impl Prop {
    pub fn int(&self) -> Option<i64> {
        match self {
            Prop::I(x) => Some(*x),
            Prop::F(x) => Some(*x as i64),
            _ => None,
        }
    }
    pub fn num(&self) -> Option<f64> {
        match self {
            Prop::I(x) => Some(*x as f64),
            Prop::F(x) => Some(*x),
            _ => None,
        }
    }
    pub fn str(&self) -> &str {
        match self {
            Prop::S(s) => s,
            _ => "",
        }
    }
    pub fn floats(&self) -> Vec<f64> {
        match self {
            Prop::Fs(v) => v.clone(),
            Prop::Is(v) => v.iter().map(|x| *x as f64).collect(),
            Prop::F(x) => vec![*x],
            Prop::I(x) => vec![*x as f64],
            _ => Vec::new(),
        }
    }
    pub fn ints(&self) -> Vec<i64> {
        match self {
            Prop::Is(v) => v.clone(),
            Prop::Fs(v) => v.iter().map(|x| *x as i64).collect(),
            Prop::I(x) => vec![*x],
            _ => Vec::new(),
        }
    }
}

impl Node {
    pub fn kid(&self, name: &str) -> Option<&Node> {
        self.kids.iter().find(|k| k.name == name)
    }
    pub fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Node> + 'a {
        self.kids.iter().filter(move |k| k.name == name)
    }
    pub fn val(&self, name: &str) -> Option<&Prop> {
        self.kid(name).and_then(|k| k.props.first())
    }
    pub fn p70(&self, key: &str) -> Option<Vec<f64>> {
        let p = self.kid("Properties70")?.all("P").find(|p| p.props.first().map(|x| x.str()) == Some(key))?;
        Some(p.props.iter().skip(4).filter_map(|x| x.num()).collect())
    }
}

struct R<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> R<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let s = self.b.get(self.i..self.i + n).ok_or("The FBX file ends too early")?;
        self.i += n;
        Ok(s)
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
}

fn array(r: &mut R, size: usize) -> Result<Vec<u8>, String> {
    let (n, enc, clen) = (r.u32()? as usize, r.u32()?, r.u32()? as usize);
    let raw = r.take(clen)?;
    let data = if enc == 1 { miniz_oxide::inflate::decompress_to_vec_zlib(raw).map_err(|e| format!("Cannot decompress an FBX array: {e:?}"))? } else { raw.to_vec() };
    if data.len() < n * size {
        return Err("An FBX array has the wrong length".into());
    }
    Ok(data[..n * size].to_vec())
}

fn prop(r: &mut R) -> Result<Prop, String> {
    let t = r.take(1)?[0];
    let le = |b: &[u8]| -> [u8; 8] { let mut a = [0u8; 8]; a[..b.len()].copy_from_slice(b); a };
    Ok(match t {
        b'Y' => Prop::I(i16::from_le_bytes(r.take(2)?.try_into().unwrap()) as i64),
        b'C' => Prop::I(r.take(1)?[0] as i64),
        b'I' => Prop::I(i32::from_le_bytes(r.take(4)?.try_into().unwrap()) as i64),
        b'F' => Prop::F(f32::from_le_bytes(r.take(4)?.try_into().unwrap()) as f64),
        b'D' => Prop::F(f64::from_le_bytes(r.take(8)?.try_into().unwrap())),
        b'L' => Prop::I(i64::from_le_bytes(le(r.take(8)?))),
        b'f' => Prop::Fs(array(r, 4)?.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap()) as f64).collect()),
        b'd' => Prop::Fs(array(r, 8)?.chunks_exact(8).map(|c| f64::from_le_bytes(c.try_into().unwrap())).collect()),
        b'l' => Prop::Is(array(r, 8)?.chunks_exact(8).map(|c| i64::from_le_bytes(c.try_into().unwrap())).collect()),
        b'i' => Prop::Is(array(r, 4)?.chunks_exact(4).map(|c| i32::from_le_bytes(c.try_into().unwrap()) as i64).collect()),
        b'b' => Prop::Is(array(r, 1)?.iter().map(|x| *x as i64).collect()),
        b'S' => {
            let n = r.u32()? as usize;
            Prop::S(String::from_utf8_lossy(r.take(n)?).into_owned())
        }
        b'R' => {
            let n = r.u32()? as usize;
            Prop::B(r.take(n)?.to_vec())
        }
        x => return Err(format!("Unknown FBX property type {:?}", x as char)),
    })
}

fn node(r: &mut R, wide: bool, depth: u32) -> Result<Option<Node>, String> {
    if depth > 64 {
        return Err("The FBX nodes are nested too deeply".into());
    }
    let (end, n, _len) = if wide { (r.u64()? as usize, r.u64()? as usize, r.u64()?) } else { (r.u32()? as usize, r.u32()? as usize, r.u32()? as u64) };
    let nl = r.take(1)?[0] as usize;
    if end == 0 {
        return Ok(None);
    }
    let name = String::from_utf8_lossy(r.take(nl)?).into_owned();
    let mut out = Node { name, props: Vec::with_capacity(n), kids: Vec::new() };
    for _ in 0..n {
        out.props.push(prop(r)?);
    }
    if end > r.b.len() {
        return Err("An FBX node runs out of range".into());
    }
    while r.i < end {
        match node(r, wide, depth + 1)? {
            Some(k) => out.kids.push(k),
            None => break,
        }
    }
    r.i = end;
    Ok(Some(out))
}

pub fn parse(b: &[u8]) -> Result<(u32, Node), String> {
    if !b.starts_with(b"Kaydara FBX Binary") || b.len() < 27 {
        return Err("Not a binary FBX file (text FBX is not supported)".into());
    }
    let mut r = R { b, i: 23 };
    let ver = r.u32()?;
    let wide = ver >= 7500;
    let mut root = Node::default();
    while r.i < b.len() {
        match node(&mut r, wide, 0)? {
            Some(k) => root.kids.push(k),
            None => break,
        }
    }
    Ok((ver, root))
}
