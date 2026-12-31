use crate::blend::View;
use engine_api::ApiError;
use serde_json::{Value, json};

pub fn props(group: &View, depth: usize) -> Result<Vec<(String, Value)>, ApiError> {
    let b = group.b;
    let mut out = Vec::new();
    for p in group.sub("data")?.list("group", "IDProperty", 100_000)? {
        let d = p.sub("data")?;
        let val_at = d.at + b.dna.structs[d.st].field("val").map_or(0, |f| f.off);
        let v = match p.int("type")? {
            0 => json!(d.cstr("pointer")?),
            1 => json!(d.int("val")?),
            2 => json!(b.f32_at(val_at)?),
            8 => json!(f64::from_bits(b.u64_at(val_at)?)),
            10 => json!(d.int("val")? & 0xff != 0),
            6 if depth > 0 => Value::Object(props(&p, depth - 1)?.into_iter().collect()),
            _ => Value::Null,
        };
        out.push((p.text("name")?, v));
    }
    Ok(out)
}

pub fn nodes_modifier(m: &View) -> Result<Option<(String, Vec<(String, Value)>)>, ApiError> {
    let b = m.b;
    let Some(nm) = b.view_as(b.addr_at(m.at), "NodesModifierData")? else { return Ok(None) };
    let group = nm.deref("node_group", "bNodeTree")?.map(|t| crate::cmd_blend::id_name(&t)).transpose()?.unwrap_or_default();
    let settings = nm.sub("settings")?;
    let ps = match settings.deref("properties", "IDProperty")? {
        Some(g) => props(&g, 2)?,
        None => Vec::new(),
    };
    Ok(Some((group, ps)))
}
