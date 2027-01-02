use super::Bad;
use std::io::{Read, Seek, SeekFrom};
use super::wire::{R, W, hash};

pub const MAGIC: [u8; 8] = *b"FMESH\r\n\x1a";
pub const MAJOR: u32 = 1;
pub const OLDEST: u32 = 1;
pub const MINOR: u32 = 0;
pub const ALIGN: usize = 256;
const HEAD: usize = 64;
const ENTRY: usize = 64;
const MOST: usize = 256;
const MUST: u16 = 1;

#[derive(Clone)]
pub struct Section {
    pub tag: [u8; 4],
    pub version: u16,
    pub must: bool,
    pub covered: usize,
    pub data: Vec<u8>,
}

impl Section {
    pub fn new(tag: &[u8; 4], must: bool, data: Vec<u8>) -> Section {
        Section { tag: *tag, version: 1, must, covered: data.len(), data }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Entry {
    pub tag: [u8; 4],
    pub version: u16,
    pub must: bool,
    pub at: usize,
    pub len: usize,
    pub covered: usize,
    pub sum: u64,
}

impl Entry {
    pub(super) fn check(&self, data: &[u8]) -> Result<(), Bad> {
        if data.len() != self.len || data.get(..self.covered).map(hash) != Some(self.sum) {
            return Err(Bad::broken(format!("section {}: checksum mismatch", self.name())));
        }
        Ok(())
    }

    pub fn name(&self) -> String {
        String::from_utf8_lossy(&self.tag).into_owned()
    }
}

pub struct Frame<'a> {
    pub major: u32,
    pub minor: u32,
    pub list: Vec<Entry>,
    pub whole: &'a [u8],
}

pub fn write(major: u32, minor: u32, list: &[Section]) -> Vec<u8> {
    let mut table = W::default();
    let mut at = (HEAD + ENTRY * list.len()).next_multiple_of(ALIGN);
    for s in list {
        table.0.extend_from_slice(&s.tag);
        table.u16(s.version);
        table.u16(if s.must { MUST } else { 0 });
        table.u64(at as u64);
        table.u64(s.data.len() as u64);
        table.u64(s.covered as u64);
        table.u64(hash(&s.data[..s.covered]));
        table.pad(ENTRY);
        at = (at + s.data.len()).next_multiple_of(ALIGN);
    }
    let mut out = W::default();
    out.0.extend_from_slice(&MAGIC);
    out.u32(major);
    out.u32(minor);
    out.u64(at as u64);
    out.u64(HEAD as u64);
    out.u32(list.len() as u32);
    out.u32(ENTRY as u32);
    out.u64(hash(&table.0));
    out.u64(0);
    out.u64(hash(&out.0));
    out.0.extend_from_slice(&table.0);
    out.pad(ALIGN);
    for s in list {
        out.0.extend_from_slice(&s.data);
        out.pad(ALIGN);
    }
    out.0
}

pub fn is(b: &[u8]) -> bool {
    b.starts_with(&MAGIC)
}

pub(super) struct Directory {
    pub major: u32,
    pub minor: u32,
    pub len: usize,
    pub list: Vec<Entry>,
}

fn io_error(e: std::io::Error) -> Bad {
    Bad::broken(format!("read failed: {e}"))
}

fn read_at(input: &mut (impl Read + Seek), at: usize, len: usize) -> Result<Vec<u8>, Bad> {
    input.seek(SeekFrom::Start(at as u64)).map_err(io_error)?;
    let mut data = Vec::new();
    data.try_reserve_exact(len).map_err(|_| Bad::broken("needs too much memory to read"))?;
    data.resize(len, 0);
    input.read_exact(&mut data).map_err(io_error)?;
    Ok(data)
}

impl Directory {
    pub(super) fn seek(input: &mut (impl Read + Seek)) -> Result<Self, Bad> {
        let size = input.seek(SeekFrom::End(0)).map_err(io_error)?;
        let head = read_at(input, 0, size.min(HEAD as u64) as usize)?;
        Self::parse(&head, size, |at, len| {
            if len > 1 << 20 {
                return Err(Bad::broken("section table too large"));
            }
            read_at(input, at, len)
        })
    }

