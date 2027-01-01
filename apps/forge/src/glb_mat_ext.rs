use crate::stage::{Alpha, Mat, Stage};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

fn deep(st: &Stage, name: &str) -> f32 {
    let (mut room, mut skin) = (0f64, 0f64);
    for o in st.objs.values().filter(|o| o.mesh.mats.iter().any(|m| m == name)) {
        let k = (o.places()[0].det().abs() as f64).cbrt();
        (room, skin) = (room + o.mesh.volume().abs() * k * k * k, skin + o.mesh.area() * k * k);
    }
    if skin > 0.0 { (3.0 * room / skin) as f32 } else { 0.0 }
}

pub fn write(m: &Mat, j: &mut Value, thick: f32, used: &mut BTreeSet<&'static str>) {
    let mut params: Map<String, Value> = m.params.iter().map(|(k, v)| (k.clone(), if v.len() == 1 { json!(v[0]) } else { json!(v) })).collect();
    if let Alpha::Mask(c) = m.alpha {
        for k in ["hair.cut", "shadow.cut"] {
            params.entry(k).or_insert(json!(c));
        }
    }
    j["extras"]["std3d"] = json!({"kind": m.kind, "params": params});
    let mut ext = |k: &'static str, v: Value| {
        j["extensions"][k] = v;
        used.insert(k);
    };
    let coat = m.num("surf.coat");
    if coat > 0.0 {
        ext("KHR_materials_clearcoat", json!({"clearcoatFactor": coat, "clearcoatRoughnessFactor": m.num("surf.coat_rough")}));
    }
    let transmit = m.num("surf.transmit");
    if transmit > 0.0 {
        ext("KHR_materials_transmission", json!({"transmissionFactor": transmit}));
        ext("KHR_materials_ior", json!({"ior": m.num("surf.ior")}));
        let absorb = m.rgb("surf.absorb");
        let most = absorb[0].max(absorb[1]).max(absorb[2]);
        if most > 0.0 && thick > 0.0 {
            let far = 1.0 / most;
            ext("KHR_materials_volume", json!({"thicknessFactor": thick, "attenuationDistance": far, "attenuationColor": absorb.map(|a| engine_core_base::fm::expf(-a * far))}));
        }
    }
    let spec = m.num("spec.strength");
    if spec < 0.995 && transmit <= 0.0 && matches!(m.kind.as_str(), "generic" | "cloth") && (m.data_tex.is_some() || m.num("surf.metal") < 1.0) && !unlit(m) {
        ext("KHR_materials_specular", json!({"specularFactor": spec}));
    }
    let trans = m.num("surf.trans");
    if trans > 0.0 {
        ext("KHR_materials_diffuse_transmission", json!({"diffuseTransmissionFactor": (trans * 0.5).min(1.0), "diffuseTransmissionColorFactor": m.rgb("surf.trans_color")}));
    }
    let sheen = m.rgb("surf.sheen");
    if sheen.iter().any(|x| *x > 0.0) {
        ext("KHR_materials_sheen", json!({"sheenColorFactor": sheen, "sheenRoughnessFactor": m.num("surf.sheen_rough")}));
    }
}

pub fn read(j: &Value, m: &mut Mat) {
    let (params, _) = engine_assets::ext_params(j);
    for (k, v) in params {
        if let Some(kind) = k.strip_prefix("kind:") {
            m.kind = kind.to_string();
            continue;
        }
        let _ = m.set(&k, &v);
    }
    if j["extensions"][UNLIT].is_object() {
        m.emit_tex = m.base_tex.clone();
        let _ = m.set("surf.emit_rgb", &m.base[..3].to_vec());
        let _ = m.set("surf.tint", &[0.0; 3]);
        m.put("surf.emit", 0.0);
    }
}

const UNLIT: &str = "KHR_materials_unlit";

fn unlit(m: &Mat) -> bool {
    m.emit_tex == m.base_tex && m.num("spec.strength") == 0.0 && m.rgb("surf.tint") == [0.0; 3] && m.rgb("surf.emit_rgb") == m.base[..3]
}

