use engine_api::ApiError;
use std::collections::HashMap;

fn bad(e: impl Into<String>) -> ApiError {
    ApiError::new("bad_file", e)
}

#[derive(Clone, Debug)]
pub struct Field {
    pub name: String,
    pub ty: usize,
    pub ptr: bool,
    pub count: usize,
    pub off: usize,
    pub size: usize,
}

#[derive(Clone, Debug)]
pub struct Struct {
    pub ty: usize,
    pub size: usize,
    pub fields: Vec<Field>,
}

impl Struct {
    pub fn field(&self, name: &str) -> Option<&Field> {
        self.fields.iter().find(|f| f.name == name)
    }
}

#[derive(Default)]
pub struct Dna {
    pub types: Vec<String>,
    pub tlen: Vec<usize>,
    pub structs: Vec<Struct>,
    by_type: HashMap<String, usize>,
}

impl Dna {
    pub fn find(&self, ty: &str) -> Option<usize> {
        self.by_type.get(ty).copied()
    }
    pub fn type_name(&self, st: usize) -> &str {
        self.structs.get(st).and_then(|s| self.types.get(s.ty)).map_or("", String::as_str)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Block {
    pub code: [u8; 4],
    pub old: u64,
    pub sdna: usize,
    pub nr: usize,
    pub start: usize,
    pub len: usize,
    pub owner: usize,
}

impl Block {
    pub fn code(&self) -> String {
        self.code.iter().take_while(|c| **c != 0).map(|c| *c as char).collect()
    }
}

pub struct Blend {
    pub data: Vec<u8>,
    pub ptr8: bool,
    pub le: bool,
    pub version: u32,
    pub compressed: bool,
    pub format: u32,
    pub dup_addr: usize,
    pub dup_differ: usize,
    dups: HashMap<u64, Vec<usize>>,
    pub blocks: Vec<Block>,
    by_addr: HashMap<u64, usize>,
    by_start: HashMap<usize, u64>,
    pub dna: Dna,
}

pub fn is_blend(bytes: &[u8]) -> bool {
    bytes.starts_with(b"BLENDER") || bytes.starts_with(&[0x28, 0xb5, 0x2f, 0xfd])
}

impl Blend {
    pub fn parse(bytes: &[u8]) -> Result<Blend, ApiError> {
        let compressed = bytes.starts_with(&[0x28, 0xb5, 0x2f, 0xfd]);
        let data = if compressed { crate::blend_unz::unzstd(bytes)? } else { bytes.to_vec() };
        if !data.starts_with(b"BLENDER") || data.len() < 12 {
            return Err(bad("Not a .blend file (it does not start with BLENDER)"));
        }
        let num = |r: std::ops::Range<usize>| data.get(r).filter(|s| s.iter().all(u8::is_ascii_digit)).and_then(|s| std::str::from_utf8(s).ok()).and_then(|s| s.parse::<u32>().ok());
        let (pc, ec) = (data[7], data[8]);
        let (format, ptr8, le, version) = if pc.is_ascii_digit() {
            if num(7..9) != Some(17) || data.get(9) != Some(&b'-') || num(10..12) != Some(1) || data.get(12) != Some(&b'v') {
                return Err(bad("The file header is newer than Blender 5.x and not supported yet").hint("This livwerk reads the 17-byte header used since 5.0 (format version 01)"));
            }
            (1, true, true, num(13..17).ok_or_else(|| bad("Unknown version in the file header"))?)
        } else {
            let ptr8 = match pc {
                b'-' => true,
                b'_' => false,
                _ => return Err(bad("Unknown pointer size in the file header")),
            };
            let le = match ec {
                b'v' => true,
                b'V' => false,
                _ => return Err(bad("Unknown byte order in the file header")),
            };
            (0, ptr8, le, num(9..12).ok_or_else(|| bad("Unknown version in the file header"))?)
        };
        let mut b = Blend { data, ptr8, le, version, compressed, format, dup_addr: 0, dup_differ: 0, dups: HashMap::new(), blocks: Vec::new(), by_addr: HashMap::new(), by_start: HashMap::new(), dna: Dna::default() };
        b.read_blocks()?;
        let dna = b.blocks.iter().find(|k| &k.code == b"DNA1").copied().ok_or_else(|| bad("The structure description (DNA1 block) is missing"))?;
        b.dna = b.read_dna(dna.start, dna.start + dna.len)?;
        for blk in &b.blocks {
            if blk.sdna >= b.dna.structs.len() && &blk.code != b"DNA1" && &blk.code != b"ENDB" {
                return Err(bad(format!("Data block uses structure {}, which the description does not have", blk.sdna)));
            }
        }
        Ok(b)
    }

    fn read_blocks(&mut self) -> Result<(), ApiError> {
        let large = self.format == 1;
        let head = if large { 32 } else if self.ptr8 { 24 } else { 20 };
        let mut at = if large { 17usize } else { 12 };
        loop {
            if at + head > self.data.len() {
                return Err(bad("The file ends inside a data block (no ENDB)"));
            }
            let code: [u8; 4] = self.data[at..at + 4].try_into().unwrap_or([0; 4]);
            let (len, old, sdna, nr);
            if large {
                let pos = |x: u64| usize::try_from(x as i64).map_err(|_| bad("A data block has a negative length or count"));
                sdna = self.u32_at(at + 4)? as usize;
                old = self.u64_at(at + 8)?;
                len = pos(self.u64_at(at + 16)?)?;
                nr = pos(self.u64_at(at + 24)?)?;
            } else {
                len = self.u32_at(at + 4)? as usize;
                old = if self.ptr8 { self.u64_at(at + 8)? } else { self.u32_at(at + 8)? as u64 };
                let p = if self.ptr8 { 16 } else { 12 };
                sdna = self.u32_at(at + p)? as usize;
                nr = self.u32_at(at + p + 4)? as usize;
            }
            let start = at + head;
            if &code == b"ENDB" {
                break;
            }
            let end = start.checked_add(len).filter(|e| *e <= self.data.len()).ok_or_else(|| bad("A data block is longer than the file"))?;
            let idx = self.blocks.len();
            let owner = if &code == b"DATA" { self.blocks.last().map_or(idx, |k| k.owner) } else { idx };
            self.blocks.push(Block { code, old, sdna, nr, start, len, owner });
            if old != 0 {
                match self.by_addr.entry(old) {
                    std::collections::hash_map::Entry::Occupied(_) => self.dups.entry(old).or_default().push(idx),
                    std::collections::hash_map::Entry::Vacant(e) => { e.insert(idx); }
                }
            }
            at = end;
        }
        let mut again: Vec<(usize, u64)> = self.dups.iter().flat_map(|(raw, list)| list.iter().map(|i| (*i, *raw))).collect();
        again.sort_unstable();
        let mut next = 0xB1E0_0000_0000_0000u64;
        for (i, raw) in again {
            let first = self.blocks[self.by_addr[&raw]];
            while self.by_addr.contains_key(&next) {
                next += 1;
            }
            self.by_addr.insert(next, i);
            let k = &mut self.blocks[i];
            k.old = next;
            self.dup_addr += 1;
            if self.data[k.start..k.start + k.len] != self.data[first.start..first.start + first.len] {
                self.dup_differ += 1;
            }
        }
        self.by_start = self.blocks.iter().map(|k| (k.start, k.old)).collect();
        Ok(())
    }

    fn resolve(&self, at: usize, raw: u64) -> u64 {
        let Some(list) = self.dups.get(&raw) else { return raw };
        let Some(ctx) = self.blocks.partition_point(|k| k.start <= at).checked_sub(1).map(|i| self.blocks[i].owner) else { return raw };
        if self.by_addr.get(&raw).is_some_and(|f| self.blocks[*f].owner == ctx) {
            return raw;
        }
        list.iter().find(|i| self.blocks[**i].owner == ctx).map_or(raw, |i| self.blocks[*i].old)
    }

    fn read_dna(&self, mut at: usize, end: usize) -> Result<Dna, ApiError> {
        let tag = |at: usize, t: &[u8]| -> Result<(), ApiError> {
            (self.data.get(at..at + 4) == Some(t)).then_some(()).ok_or_else(|| bad(format!("The structure description lacks {}", String::from_utf8_lossy(t))))
        };
        let base = at;
        let align = |x: usize| base + ((x - base + 3) & !3);
        tag(at, b"SDNA")?;
        tag(at + 4, b"NAME")?;
        let nn = self.u32_at(at + 8)? as usize;
        at += 12;
        let mut names = Vec::with_capacity(nn.min(1 << 16));
        for _ in 0..nn {
            let s = self.cstr_at(at, end)?;
            at += s.len() + 1;
            names.push(s);
        }
        at = align(at);
        tag(at, b"TYPE")?;
        let nt = self.u32_at(at + 4)? as usize;
        at += 8;
        let mut types = Vec::with_capacity(nt.min(1 << 16));
        for _ in 0..nt {
            let s = self.cstr_at(at, end)?;
            at += s.len() + 1;
            types.push(s);
        }
        at = align(at);
        tag(at, b"TLEN")?;
        at += 4;
        let mut tlen = Vec::with_capacity(nt);
        for _ in 0..nt {
            tlen.push(self.u16_at(at)? as usize);
            at += 2;
        }
        at = align(at);
        tag(at, b"STRC")?;
        let ns = self.u32_at(at + 4)? as usize;
        at += 8;
        let psize = if self.ptr8 { 8 } else { 4 };
        let mut dna = Dna { types, tlen, structs: Vec::new(), by_type: HashMap::new() };
        for _ in 0..ns {
            let ty = self.u16_at(at)? as usize;
            let nf = self.u16_at(at + 2)? as usize;
            at += 4;
            let mut fields = Vec::with_capacity(nf);
            let mut off = 0usize;
            for _ in 0..nf {
                let (fty, fname) = (self.u16_at(at)? as usize, self.u16_at(at + 2)? as usize);
                at += 4;
                let raw = names.get(fname).ok_or_else(|| bad("Field name index out of range in the structure description"))?;
                let tl = *dna.tlen.get(fty).ok_or_else(|| bad("Type index out of range in the structure description"))?;
                let (name, ptr, count) = parse_name(raw);
                let size = if ptr { psize } else { tl }.checked_mul(count).ok_or_else(|| bad("Field too large"))?;
                fields.push(Field { name, ty: fty, ptr, count, off, size });
                off += size;
            }
            let want = *dna.tlen.get(ty).ok_or_else(|| bad("Type index out of range in the structure description"))?;
            if off != want {
                return Err(bad(format!("The fields of structure {} add up to {off} bytes, but the type table says {want}", dna.types.get(ty).map_or("?", String::as_str))));
            }
            let idx = dna.structs.len();
            dna.by_type.insert(dna.types[ty].clone(), idx);
            dna.structs.push(Struct { ty, size: off, fields });
        }
        Ok(dna)
    }

    fn cstr_at(&self, at: usize, end: usize) -> Result<String, ApiError> {
        let s = self.data.get(at..end.min(self.data.len())).ok_or_else(|| bad("The structure description runs out of range"))?;
        let n = s.iter().position(|c| *c == 0).ok_or_else(|| bad("Unterminated string in the structure description"))?;
        Ok(String::from_utf8_lossy(&s[..n]).into_owned())
    }

    pub fn u16_at(&self, at: usize) -> Result<u16, ApiError> {
        let b: [u8; 2] = self.data.get(at..at + 2).and_then(|s| s.try_into().ok()).ok_or_else(|| bad("Read out of range"))?;
        Ok(if self.le { u16::from_le_bytes(b) } else { u16::from_be_bytes(b) })
    }
    pub fn u32_at(&self, at: usize) -> Result<u32, ApiError> {
        let b: [u8; 4] = self.data.get(at..at + 4).and_then(|s| s.try_into().ok()).ok_or_else(|| bad("Read out of range"))?;
        Ok(if self.le { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) })
    }
    pub fn u64_at(&self, at: usize) -> Result<u64, ApiError> {
        let b: [u8; 8] = self.data.get(at..at + 8).and_then(|s| s.try_into().ok()).ok_or_else(|| bad("Read out of range"))?;
        Ok(if self.le { u64::from_le_bytes(b) } else { u64::from_be_bytes(b) })
    }
    pub fn f32_at(&self, at: usize) -> Result<f32, ApiError> {
        Ok(f32::from_bits(self.u32_at(at)?))
    }
    pub fn ptr_at(&self, at: usize) -> Result<u64, ApiError> {
        let raw = if self.ptr8 { self.u64_at(at)? } else { self.u32_at(at)? as u64 };
        Ok(self.resolve(at, raw))
    }

    pub fn block_at(&self, addr: u64) -> Option<&Block> {
        if addr == 0 {
            return None;
        }
        self.by_addr.get(&addr).map(|i| &self.blocks[*i])
    }

    pub fn addr_at(&self, start: usize) -> u64 {
        self.by_start.get(&start).copied().unwrap_or(0)
    }

    pub fn view(&self, blk: &Block, k: usize) -> Result<View<'_>, ApiError> {
        let st = &self.dna.structs[blk.sdna];
        let at = blk.start + k * st.size;
        if k >= blk.nr || at + st.size > blk.start + blk.len {
            return Err(bad("Element out of range in a data block"));
        }
        Ok(View { b: self, st: blk.sdna, at })
    }

