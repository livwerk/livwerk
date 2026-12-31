use super::{ApiError, Registry};
use crate::{Ctx, Value};

#[derive(Clone, Debug, PartialEq)]
pub enum Nums {
    F32(Vec<f32>),
    F64(Vec<f64>),
    I32(Vec<i32>),
}

impl Nums {
    pub fn kind(&self) -> &'static str {
        match self {
            Nums::F32(_) => "f32",
            Nums::F64(_) => "f64",
            Nums::I32(_) => "i32",
        }
    }
    pub fn len(&self) -> usize {
        match self {
            Nums::F32(v) => v.len(),
            Nums::F64(v) => v.len(),
            Nums::I32(v) => v.len(),
        }
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn none() -> Nums {
        Nums::F64(Vec::new())
    }
}

pub fn exact32(v: f32) -> f64 {
    let short = crate::doc::short32(v);
    if (short as f32).to_bits() == v.to_bits() { short } else { v as f64 }
}

pub type BulkFn = fn(&mut Ctx, &Value, Option<Nums>) -> Result<Nums, ApiError>;

#[derive(Clone)]
pub struct Bulk {
    pub name: &'static str,
    pub doc: &'static str,
    pub args: &'static str,
    pub input: &'static str,
    pub output: &'static str,
    pub run: BulkFn,
}

impl Registry {
    pub fn bulk(&mut self, name: &'static str, doc: &'static str, args: &'static str, input: &'static str, output: &'static str, run: BulkFn) {
        assert!(!self.bulks.contains_key(name), "批量口 {name} 登记了两次");
        self.bulks.insert(name, Bulk { name, doc, args, input, output, run });
    }

    pub fn bulks(&self) -> impl Iterator<Item = &Bulk> {
        self.bulks.values()
    }
}

pub fn want_f32(name: &str, input: Option<Nums>) -> Result<Vec<f32>, ApiError> {
    match input {
        Some(Nums::F32(v)) => Ok(v),
        other => Err(wrong(name, "f32", other.as_ref())),
    }
}

pub fn want_f64(name: &str, input: Option<Nums>) -> Result<Vec<f64>, ApiError> {
    match input {
        Some(Nums::F64(v)) => Ok(v),
        other => Err(wrong(name, "f64", other.as_ref())),
    }
}

fn wrong(name: &str, want: &str, got: Option<&Nums>) -> ApiError {
    let got = got.map_or("没交数", Nums::kind);
    ApiError::bad_args(format!("批量口 {name} 要交 {want} 的数(Float{} 的类型化数组),交来的是 {got}", if want == "f32" { "32Array" } else { "64Array" }))
}

pub const BATCH: &str = "bulk.batch";

pub(super) fn run_bulk(bulks: &std::collections::BTreeMap<&'static str, Bulk>, ctx: &mut Ctx, name: &str, args: &Value, input: Option<Nums>) -> Result<Nums, ApiError> {
    if name == BATCH {
        return batch(bulks, ctx, args, input);
    }
    let b = bulks.get(name).ok_or_else(|| ApiError::not_found(format!("没有批量口 {name}")).with("bulks", bulks.keys().copied().collect::<Vec<_>>()))?;
    if input.is_some() && b.input.is_empty() {
        return Err(ApiError::bad_args(format!("批量口 {name} 只读,不收数(用 step.get)")));
    }
    if input.is_none() && b.output.is_empty() {
        return Err(ApiError::bad_args(format!("批量口 {name} 是写的口:要交数(用 step.put)")));
    }
    (b.run)(ctx, args, input)
}

fn batch(bulks: &std::collections::BTreeMap<&'static str, Bulk>, ctx: &mut Ctx, args: &Value, input: Option<Nums>) -> Result<Nums, ApiError> {
    if input.is_some() {
        return Err(ApiError::bad_args(format!("{BATCH} 只读,不收数(用 step.get)")));
    }
    let items = args["items"].as_array().ok_or_else(|| ApiError::bad_args(format!("{BATCH} 要给 items:[{{name, args}}…]")))?;
    let lenient = args["lenient"].as_bool() == Some(true);
    let (mut lens, mut data) = (vec![items.len() as f64], Vec::new());
    for (i, it) in items.iter().enumerate() {
        let name = it["name"].as_str().unwrap_or("");
        if name == BATCH {
            return Err(ApiError::bad_args(format!("{BATCH} 里不能再套 {BATCH}")));
        }
        match run_bulk(bulks, ctx, name, &it["args"], None) {
            Ok(n) => {
                lens.push(n.len() as f64);
                match n {
                    Nums::F32(v) => data.extend(v.iter().map(|x| *x as f64)),
                    Nums::F64(v) => data.extend(v),
                    Nums::I32(v) => data.extend(v.iter().map(|x| *x as f64)),
                }
            }
            Err(_) if lenient => lens.push(-1.0),
            Err(e) => return Err(e.with("item", i)),
        }
    }
    lens.extend(data);
    Ok(Nums::F64(lens))
}
