use crate::blend::{Blend, Field};
use engine_api::ApiError;

fn bad(e: impl Into<String>) -> ApiError {
    ApiError::new("bad_file", e)
}

#[derive(Clone, Copy)]
pub struct View<'a> {
    pub b: &'a Blend,
    pub st: usize,
    pub at: usize,
}

impl<'a> View<'a> {
    pub fn ty(&self) -> &'a str {
        self.b.dna.type_name(self.st)
    }
    pub fn has(&self, name: &str) -> bool {
        self.b.dna.structs[self.st].field(name).is_some()
    }
    fn field(&self, name: &str) -> Result<&'a Field, ApiError> {
        self.b.dna.structs[self.st].field(name).ok_or_else(|| bad(format!("{} has no field {name}", self.ty())))
    }
    pub fn pick(&self, names: &[&'static str]) -> Option<&'static str> {
        names.iter().copied().find(|n| self.has(n))
    }
    fn tyname(&self, f: &Field) -> &'a str {
        self.b.dna.types.get(f.ty).map_or("", String::as_str)
    }
    pub fn int(&self, name: &str) -> Result<i64, ApiError> {
        let f = self.field(name)?;
        let at = self.at + f.off;
        let tl = self.b.dna.tlen[f.ty];
        let signed = !self.tyname(f).starts_with('u');
        Ok(match tl {
            1 => if signed { self.b.data.get(at).map(|x| *x as i8 as i64) } else { self.b.data.get(at).map(|x| *x as i64) }.ok_or_else(|| bad("Read out of range"))?,
            2 => if signed { self.b.u16_at(at)? as i16 as i64 } else { self.b.u16_at(at)? as i64 },
            4 => if signed { self.b.u32_at(at)? as i32 as i64 } else { self.b.u32_at(at)? as i64 },
            8 => self.b.u64_at(at)? as i64,
            _ => return Err(bad(format!("Field {name} is not an integer"))),
        })
    }
    pub fn f32s(&self, name: &str) -> Result<Vec<f32>, ApiError> {
        let f = self.field(name)?;
        if self.tyname(f) != "float" || f.ptr {
            return Err(bad(format!("Field {name} is not a float")));
        }
        (0..f.count).map(|i| self.b.f32_at(self.at + f.off + 4 * i)).collect()
    }
    pub fn f32(&self, name: &str) -> Result<f32, ApiError> {
        Ok(self.f32n(name, 1)?[0])
    }
    pub fn f32n(&self, name: &str, n: usize) -> Result<Vec<f32>, ApiError> {
        let v = self.f32s(name)?;
        if v.len() < n {
            return Err(bad(format!("Field {name} has only {} numbers, needs {n}", v.len())));
        }
        Ok(v)
    }
    pub fn ptr(&self, name: &str) -> Result<u64, ApiError> {
        let f = self.field(name)?;
        if !f.ptr {
            return Err(bad(format!("Field {name} is not a pointer")));
        }
        self.b.ptr_at(self.at + f.off)
    }
    pub fn text(&self, name: &str) -> Result<String, ApiError> {
        let f = self.field(name)?;
        let s = self.b.data.get(self.at + f.off..self.at + f.off + f.size).ok_or_else(|| bad("Read out of range"))?;
        let n = s.iter().position(|c| *c == 0).unwrap_or(s.len());
        Ok(String::from_utf8_lossy(&s[..n]).into_owned())
    }
    pub fn sub(&self, name: &str) -> Result<View<'a>, ApiError> {
        let f = self.field(name)?;
        let ty = self.tyname(f);
        let st = self.b.dna.find(ty).ok_or_else(|| bad(format!("Field {name} is not a structure")))?;
        Ok(View { b: self.b, st, at: self.at + f.off })
    }
    pub fn deref(&self, name: &str, ty: &str) -> Result<Option<View<'a>>, ApiError> {
        self.b.view_as(self.ptr(name)?, ty)
    }
    pub fn cstr(&self, name: &str) -> Result<Option<String>, ApiError> {
        Ok(self.b.bytes_at(self.ptr(name)?).map(|s| String::from_utf8_lossy(&s[..s.iter().position(|c| *c == 0).unwrap_or(s.len())]).into_owned()))
    }
    pub fn array(&self, name: &str, ty: &str) -> Result<Vec<View<'a>>, ApiError> {
        let Some(blk) = self.b.block_at(self.ptr(name)?) else { return Ok(Vec::new()) };
        let st = self.b.dna.find(ty).ok_or_else(|| bad(format!("This version has no structure {ty}")))?;
        let size = self.b.dna.structs[st].size.max(1);
        Ok((0..blk.len / size).map(|k| View { b: self.b, st, at: blk.start + k * size }).collect())
    }

    pub fn list(&self, name: &str, ty: &str, limit: usize) -> Result<Vec<View<'a>>, ApiError> {
        Ok(self.list_at(name, ty, limit)?.into_iter().map(|x| x.1).collect())
    }

    pub fn list_at(&self, name: &str, ty: &str, limit: usize) -> Result<Vec<(&'a str, View<'a>)>, ApiError> {
        let lb = self.sub(name)?;
        let mut out = Vec::new();
        let mut addr = lb.ptr("first")?;
        while addr != 0 {
            let Some(v) = self.b.view_as(addr, ty)? else { break };
            let real = self.b.block_at(addr).map_or("", |k| self.b.dna.type_name(k.sdna));
            out.push((real, v));
            if out.len() > limit {
                return Err(bad(format!("List {name} is too long or loops")));
            }
            addr = v.ptr("next")?;
        }
        Ok(out)
    }
}
