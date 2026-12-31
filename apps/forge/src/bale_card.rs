use engine_assets::mmdzip::Zip;
use std::collections::BTreeSet;

pub(super) const CARD: &str = "author.livwerk.json";
pub(super) const COUNT: usize = 2048;
pub(crate) const LIMIT: u64 = 64 << 20;

fn short(b: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?) as usize)
}

fn long(b: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?) as usize)
}

pub(crate) fn embedded(b: &[u8]) -> Option<Vec<u8>> {
    if b.len() as u64 > LIMIT { return None; }
    let end = b.len().checked_sub(22)?;
    let footer = &b[end..];
    let count = short(footer, 10)?;
    let start = long(footer, 16)?;
    if !footer.starts_with(b"PK\x05\x06\0\0\0\0") || short(footer, 20)? != 0 || !(3..=COUNT).contains(&count)
        || short(footer, 8)? != count || start > end || long(footer, 12)? != end - start { return None; }
    let mut central = &b[start..end];
    let mut local = 0;
    let mut total = 0u64;
    let mut names = BTreeSet::new();
    let mut last = 0;
    let mut card = CARD;
    for i in 0..count {
        let h = central.get(..46)?;
        let len = short(h, 28)?;
        let packed = long(h, 20)?;
        let size = long(h, 24)?;
        total += size as u64;
        if total > LIMIT || len > 1024 || !h.starts_with(b"PK\x01\x02\x14\0\x14\0\0\0\x08\0\0\0\x21\0")
            || h[30..42] != [0; 12] || long(h, 42)? != local { return None; }
        let name = std::str::from_utf8(central.get(46..46 + len)?).ok()?;
        if !name.chars().all(|c| c.is_ascii() || matches!(c, '\u{4e00}'..='\u{9fff}'))
            || name.split('/').any(|s| !crate::describe::cards::leaf(s) || s.contains(['~', '*', '?', '"', '<', '>', '|']))
            || !names.insert(name.to_ascii_lowercase()) { return None; }
        if i == count - 2 && name != "entry.txt" { return None; }
        if i == count - 1 && name == "author.forge.json" { card = "author.forge.json"; }
        if i == count - 1 && (name != card || packed > 128 * 1024 || !(1..=65536).contains(&size)) { return None; }
        let body = b.get(local..start)?;
        if !body.starts_with(b"PK\x03\x04") || body.get(4..30)? != &h[6..32] || body.get(30..30 + len)? != name.as_bytes()
            || packed > body.len() - 30 - len { return None; }
        last = local;
        local += 30 + len + packed;
        central = &central[46 + len..];
    }
    if !central.is_empty() || local != start || names.iter().any(|n| n.match_indices('/').any(|(at, _)| names.contains(&n[..at]))) { return None; }
    let zip = Zip::open(b).ok()?;
    let bytes = zip.read(count - 1).ok()?;
    if bytes.len() != long(b, last + 22)? { return None; }
    let expected = crate::print::zip(&[(card, &bytes)]);
    let head = expected.len().checked_sub(46 + card.len() + 22)?;
    (b[last..start] == expected[..head]).then_some(bytes)
}
