use super::{Ctx, Tex, f32s, num};
use crate::load_tex::{self as lt, Xf};
use crate::model::Material;
use serde_json::Value;

pub(super) struct One {
    pub space: (u32, Xf),
    pub material: Material,
    pub maps: Vec<(String, usize)>,
    pub params: Vec<(String, Vec<f32>)>,
}

fn luma(c: [f32; 3]) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

const KNOWN: [&str; 10] = [
    "KHR_materials_emissive_strength",
    "KHR_materials_clearcoat",
    "KHR_materials_transmission",
    "KHR_materials_volume",
    "KHR_materials_ior",
    "KHR_materials_specular",
    "KHR_materials_diffuse_transmission",
    "KHR_materials_unlit",
    "KHR_materials_sheen",
    "KHR_materials_anisotropy",
];

pub(super) fn one(cx: &mut Ctx, m: &Value) -> One {
    let pbr = &m["pbrMetallicRoughness"];
    let base_color = f32s(&pbr["baseColorFactor"], [1.0; 4]);
    let mut alpha_mode = m["alphaMode"].as_str().unwrap_or("OPAQUE").to_string();
    let ext = &m["extensions"];
    let opt = |cx: &mut Ctx, v: &Value, what: &str| if v.is_object() { cx.tex(v, what) } else { None };
    let base = opt(cx, &pbr["baseColorTexture"], "base color texture");
    let normal = opt(cx, &m["normalTexture"], "normal texture");
    let mr = opt(cx, &pbr["metallicRoughnessTexture"], "roughness and metal texture");
    let occl = opt(cx, &m["occlusionTexture"], "occlusion texture");
    let emit = opt(cx, &m["emissiveTexture"], "emission texture");
    let space = [base, normal, mr, occl, emit].into_iter().flatten().next().map_or((0, lt::IDENTITY), |t: Tex| (t.set, t.xf));
    let (mut maps, mut params): (Vec<(String, usize)>, Vec<(String, Vec<f32>)>) = (Vec::new(), Vec::new());
    let mut p = |k: &str, v: Vec<f32>| params.push((k.to_string(), v));
    if let Some(n) = normal.and_then(|t| cx.image_in(t, space, "normal")) {
        maps.push(("normal".into(), n));
        let scale = num(&m["normalTexture"]["scale"], 1.0);
        if scale != 1.0 {
            p("surf.normal", vec![scale]);
        }
    }
    let (rough, metal) = (num(&pbr["roughnessFactor"], 1.0).clamp(0.0, 1.0), num(&pbr["metallicFactor"], 1.0).clamp(0.0, 1.0));
    let ao = occl.map(|t| (t, num(&m["occlusionTexture"]["strength"], 1.0).clamp(0.0, 1.0)));
    let cc = &ext["KHR_materials_clearcoat"];
    let coat = num(&cc["clearcoatFactor"], 0.0);
    let coat_tex = if coat > 0.0 { opt(cx, &cc["clearcoatTexture"], "clearcoat texture") } else { None };
    let an = &ext["KHR_materials_anisotropy"];
    let way = if coat_tex.is_none() && num(&an["anisotropyStrength"], 0.0) > 0.0 { opt(cx, &an["anisotropyTexture"], "anisotropy texture") } else { None };
    let orm = cx.orm(mr, ao, coat_tex.or(way), rough, space);
    if let Some(d) = orm {
        maps.push(("data".into(), d));
        p("surf.orm", vec![1.0]);
        p("surf.rough_map", vec![1.0]);
        p("surf.metal", vec![metal]);
        p("surf.cavity", vec![ao.map_or(0.0, |a| a.1)]);
    }
    let data = if orm.is_some() { None } else if mr.is_some() || ao.is_some() || metal > 0.0 || coat_tex.is_some() || way.is_some() { cx.data_map(mr, ao, coat_tex.or(way), rough, metal, space) } else { None };
    if let Some(d) = data {
        maps.push(("data".into(), d));
        if mr.is_some() {
            p("surf.rough_map", vec![1.0]);
        }
        if mr.is_some() || metal > 0.0 {
            p("surf.metal", vec![1.0]);
        }
        if ao.is_some() {
            p("surf.cavity", vec![1.0]);
        }
        if coat_tex.is_some() {
            p("surf.coat_map", vec![1.0]);
        }
        if way.is_some() {
            p("surf.aniso_map", vec![1.0]);
        }
    }
    if mr.is_none() {
        p("surf.rough", vec![rough]);
    }
    let strength = num(&ext["KHR_materials_emissive_strength"]["emissiveStrength"], 1.0);
    let e = f32s(&m["emissiveFactor"], [0.0; 3]).map(|x| x * strength);
    if e.iter().any(|x| *x > 0.0) {
        let b = [base_color[0], base_color[1], base_color[2]];
        let (le, lb) = ((e[0] * e[0] + e[1] * e[1] + e[2] * e[2]).sqrt(), (b[0] * b[0] + b[1] * b[1] + b[2] * b[2]).sqrt());
        let along = lb > 1e-3 && (e[0] * b[0] + e[1] * b[1] + e[2] * b[2]) / (le * lb) >= 0.99;
        if emit.is_none() && base.is_none() && luma(b) >= 1e-3 && along {
            p("surf.emit", vec![luma(e) / luma(b)]);
        } else {
            if let Some(i) = emit.and_then(|t| cx.image_in(t, space, "emit")) {
                maps.push(("emit".into(), i));
            }
            p("surf.emit_rgb", e.to_vec());
            if emit.is_none() && luma(b) >= 1e-3 {
                p("surf.emit", vec![luma(e) / luma(b)]);
            }
        }
    }
    let tr = &ext["KHR_materials_transmission"];
    let transmission = num(&tr["transmissionFactor"], 0.0).clamp(0.0, 1.0);
    let mut base_image = base.map(|t| t.image);
    if transmission > 0.0 {
        alpha_mode = "BLEND".into();
        if let Some(i) = opt(cx, &tr["transmissionTexture"], "transmission texture").and_then(|t| cx.alpha_map(base, t, transmission, space)) {
            base_image = Some(i);
        }
    }
    let (more, notes) = ext_params(m);
    params.extend(more);
    let flat = ext["KHR_materials_unlit"].is_object();
    if flat {
        if let Some(t) = base {
            maps.retain(|x| x.0 != "emit");
            maps.push(("emit".into(), t.image));
        }
        params.push(("surf.emit_rgb".into(), base_color[..3].to_vec()));
        params.push(("surf.tint".into(), vec![0.0; 3]));
    }
    notes.into_iter().filter(|n| !flat || !n.starts_with("unlit")).for_each(|n| cx.note(n));
    let material = Material { name: cx.name.clone(), base_color, base_image: base_image.map_or(-1, |i| i as i32), double_sided: m["doubleSided"].as_bool().unwrap_or(false), alpha_mode };
    One { space, material, maps, params }
}

