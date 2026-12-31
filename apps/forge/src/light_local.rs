use engine_api::{ApiError, Value, json, num32, vec32};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Local {
    pub position: [f32; 3],
    pub target: Option<[f32; 3]>,
    pub range: f32,
    pub radius: f32,
    pub cone: f32,
    pub soft: f32,
    pub shadow: bool,
}

const NEW: Local = Local { position: [0.0; 3], target: None, range: 6.0, radius: 0.05, cone: 0.0, soft: 0.0, shadow: true };

fn point(v: &Value, key: &str) -> Result<Option<[f32; 3]>, ApiError> {
    let x = &v[key];
    if x.is_null() {
        return Ok(None);
    }
    let c: Vec<f32> = x.as_array().into_iter().flatten().filter_map(Value::as_f64).filter(|n| n.is_finite()).map(|n| n as f32).collect();
    match (x.as_array().map(Vec::len), c.len()) {
        (Some(3), 3) => Ok(Some([c[0], c[1], c[2]])),
        _ => Err(ApiError::bad_args(format!("{key} 要是三个数 [x, y, z](米)")).with("param", key).with("given", x.clone())),
    }
}

pub fn read(v: &Value, was: Option<Local>) -> Result<Option<Local>, ApiError> {
    if v["position"].as_bool() == Some(false) {
        return Ok(None);
    }
    let Some(position) = point(v, "position")?.or(was.map(|l| l.position)) else {
        return match ["target", "range", "radius", "cone", "soft", "shadow"].iter().find(|k| !v[**k].is_null()) {
            Some(k) => Err(ApiError::bad_args(format!("{k} 是局部灯的参数:要先给 position(灯在哪)")).with("param", *k)),
            None => Ok(None),
        };
    };
    let base = was.unwrap_or(NEW);
    let num = |key: &str, d: f32, lo: f32, hi: f32| -> Result<f32, ApiError> {
        match v[key].as_f64() {
            None if v[key].is_null() => Ok(d),
            Some(x) if (lo as f64..=hi as f64).contains(&x) => Ok(x as f32),
            _ => Err(ApiError::bad_args(format!("{key} 要在 {lo} 到 {hi} 之间")).with("param", key).with("given", v[key].clone())),
        }
    };
    let target = if v["target"].as_bool() == Some(false) { None } else { point(v, "target")?.or(base.target) };
    let shadow = match &v["shadow"] {
        Value::Null => base.shadow,
        Value::Bool(b) => *b,
        x => return Err(ApiError::bad_args("shadow 要是 true / false").with("param", "shadow").with("given", x.clone())),
    };
    Ok(Some(Local { position, target, range: num("range", base.range, 0.3, 100.0)?, radius: num("radius", base.radius, 0.001, 2.0)?, cone: num("cone", base.cone, 0.0, 75.0)?, soft: num("soft", base.soft, 0.0, 1.0)?, shadow }))
}

impl Local {
    pub fn put(&self, out: &mut Value) {
        out["position"] = vec32(&self.position);
        if let Some(t) = self.target {
            out["target"] = vec32(&t);
        }
        (out["range"], out["radius"]) = (num32(self.range), num32(self.radius));
        if self.cone > 0.0 {
            out["cone"] = json!(num32(self.cone));
        }
        if self.soft > 0.0 {
            out["soft"] = json!(num32(self.soft));
        }
        if !self.shadow {
            out["shadow"] = json!(false);
        }
    }
}


pub fn room(dirs: usize, all: usize, local: bool, most: usize) -> Result<(), ApiError> {
    if !local && dirs >= 3 {
        return Err(ApiError::bad_args(format!("主光之外的方向光至多 {} 盏(局部灯 —— 给了 position 的 —— 可以更多)", 3)).hint("先用 {\"name\": <名>, \"remove\": true} 去掉一盏"));
    }
    if all >= most {
        return Err(ApiError::bad_args(format!("主光之外至多 {most} 盏灯")).with("given", all + 1).hint("先用 {\"name\": <名>, \"remove\": true} 去掉一盏;几百盏的小灯开 light.rtshadow(按格子挑灯时至多 3 + 4096 盏),或者用 light.many"));
    }
    Ok(())
}