pub fn material(st: &Stage, name: &str, tex_names: &mut Vec<String>, used: &mut BTreeSet<&'static str>) -> Value {
    let m = st.mat(name);
    let mut tex = |t: &Option<String>| -> Option<Value> {
        let name = t.as_ref().filter(|n| st.texs.contains_key(crate::glb_pic::source(n)))?;
        let i = match tex_names.iter().position(|n| n == name) {
            Some(i) => i,
            None => {
                tex_names.push(name.clone());
                tex_names.len() - 1
            }
        };
        Some(json!({"index": i}))
    };
    let rough = if m.data_tex.is_some() && m.num("surf.rough_map") > 0.5 { 1.0 } else { m.num("surf.rough") };
    let mut pbr = json!({"baseColorFactor": m.base, "metallicFactor": m.num("surf.metal"), "roughnessFactor": rough});
    if let Some(t) = tex(&m.base_tex) {
        pbr["baseColorTexture"] = t;
    }
    let orm = tex(&m.data_tex.as_ref().map(|d| format!("{d}#orm")));
    if let Some(t) = &orm {
        pbr["metallicRoughnessTexture"] = t.clone();
    }
    let mut j = json!({"name": name, "pbrMetallicRoughness": pbr, "doubleSided": m.two_sided});
    if let Some(r) = &m.recipe {
        j["extras"]["recipe"] = json!(format!("{:016x}", crate::fnv(format!("{r}{:?}{:?}", m.base, m.params).as_bytes())));
    }
    if let Some(mut t) = tex(&m.normal_tex) {
        t["scale"] = json!(m.num("surf.normal"));
        j["normalTexture"] = t;
    }
    match tex(&m.ao_tex) {
        Some(mut t) => {
            if m.ao_uv2 {
                t["texCoord"] = json!(1);
            }
            j["occlusionTexture"] = t;
        }
        None => {
            if let Some(t) = orm {
                j["occlusionTexture"] = t;
            }
        }
    }
    let mut emit = m.rgb("surf.emit_rgb");
    let plain = unlit(&m);
    let glow = if emit == [0.0; 3] && m.emit_tex.is_none() { &m.base_tex } else { &m.emit_tex };
    if plain {
        j["extensions"][UNLIT] = json!({});
        used.insert(UNLIT);
        emit = [0.0; 3];
    } else if emit == [0.0; 3] && m.num("surf.emit") > 0.0 {
        let k = m.num("surf.emit");
        emit = [m.base[0] * k, m.base[1] * k, m.base[2] * k];
    }
    let peak = emit[0].max(emit[1]).max(emit[2]);
    if peak > 0.0 {
        let k = peak.max(1.0);
        j["emissiveFactor"] = json!([emit[0] / k, emit[1] / k, emit[2] / k]);
        if k > 1.0 {
            j["extensions"]["KHR_materials_emissive_strength"] = json!({"emissiveStrength": k});
            used.insert("KHR_materials_emissive_strength");
        }
        if let Some(t) = tex(glow) {
            j["emissiveTexture"] = t;
        }
    }
    if peak <= 0.0 && m.params.contains_key("stock.on") && let Some(t) = tex(&m.emit_tex) {
        j["emissiveTexture"] = t;
    }
    match m.alpha {
        Alpha::Opaque => {}
        Alpha::Mask(c) => {
            j["alphaMode"] = json!("MASK");
            j["alphaCutoff"] = json!(c);
        }
        Alpha::Blend => j["alphaMode"] = json!("BLEND"),
    }
    let aniso = m.num("surf.aniso");
    if aniso > 0.0 {
        let mut a = json!({"anisotropyStrength": aniso, "anisotropyRotation": -m.num("surf.aniso_turn").to_radians()});
        if let Some(t) = tex(&m.data_tex.as_ref().filter(|_| m.num("surf.aniso_map") > 0.5).map(|d| format!("{d}#way"))) {
            a["anisotropyTexture"] = t;
        }
        j["extensions"]["KHR_materials_anisotropy"] = a;
        used.insert("KHR_materials_anisotropy");
    }
    write(&m, &mut j, if m.num("surf.transmit") > 0.0 { deep(st, name) } else { 0.0 }, used);
    j
}
