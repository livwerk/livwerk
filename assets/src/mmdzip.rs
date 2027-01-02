use std::sync::OnceLock;

const SJIS: (usize, usize) = (60, 189);
const GBK: (usize, usize) = (126, 191);

fn tables() -> &'static [u16] {
    static T: OnceLock<Vec<u16>> = OnceLock::new();
    T.get_or_init(|| {
        let raw = miniz_oxide::inflate::decompress_to_vec(include_bytes!("data/cjk_names.bin")).unwrap_or_default();
        raw.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect()
    })
}

pub fn decode(raw: &[u8], gbk: bool) -> Option<String> {
    let (t, mut out, mut i) = (tables(), String::with_capacity(raw.len()), 0);
    while i < raw.len() {
        let a = raw[i] as usize;
        if a < 0x80 {
            out.push(a as u8 as char);
            i += 1;
            continue;
        }
        if !gbk && (0xA1..=0xDF).contains(&a) {
            out.push(char::from_u32(0xFF61 + (a - 0xA1) as u32)?);
            i += 1;
            continue;
        }
        let b = *raw.get(i + 1)? as usize;
        let at = if gbk {
            ((0x81..=0xFE).contains(&a) && (0x40..=0xFE).contains(&b)).then(|| SJIS.0 * SJIS.1 + (a - 0x81) * GBK.1 + (b - 0x40))?
        } else {
            let lead = if (0x81..=0x9F).contains(&a) { a - 0x81 } else { (0xE0..=0xFC).contains(&a).then(|| a - 0xE0 + 31)? };
            (0x40..=0xFC).contains(&b).then(|| lead * SJIS.1 + (b - 0x40))?
        };
        out.push(char::from_u32(*t.get(at).filter(|c| **c != 0)? as u32)?);
        i += 2;
    }
    Some(out)
}

pub struct Entry {
    pub name: String,
    pub alt: String,
    method: u16,
    csize: usize,
    usize_: usize,
    local: usize,
}

pub struct Zip<'a> {
    bytes: &'a [u8],
    pub entries: Vec<Entry>,
}

fn u16_at(b: &[u8], o: usize) -> Option<usize> {
    Some(u16::from_le_bytes(b.get(o..o + 2)?.try_into().ok()?) as usize)
}

fn u32_at(b: &[u8], o: usize) -> Option<usize> {
    Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?) as usize)
}

pub fn is_zip(bytes: &[u8]) -> bool {
    bytes.starts_with(b"PK\x03\x04")
}

pub fn norm(path: &str) -> String {
    path.replace('\\', "/").trim_start_matches("./").to_lowercase()
}

impl<'a> Zip<'a> {
    pub fn open(bytes: &'a [u8]) -> Result<Zip<'a>, String> {
        let bad = || "The ZIP is damaged or not supported (encrypted, split and ZIP64 files are not)".to_string();
        let end = (0..bytes.len().saturating_sub(21)).rev().take(70000).find(|o| bytes[*o..].starts_with(b"PK\x05\x06")).ok_or_else(bad)?;
        let (count, mut o) = (u16_at(bytes, end + 10).ok_or_else(bad)?, u32_at(bytes, end + 16).ok_or_else(bad)?);
        let mut entries = Vec::with_capacity(count);
        for _ in 0..count {
            if !bytes.get(o..).is_some_and(|b| b.starts_with(b"PK\x01\x02")) {
                return Err(bad());
            }
            let g16 = |k: usize| u16_at(bytes, o + k).ok_or_else(bad);
            let g32 = |k: usize| u32_at(bytes, o + k).ok_or_else(bad);
            let (method, csize, usize_, nlen, elen, clen, local) = (g16(10)? as u16, g32(20)?, g32(24)?, g16(28)?, g16(30)?, g16(32)?, g32(42)?);
            let raw = bytes.get(o + 46..o + 46 + nlen).ok_or_else(bad)?;
            let (name, alt) = match std::str::from_utf8(raw) {
                Ok(s) => (s.to_string(), s.to_string()),
                Err(_) => match (decode(raw, false), decode(raw, true)) {
                    (Some(a), Some(b)) => (a, b),
                    (Some(a), None) | (None, Some(a)) => (a.clone(), a),
                    (None, None) => (String::from_utf8_lossy(raw).into_owned(), String::from_utf8_lossy(raw).into_owned()),
                },
            };
            entries.push(Entry { name, alt, method, csize, usize_, local });
            o += 46 + nlen + elen + clen;
        }
        Ok(Zip { bytes, entries })
    }

    pub fn read(&self, i: usize) -> Result<Vec<u8>, String> {
        let e = &self.entries[i];
        let bad = || format!("Cannot read {} in the ZIP", e.name);
        let (nlen, elen) = (u16_at(self.bytes, e.local + 26).ok_or_else(bad)?, u16_at(self.bytes, e.local + 28).ok_or_else(bad)?);
        let at = e.local + 30 + nlen + elen;
        let data = self.bytes.get(at..at + e.csize).ok_or_else(bad)?;
        match e.method {
            0 => Ok(data.to_vec()),
            8 => miniz_oxide::inflate::decompress_to_vec_with_limit(data, e.usize_.max(1)).map_err(|_| bad()),
            m => Err(format!("{} in the ZIP uses compression {m}, which is not supported (only stored and deflate)", e.name)),
        }
    }

    pub fn find(&self, path: &str) -> Option<usize> {
        self.find_in(None, path)
    }

    pub fn find_in(&self, base: Option<usize>, path: &str) -> Option<usize> {
        let files = || self.entries.iter().enumerate().filter(|(_, e)| !e.name.ends_with('/'));
        let read = |e: &Entry, alt: bool| norm(if alt { &e.alt } else { &e.name });
        let wants: Vec<String> = [false, true].iter().map(|alt| norm(&format!("{}{path}", base.map_or(String::new(), |b| read(&self.entries[b], *alt).rsplit_once('/').map_or(String::new(), |d| format!("{}/", d.0)))))).collect();
        let full = [false, true].into_iter().find_map(|alt| files().find(|(_, e)| read(e, alt) == wants[alt as usize]));
        full.or_else(|| {
            let last = norm(path).rsplit('/').next().unwrap_or("").to_string();
            [false, true].into_iter().find_map(|alt| files().find(|(_, e)| read(e, alt).rsplit('/').next() == Some(last.as_str())))
        })
        .map(|(i, _)| i)
    }
}