    pub(super) fn metadata(input: &mut (impl Read + Seek)) -> impl FnMut(&Entry) -> Result<Vec<u8>, Bad> + '_ {
        let mut room: usize = 128 << 20;
        move |e| {
            room = room.checked_sub(e.len).ok_or_else(|| Bad::broken("metadata too large"))?;
            read_at(input, e.at, e.len)
        }
    }

    fn parse<B: AsRef<[u8]>>(b: &[u8], size: u64, table_bytes: impl FnOnce(usize, usize) -> Result<B, Bad>) -> Result<Self, Bad> {
        if !is(b) {
            return Err(Bad::broken("does not start with FMESH"));
        }
        let mut r = R::new(b.get(8..HEAD).ok_or_else(|| Bad::broken("incomplete file header"))?);
        let (major, minor) = (r.u32()?, r.u32()?);
        if major > MAJOR {
            return Err(Bad::New(major));
        }
        if major < OLDEST {
            return Err(Bad::Old(major));
        }
        let (len, table, count, entry, sum) = (r.size()?, r.size()?, r.u32()? as usize, r.u32()? as usize, r.u64()?);
        r.u64()?;
        if r.u64()? != hash(&b[..HEAD - 8]) {
            return Err(Bad::broken("file header: checksum mismatch"));
        }
        if len as u64 > size {
            return Err(Bad::broken("the file is cut off"));
        }
        if entry < ENTRY || count > MOST {
            return Err(Bad::broken("invalid section table"));
        }
        let bytes = entry.checked_mul(count).filter(|n| table.checked_add(*n).is_some_and(|end| end <= len))
            .ok_or_else(|| Bad::broken("section table out of range"))?;
        let data = table_bytes(table, bytes)?;
        let rows = data.as_ref();
        if hash(rows) != sum {
            return Err(Bad::broken("section table: checksum mismatch"));
        }
        let mut list = Vec::with_capacity(count);
        let file_len = len;
        for row in rows.chunks_exact(entry) {
            let mut r = R::new(row);
            let tag: [u8; 4] = r.take(4)?.try_into().unwrap();
            let (version, flags, at, len, covered, sum) = (r.u16()?, r.u16()?, r.size()?, r.size()?, r.size()?, r.u64()?);
            let ok = at % ALIGN == 0 && covered <= len && at.checked_add(len).is_some_and(|e| e <= file_len);
            if !ok || list.iter().any(|e: &Entry| e.tag == tag) {
                return Err(Bad::broken("a section is out of range or listed twice"));
            }
            list.push(Entry { tag, version, must: flags & MUST != 0, at, len, covered, sum });
        }
        Ok(Self { major, minor, list, len })
    }

    pub(super) fn know(list: &[Entry], tags: &[(&[u8; 4], u16)]) -> Result<(), Bad> {
        match list.iter().find(|e| e.must && !tags.iter().any(|(t, v)| **t == e.tag && e.version <= *v)) {
            Some(e) => Err(Bad::Unknown(e.name(), e.version)),
            None => Ok(()),
        }
    }
}

impl<'a> Frame<'a> {
    pub fn open(b: &'a [u8]) -> Result<Frame<'a>, Bad> {
        let Directory { major, minor, list, len } = Directory::parse(b, b.len() as u64, |at, n| Ok(&b[at..at + n]))?;
        Ok(Frame { major, minor, list, whole: &b[..len] })
    }

    pub fn know(&self, tags: &[(&[u8; 4], u16)]) -> Result<(), Bad> {
        Directory::know(&self.list, tags)
    }

    pub(super) fn range(&self, e: &Entry) -> Result<&'a [u8], Bad> {
        e.at.checked_add(e.len).and_then(|end| self.whole.get(e.at..end)).ok_or_else(|| Bad::broken("section out of range"))
    }

    pub fn body(&self, e: &Entry) -> Result<&'a [u8], Bad> {
        let s = self.range(e)?;
        e.check(s)?;
        Ok(s)
    }

    pub fn find(&self, tag: &[u8; 4]) -> Result<Option<&'a [u8]>, Bad> {
        self.list.iter().find(|e| e.tag == *tag).map(|e| self.body(e)).transpose()
    }

    pub fn need(&self, tag: &[u8; 4]) -> Result<&'a [u8], Bad> {
        self.find(tag)?.ok_or_else(|| Bad::broken(format!("section {} is missing", String::from_utf8_lossy(tag))))
    }
}