pub fn ext_params(m: &Value) -> (Vec<(String, Vec<f32>)>, Vec<String>) {
    let ext = &m["extensions"];
    let (mut params, mut notes): (Vec<(String, Vec<f32>)>, Vec<String>) = (Vec::new(), Vec::new());
    let mut p = |k: &str, v: Vec<f32>| params.push((k.to_string(), v));
    let cc = &ext["KHR_materials_clearcoat"];
    let coat = num(&cc["clearcoatFactor"], 0.0);
    if coat > 0.0 {
        p("surf.coat", vec![coat]);
        p("surf.coat_rough", vec![num(&cc["clearcoatRoughnessFactor"], 0.0).clamp(0.03, 1.0)]);
    }
    if ["clearcoatRoughnessTexture", "clearcoatNormalTexture"].iter().any(|k| cc[*k].is_object()) {
        notes.push("clearcoat roughness and normal textures ignored (the strength texture is used): roughness is one value, normals follow the base".into());
    }
    let an = &ext["KHR_materials_anisotropy"];
    let strength = num(&an["anisotropyStrength"], 0.0).clamp(0.0, 1.0);
    if strength > 0.0 {
        p("surf.aniso", vec![strength]);
        p("surf.aniso_turn", vec![-num(&an["anisotropyRotation"], 0.0).to_degrees()]);
    }
    let transmission = num(&ext["KHR_materials_transmission"]["transmissionFactor"], 0.0).clamp(0.0, 1.0);
    if transmission > 0.0 {
        p("surf.transmit", vec![transmission]);
        p("surf.ior", vec![num(&ext["KHR_materials_ior"]["ior"], 1.5).clamp(1.0, 3.0)]);
        p("surf.clear", vec![1.0]);
    }
    let vol = &ext["KHR_materials_volume"];
    if vol.is_object() {
        let c = f32s(&vol["attenuationColor"], [1.0; 3]);
        let deep = num(&vol["thicknessFactor"], 0.0) / num(&vol["attenuationDistance"], f32::INFINITY).max(1e-6);
        if c != [1.0; 3] && deep > 0.0 {
            p("surf.tint", c.map(|x| engine_core_base::fm::powf(x.clamp(1e-4, 1.0), deep)).to_vec());
            if vol["thicknessTexture"].is_object() {
                notes.push("volume thickness texture ignored: one thickness is used for the whole material".into());
            }
        }
    }
    let ior = num(&ext["KHR_materials_ior"]["ior"], 1.5).max(1.0);
    let f0 = ((ior - 1.0) / (ior + 1.0)).powi(2);
    let sp = &ext["KHR_materials_specular"];
    let spec = num(&sp["specularFactor"], 1.0).clamp(0.0, 1.0);
    if ext["KHR_materials_ior"].is_object() || sp.is_object() {
        p("spec.strength", vec![(f0 / 0.04 * spec).clamp(0.0, 4.0)]);
        if f32s(&sp["specularColorFactor"], [1.0; 3]) != [1.0; 3] || sp["specularTexture"].is_object() || sp["specularColorTexture"].is_object() {
            notes.push("specular color and textures ignored: only the strength is used".into());
        }
    }
    let dt = &ext["KHR_materials_diffuse_transmission"];
    let d = num(&dt["diffuseTransmissionFactor"], 0.0);
    if d > 0.0 {
        p("surf.trans", vec![(d * 2.0).clamp(0.0, 2.0)]);
        let c = f32s(&dt["diffuseTransmissionColorFactor"], [1.0; 3]);
        if c != [1.0; 3] {
            p("surf.trans_color", c.to_vec());
        }
        if dt["diffuseTransmissionTexture"].is_object() || dt["diffuseTransmissionColorTexture"].is_object() {
            notes.push("diffuse transmission texture ignored: one value is used for the whole material".into());
        }
    }
    if ext["KHR_materials_unlit"].is_object() {
        p("spec.strength", vec![0.0]);
        p("surf.emit", vec![1.0]);
        notes.push("unlit is approximated as \"no highlights + emission = base color\": diffuse light still shows".into());
    }
    let sh = &ext["KHR_materials_sheen"];
    if sh.is_object() {
        let c = f32s(&sh["sheenColorFactor"], [0.0; 3]).map(|x| x.max(0.0));
        if c.iter().any(|x| *x > 0.0) {
            p("surf.sheen", c.to_vec());
            p("surf.sheen_rough", vec![num(&sh["sheenRoughnessFactor"], 0.0).clamp(0.07, 1.0)]);
            if sh["sheenColorTexture"].is_object() || sh["sheenRoughnessTexture"].is_object() {
                notes.push("sheen textures ignored: color and roughness are single values".into());
            }
        }
    }
    for k in ext.as_object().into_iter().flatten().map(|(k, _)| k.clone()).filter(|k| !KNOWN.contains(&k.as_str())) {
        notes.push(format!("extension {k} ignored"));
    }
    let own = &m["extras"]["std3d"];
    if let Some(k) = own["kind"].as_str() {
        p(&format!("kind:{k}"), Vec::new());
    }
    for (k, v) in own["params"].as_object().into_iter().flatten() {
        let vals: Vec<f32> = match v {
            Value::Array(a) => a.iter().filter_map(|x| x.as_f64().map(|x| x as f32)).collect(),
            _ => v.as_f64().map(|x| x as f32).into_iter().collect(),
        };
        if !vals.is_empty() {
            p(k, vals);
        }
    }
    (params, notes)
}
