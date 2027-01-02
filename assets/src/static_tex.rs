use crate::img::{self, Rgba};
use std::sync::{Arc, Mutex, OnceLock};

type Fetch = Box<dyn Fn() -> Result<Arc<Vec<u8>>, String> + Send + Sync>;

struct Far {
    id: [u64; 2],
    fetch: Fetch,
    got: Mutex<Option<Arc<Vec<u8>>>>,
}

const SMALL: u32 = 256;

pub struct StaticTexture {
    pub name: String,
    pub pre: Option<Arc<crate::ktx2::Blocks>>,
    sizes: Vec<(u32, u32)>,
    src: Option<Arc<Vec<u8>>>,
    far: Option<Far>,
    full: Mutex<Option<Arc<Vec<Rgba>>>>,
    small: OnceLock<Vec<Rgba>>,
}

fn chain(mut w: u32, mut h: u32) -> Vec<(u32, u32)> {
    let mut out = vec![(w, h)];
    while w > 1 || h > 1 {
        (w, h) = ((w / 2).max(1), (h / 2).max(1));
        out.push((w, h));
    }
    out
}

fn vk_of(k: crate::ktx2::BlockKind) -> Option<u32> {
    use crate::ktx2::BlockKind as K;
    match k {
        K::Bc3 => Some(137),
        K::Bc5 => Some(141),
        K::Bc6h => Some(143),
        K::Bc7 => Some(145),
        _ => None,
    }
}

impl StaticTexture {
    pub fn new(name: impl Into<String>, rgba: Rgba) -> StaticTexture {
        StaticTexture { name: name.into(), pre: None, sizes: chain(rgba.width, rgba.height), src: None, far: None, full: Mutex::new(Some(Arc::new(img::mip_chain(rgba)))), small: OnceLock::new() }
    }

    pub fn from_bytes(name: impl Into<String>, bytes: &Arc<Vec<u8>>) -> Result<StaticTexture, String> {
        let pre = if crate::ktx2::is_ktx2(bytes) { crate::ktx2::blocks(bytes)?.map(Arc::new) } else { None };
        if pre.is_none() && crate::ktx2::is_ktx2(bytes) {
            let mut t = StaticTexture::new(name, img::decode(bytes)?);
            t.src = Some(bytes.clone());
            return Ok(t);
        }
        let (w, h) = match &pre {
            Some(b) => (b.width, b.height),
            None => img::size(bytes)?,
        };
        Ok(StaticTexture { name: name.into(), pre, sizes: chain(w, h), src: Some(bytes.clone()), far: None, full: Mutex::new(None), small: OnceLock::new() })
    }

    pub fn far(name: impl Into<String>, size: (u32, u32), id: [u64; 2], fetch: Fetch) -> StaticTexture {
        StaticTexture { name: name.into(), pre: None, sizes: chain(size.0, size.1), src: None, far: Some(Far { id, fetch, got: Mutex::new(None) }), full: Mutex::new(None), small: OnceLock::new() }
    }

    pub fn id(&self) -> Option<[u64; 2]> {
        self.far.as_ref().map(|f| f.id)
    }

    fn unpacked(&self, level: usize) -> Option<Rgba> {
        let b = self.pre.as_ref()?;
        let (w, h) = self.sizes[level];
        crate::ktx2::decode_blocks(vk_of(b.kind)?, w, h, b.levels.get(level)?).ok()
    }

    pub fn sizes(&self) -> &[(u32, u32)] {
        &self.sizes
    }

    pub fn source(&self) -> Option<Arc<Vec<u8>>> {
        self.fetched().ok()
    }

    fn fetched(&self) -> Result<Arc<Vec<u8>>, String> {
        let Some(f) = &self.far else { return self.src.clone().ok_or_else(|| "no original file".to_string()) };
        let mut got = f.got.lock().unwrap();
        if let Some(b) = got.as_ref() {
            return Ok(b.clone());
        }
        Ok(got.insert((f.fetch)()?).clone())
    }

    pub fn pixels(&self) -> Arc<Vec<Rgba>> {
        let mut held = self.full.lock().unwrap();
        if let Some(p) = held.as_ref() {
            return p.clone();
        }
        let (w, h) = self.sizes[0];
        let sized = |im: Rgba| if self.far.is_some() && (im.width, im.height) != (w, h) { Err("the size differs from the recorded one".to_string()) } else { Ok(im) };
        let base = self.fetched().and_then(|b| img::decode(&b)).and_then(sized).unwrap_or_else(|e| {
            eprintln!("Texture {}: {e}", self.name);
            Rgba { width: w, height: h, data: [255, 0, 255, 255].repeat(w as usize * h as usize) }
        });
        held.insert(Arc::new(img::mip_chain(base))).clone()
    }

    pub fn shed(&self) {
        if let Some(f) = &self.far {
            f.got.lock().unwrap().take();
        } else if self.src.is_none() {
            return;
        }
        if let Some(p) = self.full.lock().unwrap().take() {
            self.small.get_or_init(|| tail(&p));
        }
    }

    pub fn keep_small(&self, levels: Vec<Rgba>) {
        if !levels.is_empty() {
            let _ = self.small.set(levels);
        }
    }

    pub fn small(&self) -> &[Rgba] {
        self.small.get_or_init(|| (self.small_from()..self.sizes.len()).map(|l| self.unpacked(l)).collect::<Option<Vec<_>>>().unwrap_or_else(|| tail(&self.pixels())))
    }

    pub fn small_from(&self) -> usize {
        self.sizes.iter().position(|(w, h)| *w.max(h) <= SMALL).unwrap_or(0)
    }

    pub fn bytes(&self) -> usize {
        let full = self.full.lock().unwrap().as_ref().map_or(0, |p| p.iter().map(|m| m.data.len()).sum());
        let small = self.small.get().map_or(0, |p| p.iter().map(|m| m.data.len()).sum());
        let far = self.far.as_ref().and_then(|f| f.got.lock().unwrap().as_ref().map(|b| b.len())).unwrap_or(0);
        full + small + far + self.src.as_ref().map_or(0, |b| b.len()) + self.pre.as_ref().map_or(0, |b| b.levels.iter().map(Vec::len).sum())
    }
}

fn tail(p: &[Rgba]) -> Vec<Rgba> {
    p.iter().filter(|m| m.width.max(m.height) <= SMALL).map(|m| Rgba { width: m.width, height: m.height, data: m.data.clone() }).collect()
}
