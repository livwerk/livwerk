use crate::{Ctx, Value};
use serde_json::Map;
use std::collections::BTreeMap;

pub(super) fn pick(v: &Value, paths: &[&[&str]]) -> Value {
    if paths.iter().any(|p| p.is_empty()) {
        return v.clone();
    }
    match v {
        Value::Object(m) => {
            let mut out = Map::new();
            for (k, x) in m {
                let rest: Vec<&[&str]> = paths.iter().filter(|p| p[0] == k.as_str()).map(|p| &p[1..]).collect();
                if !rest.is_empty() {
                    out.insert(k.clone(), pick(x, &rest));
                }
            }
            Value::Object(out)
        }
        Value::Array(a) => Value::Array(a.iter().map(|x| pick(x, paths)).collect()),
        other => other.clone(),
    }
}

#[derive(Default)]
pub struct CallCost {
    pub on: bool,
    pub by: BTreeMap<String, [f64; 4]>,
}

pub(super) fn tick(ctx: &Ctx) -> Option<std::time::Instant> {
    (!cfg!(target_arch = "wasm32") && ctx.try_get::<CallCost>().is_some_and(|c| c.on)).then(std::time::Instant::now)
}

pub(super) fn note(ctx: &mut Ctx, name: &str, at: [Option<std::time::Instant>; 4]) {
    let [Some(a), Some(b), Some(c), Some(d)] = at else { return };
    let us = |x: std::time::Instant, y: std::time::Instant| y.duration_since(x).as_secs_f64() * 1e6;
    if let Some(cost) = ctx.try_get_mut::<CallCost>() {
        let row = cost.by.entry(name.to_string()).or_default();
        (row[0], row[1], row[2], row[3]) = (row[0] + 1.0, row[1] + us(a, b), row[2] + us(b, c), row[3] + us(c, d));
    }
}
