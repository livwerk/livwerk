use crate::blend::View;
use crate::cmd_blend::layers;
use engine_api::ApiError;

fn bad(e: impl Into<String>) -> ApiError {
    ApiError::new("bad_file", e)
}

pub const BOOL: i64 = 0;
pub const INT16_2D: i64 = 2;
pub const INT32: i64 = 3;
pub const FLOAT2: i64 = 6;
pub const FLOAT3: i64 = 7;
pub const POINT: i64 = 0;
pub const EDGE: i64 = 1;
pub const FACE: i64 = 2;
pub const CORNER: i64 = 3;

fn elem(kind: i64) -> Option<usize> {
    Some(match kind {
        0 | 1 => 1,
        2 | 3 | 5 | 9 => 4,
        4 | 6 => 8,
        7 => 12,
        10 | 11 => 16,
        8 => 64,
        _ => return None,
    })
}

fn from_layer(ty: i64) -> Option<i64> {
    Some(match ty {
        50 => 0,
        45 => 1,
        22 => 2,
        11 => 3,
        46 => 4,
        10 => 5,
        49 => 6,
        48 => 7,
        20 => 8,
        17 => 9,
        47 => 10,
        52 => 11,
        _ => return None,
    })
}

pub struct Attr<'a> {
    pub name: String,
    pub kind: i64,
    pub domain: i64,
    data: &'a [u8],
    single: bool,
    le: bool,
    active: bool,
    render: bool,
}

impl Attr<'_> {
    fn at(&self, i: usize, n: usize) -> &[u8] {
        let s = if self.single { 0 } else { i * n };
        &self.data[s..s + n]
    }
    pub fn byte(&self, i: usize) -> u8 {
        self.at(i, 1)[0]
    }
    pub fn u32(&self, i: usize) -> u32 {
        let a: [u8; 4] = self.at(i, 4).try_into().unwrap_or([0; 4]);
        if self.le { u32::from_le_bytes(a) } else { u32::from_be_bytes(a) }
    }
    pub fn f32s<const N: usize>(&self, i: usize) -> [f32; N] {
        let d = self.at(i, 4 * N);
        std::array::from_fn(|k| { let a = [d[4 * k], d[4 * k + 1], d[4 * k + 2], d[4 * k + 3]]; f32::from_bits(if self.le { u32::from_le_bytes(a) } else { u32::from_be_bytes(a) }) })
    }
}

pub fn counts(me: &View) -> Result<[usize; 4], ApiError> {
    let cnt = |names: &[&'static str]| -> Result<usize, ApiError> { me.pick(names).map_or(Ok(0), |n| me.int(n).map(|x| x.max(0) as usize)) };
    Ok([cnt(&["totvert", "verts_num"])?, cnt(&["totedge", "edges_num"])?, cnt(&["totpoly", "faces_num"])?, cnt(&["totloop", "corners_num"])?])
}

pub fn all<'a>(me: &View<'a>) -> Result<Vec<Attr<'a>>, ApiError> {
    let b = me.b;
    let n = counts(me)?;
    let mut out: Vec<Attr<'a>> = Vec::new();
    if me.has("attribute_storage") {
        let st = me.sub("attribute_storage")?;
        let want = st.int("dna_attributes_num")?.max(0) as usize;
        let list = st.array("dna_attributes", "Attribute")?;
        if list.len() < want {
            return Err(bad("attribute_storage holds fewer attributes than it claims"));
        }
        for a in list.into_iter().take(want) {
            let name = a.cstr("name")?.unwrap_or_default();
            let (kind, domain, storage) = (a.int("data_type")?, a.int("domain")?, a.int("storage_type")?);
            let Some(size) = elem(kind) else { continue };
            let Some(count) = usize::try_from(domain).ok().and_then(|d| n.get(d)).copied() else { continue };
            let (data, single) = match storage {
                0 => {
                    let arr = a.deref("data", "AttributeArray")?.ok_or_else(|| bad(format!("Attribute {name} has no data")))?;
                    let d = b.bytes_at(arr.ptr("data")?).unwrap_or(&[]);
                    let rows = arr.int("size")?.max(0) as usize;
                    let single = arr.has("is_single") && arr.int("is_single")? != 0 && d.len() < count * size;
                    if !single && (rows < count || d.len() < count * size) {
                        return Err(bad(format!("Attribute {name} is too short ({rows}, needs {count})")));
                    }
                    (d, single)
                }
                1 => {
                    let one = a.deref("data", "AttributeSingle")?.ok_or_else(|| bad(format!("Attribute {name} has no data")))?;
                    (b.bytes_at(one.ptr("data")?).unwrap_or(&[]), true)
                }
                s => return Err(bad(format!("Attribute {name} uses storage type {s}; only 0 (array) and 1 (single value) are supported"))),
            };
            if single && data.len() < size && count > 0 {
                return Err(bad(format!("The single value of attribute {name} has no data")));
            }
            out.push(Attr { name, kind, domain, data, single, le: b.le, active: false, render: false });
        }
    }
    let doms: [(&[&'static str], i64); 4] = [(&["vdata", "vert_data"], POINT), (&["edata", "edge_data"], EDGE), (&["pdata", "face_data"], FACE), (&["ldata", "corner_data"], CORNER)];
    for (names, domain) in doms {
        let Some(f) = me.pick(names) else { continue };
        let ls = layers(&me.sub(f)?)?;
        let count = n[domain as usize];
        let mut seen: std::collections::HashMap<i64, usize> = std::collections::HashMap::new();
        for (name, ty, l, len) in &ls {
            let Some(kind) = from_layer(*ty) else { continue };
            let size = elem(kind).unwrap_or(1);
            if *len < count * size || out.iter().any(|a| a.domain == domain && a.name == *name) {
                continue;
            }
            let hidden = name.starts_with('.');
            let k = if hidden { usize::MAX } else { let e = seen.entry(*ty).or_insert(0); *e += 1; *e - 1 };
            let idx = |f: &str| l.int(f).map(|x| x.max(0) as usize).unwrap_or(0);
            let data = b.bytes_at(l.ptr("data")?).unwrap_or(&[]);
            out.push(Attr { name: name.clone(), kind, domain, data, single: false, le: b.le, active: k == idx("active"), render: k == idx("active_rnd") });
        }
    }
    Ok(out)
}

pub fn find<'b, 'a>(attrs: &'b [Attr<'a>], domain: i64, name: &str, kind: i64) -> Option<&'b Attr<'a>> {
    attrs.iter().find(|a| a.domain == domain && a.kind == kind && a.name == name)
}

pub fn uvs<'b, 'a>(attrs: &'b [Attr<'a>]) -> Vec<&'b Attr<'a>> {
    attrs.iter().filter(|a| a.domain == CORNER && a.kind == FLOAT2 && !a.name.starts_with('.')).collect()
}

pub fn uv<'b, 'a>(me: &View<'a>, attrs: &'b [Attr<'a>], render: bool) -> Result<Option<&'b Attr<'a>>, ApiError> {
    let ls = uvs(attrs);
    let field = if render { "default_uv_map_attribute" } else { "active_uv_map_attribute" };
    if me.has(field) {
        if let Some(name) = me.cstr(field)? {
            if let Some(a) = ls.iter().find(|a| a.name == name) {
                return Ok(Some(a));
            }
        }
    }
    Ok(ls.iter().find(|a| if render { a.render } else { a.active }).or(ls.first()).copied())
}
