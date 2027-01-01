use crate::{ApiError, Command};
use serde_json::Value;

#[derive(Clone, Copy, Debug)]
pub struct Param {
    pub name: &'static str,
    pub ty: &'static str,
    pub default: Option<&'static str>,
    pub doc: &'static str,
}

fn kind_ok(ty: &str, v: &Value) -> bool {
    let t = ty.trim();
    if t.contains('|') {
        return t.split('|').any(|x| kind_ok(x, v));
    }
    if t.ends_with("[]") || t.starts_with('[') {
        return v.is_array();
    }
    match t {
        "number" => v.is_number(),
        "string" => v.is_string(),
        "boolean" => v.is_boolean(),
        "null" => v.is_null(),
        _ if t.starts_with('{') || t.starts_with("Record<") => v.is_object(),
        _ => true,
    }
}

pub fn check_args(c: &Command, args: &Value) -> Result<(), ApiError> {
    if c.params.is_empty() && !c.strict {
        return Ok(());
    }
    let usage = || c.params.iter().map(|p| if p.default.is_some() { format!("{}?: {}", p.name, p.ty) } else { format!("{}: {}", p.name, p.ty) }).collect::<Vec<_>>().join(", ");
    let empty = serde_json::Map::new();
    let m = match args {
        Value::Null => &empty,
        Value::Object(m) => m,
        _ => return Err(ApiError::bad_args(format!("{} takes one object of arguments", c.name)).with("got", args.clone()).hint(format!("{}({{{}}})", c.name, usage()))),
    };
    for p in &c.params {
        match m.get(p.name) {
            None | Some(Value::Null) if p.default.is_none() => {
                return Err(ApiError::bad_args(format!("{} requires {}", c.name, p.name)).with("param", p.name).with("expected", p.ty).hint(format!("{}({{{}}})", c.name, usage())));
            }
            Some(v) if !v.is_null() && !kind_ok(p.ty, v) => {
                return Err(ApiError::bad_args(format!("{}: {} must be {}, got {v}", c.name, p.name, p.ty)).with("param", p.name).with("expected", p.ty).with("got", v.clone()));
            }
            _ => {}
        }
    }
    if !c.open {
        if let Some(k) = m.keys().find(|k| !c.params.iter().any(|p| p.name == k.as_str())) {
            return Err(ApiError::bad_args(format!("{} has no argument {k}", c.name)).with("param", k.as_str()).hint(format!("Arguments: {}", usage())));
        }
    }
    Ok(())
}

