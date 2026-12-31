use engine_api::{Value, json};

fn scale(a: &mut Value, key: &str, k: f64) {
    if let Some(x) = a[key].as_f64() {
        a[key] = json!(x * k);
    }
}

fn most(a: &mut Value, key: &str, cap: f64, or: f64) {
    a[key] = json!(a[key].as_f64().unwrap_or(or).min(cap));
}

pub fn lighten(name: &str, args: &Value) -> Option<Value> {
    let mut a = args.clone();
    match name {
        "sculpt.form" => {
            scale(&mut a, "size", 2.0);
            if a["size"].is_null() {
                a["res"] = json!((a["res"].as_f64().unwrap_or(160.0) / 2.0).round());
            }
        }
        "sculpt.stroke" if a["detail"].is_number() => scale(&mut a, "detail", 2.0),
        "sculpt.stroke" => a["strokes"].as_array_mut().into_iter().flatten().for_each(|s| scale(s, "detail", 2.0)),
        "sculpt.remesh" | "stone.rock" => ["size", "detail"].iter().for_each(|k| scale(&mut a, k, 2.0)),
        "tex.surface" | "tex.make" => most(&mut a, "size", 512.0, 1024.0),
        "bake.layers" | "bake.textures" => {
            most(&mut a, "size", 512.0, 2048.0);
            most(&mut a, "samples", 8.0, 32.0);
        }
        "bake.grime" | "stage.shade" => most(&mut a, "samples", 12.0, 20.0),
        "mesh.fuse" => {
            a["res"] = json!((a["res"].as_f64().unwrap_or(512.0) / 2.0).round());
            scale(&mut a, "size", 2.0);
        }
        "film.render" => {
            let s: Vec<f64> = a["size"].as_array().map(|l| l.iter().filter_map(Value::as_f64).collect()).filter(|l: &Vec<f64>| l.len() == 2).unwrap_or(vec![960.0, 540.0]);
            let k = (640.0 / s[0].max(s[1])).min(1.0);
            a["size"] = json!([(s[0] * k).round(), (s[1] * k).round()]);
            most(&mut a, "spp", 12.0, 64.0);
            a["device"] = json!("cpu");
            a["denoise"] = json!(1);
        }
        _ => return None,
    }
    Some(a)
}

const SKINS: [&str; 6] = ["tex", "normal", "data", "mr", "emit_tex", "ao"];

pub fn skip(name: &str, args: &Value) -> Option<Option<(&'static str, Value)>> {
    if name == "tex.surface" {
        return Some(Some(("mat.set", json!({"name": args["id"], "color": args["color"], "set": {"surf.rough": args["rough"].as_f64().unwrap_or(0.6)}}))));
    }
    if name == "mat.set" && let Some(m) = args.as_object().filter(|m| SKINS.iter().any(|k| m.contains_key(*k))) {
        return Some(Some(("mat.set", m.iter().filter(|(k, _)| !SKINS.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect::<serde_json::Map<_, _>>().into())));
    }
    ["film.", "view.", "uv.", "bake.", "file.save", "tex.", "print.", "stage.links", "stage.names", "stage.shade", "mesh.bevel"].iter().any(|p| name.starts_with(p)).then_some(None)
}
