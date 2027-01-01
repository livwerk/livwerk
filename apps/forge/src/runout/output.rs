use super::{Value, Path};
use std::cell::RefCell;
use std::io::Write;
use std::path::PathBuf;

struct Model {
    path: PathBuf,
    mark: Value,
    textures: Option<Value>,
    written: bool,
}

thread_local! {
    static MODEL: RefCell<Option<Model>> = const { RefCell::new(None) };
}

struct Reset(Option<Model>);

impl Drop for Reset {
    fn drop(&mut self) {
        MODEL.replace(self.0.take());
    }
}

pub(super) fn capture<T>(path: &Path, mark: Value, save: impl FnOnce() -> T) -> (T, Option<Value>) {
    let model = Model { path: path.to_owned(), mark, textures: None, written: false };
    let _reset = Reset(MODEL.replace(Some(model)));
    let result = save();
    (result, MODEL.take().filter(|m| m.written).map(|m| m.textures.unwrap_or(Value::Null)))
}

pub(crate) fn write(path: &Path, b: &[u8]) -> std::io::Result<()> {
    MODEL.with_borrow_mut(|slot| {
        let Some(m) = slot.as_mut().filter(|m| m.path == path && b.starts_with(b"glTF") && b.len() >= 20) else {
            return std::fs::write(path, b);
        };
        let (head, rest) = marked(b, &m.mark);
        let mut file = std::fs::File::create(path)?;
        file.write_all(&head)?;
        file.write_all(rest)?;
        m.textures = super::textures(b);
        m.written = true;
        Ok(())
    })
}

pub(super) fn marked<'a>(b: &'a [u8], mark: &Value) -> (Vec<u8>, &'a [u8]) {
    let n = u32::from_le_bytes([b[12], b[13], b[14], b[15]]) as usize;
    let Some(at) = std::str::from_utf8(&b[20..20 + n]).ok().and_then(|s| s.find("\"asset\":{")).map(|i| 20 + i + 9) else { return (Vec::new(), b) };
    let mut j = [&b[20..at], format!("\"extras\":{{\"livwerk\":{mark}}},").as_bytes(), &b[at..20 + n]].concat();
    while j.last() == Some(&b' ') {
        j.pop();
    }
    j.resize(j.len().next_multiple_of(4), b' ');
    let rest = &b[20 + n..];
    let mut out = b[..8].to_vec();
    out.extend(((20 + j.len() + rest.len()) as u32).to_le_bytes());
    out.extend((j.len() as u32).to_le_bytes());
    out.extend(&b[16..20]);
    out.extend(j);
    (out, rest)
}