    pub fn view_as(&self, addr: u64, ty: &str) -> Result<Option<View<'_>>, ApiError> {
        let Some(blk) = self.block_at(addr) else { return Ok(None) };
        let st = self.dna.find(ty).ok_or_else(|| bad(format!("This version has no structure {ty}")))?;
        if self.dna.structs[st].size > blk.len {
            return Err(bad(format!("{ty} is larger than the data block that holds it")));
        }
        Ok(Some(View { b: self, st, at: blk.start }))
    }

    pub fn bytes_at(&self, addr: u64) -> Option<&[u8]> {
        self.block_at(addr).map(|k| &self.data[k.start..k.start + k.len])
    }
}

fn parse_name(raw: &str) -> (String, bool, usize) {
    let ptr = raw.starts_with('*') || raw.starts_with('(');
    let mut count = 1usize;
    let mut rest = raw;
    while let Some(i) = rest.find('[') {
        let j = rest[i..].find(']').map_or(rest.len(), |j| i + j);
        count = count.saturating_mul(rest[i + 1..j].parse::<usize>().unwrap_or(1));
        rest = &rest[j.min(rest.len() - 1) + 1..];
    }
    let base: String = raw.split('[').next().unwrap_or("").chars().filter(|c| *c != '*' && *c != '(' && *c != ')').collect();
    (base, ptr, count)
}

pub use crate::blend_view::View;
