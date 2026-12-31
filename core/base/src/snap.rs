use crate::sn::{Quat, V3};
use crate::{CoreError, CoreResult};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapKind {
    F32,
    F64,
    Int,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SnapItem {
    pub key: String,
    pub kind: SnapKind,
    pub values: Vec<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snap {
    pub items: Vec<SnapItem>,
}

impl Snap {
    pub fn new() -> Snap {
        Snap::default()
    }

    pub fn put(&mut self, key: &str, kind: SnapKind, values: Vec<f64>) {
        self.items.retain(|i| i.key != key);
        self.items.push(SnapItem { key: key.to_string(), kind, values });
    }

    pub fn put_f32(&mut self, key: &str, v: &[f32]) {
        self.put(key, SnapKind::F32, v.iter().map(|x| *x as f64).collect());
    }

    pub fn put_f64(&mut self, key: &str, v: &[f64]) {
        self.put(key, SnapKind::F64, v.to_vec());
    }

    pub fn put_int(&mut self, key: &str, v: &[i64]) {
        self.put(key, SnapKind::Int, v.iter().map(|x| *x as f64).collect());
    }

    pub fn has(&self, key: &str) -> bool {
        self.items.iter().any(|i| i.key == key)
    }

    pub fn get(&self, key: &str, len: Option<usize>) -> CoreResult<&[f64]> {
        let it = self.items.iter().find(|i| i.key == key).ok_or_else(|| CoreError::data(format!("快照里没有 {key}")))?;
        if let Some(n) = len {
            if it.values.len() != n {
                return Err(CoreError::data(format!("快照的 {key} 有 {} 个数,当前配置要 {n} 个(快照是另一份配置的?)", it.values.len())));
            }
        }
        Ok(&it.values)
    }

    pub fn f32s(&self, key: &str, len: Option<usize>) -> CoreResult<Vec<f32>> {
        Ok(self.get(key, len)?.iter().map(|x| *x as f32).collect())
    }

    pub fn ints(&self, key: &str, len: Option<usize>) -> CoreResult<Vec<i64>> {
        Ok(self.get(key, len)?.iter().map(|x| *x as i64).collect())
    }
}

#[derive(Default)]
pub struct SnapW(pub Vec<f32>);

impl SnapW {
    pub fn f(&mut self, x: f32) -> &mut SnapW {
        self.0.push(x);
        self
    }
    pub fn b(&mut self, x: bool) -> &mut SnapW {
        self.0.push(if x { 1.0 } else { 0.0 });
        self
    }
    pub fn v3(&mut self, v: V3) -> &mut SnapW {
        self.0.extend_from_slice(&[v.x, v.y, v.z]);
        self
    }
    pub fn quat(&mut self, q: Quat) -> &mut SnapW {
        self.0.extend_from_slice(&[q.x, q.y, q.z, q.w]);
        self
    }
}

pub struct SnapR<'a> {
    pub data: &'a [f32],
    pub at: usize,
}

impl<'a> SnapR<'a> {
    pub fn new(data: &'a [f32]) -> SnapR<'a> {
        SnapR { data, at: 0 }
    }
    pub fn f(&mut self) -> f32 {
        let x = self.data[self.at];
        self.at += 1;
        x
    }
    pub fn b(&mut self) -> bool {
        self.f() != 0.0
    }
    pub fn v3(&mut self) -> V3 {
        V3::new(self.f(), self.f(), self.f())
    }
    pub fn quat(&mut self) -> Quat {
        Quat::new(self.f(), self.f(), self.f(), self.f())
    }
}
