use crate::glb::Glb;
use glam::{Mat4, Vec3};
use serde_json::Value;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LightKind {
    Sun,
    Point,
    Spot,
}

#[derive(Clone, Debug)]
pub struct AssetLight {
    pub name: String,
    pub node: usize,
    pub local: Mat4,
    pub kind: LightKind,
    pub color: [f32; 3],
    pub intensity: f32,
    pub range: Option<f32>,
    pub cone: f32,
}

#[derive(Clone, Default)]
pub struct Extras {
    pub inst: Vec<Vec<Mat4>>,
    pub bend: Vec<Vec<u16>>,
    pub lights: Vec<AssetLight>,
    pub splat: Option<Arc<crate::gshead::GsHead>>,
    pub physics: Option<Arc<crate::gltf_phys::Physics>>,
    pub baked: bool,
}

pub const SPOT_AXIS: Vec3 = Vec3::NEG_Z;

pub(crate) fn lights(g: &Glb) -> Vec<AssetLight> {
    const KEY: &str = "KHR_lights_punctual";
    let all = g.json["extensions"][KEY]["lights"].as_array().map_or(&[][..], |v| v.as_slice());
    let mut out = Vec::new();
    for (node, n) in g.arr("nodes").iter().enumerate() {
        let Some(l) = n["extensions"][KEY]["light"].as_u64().and_then(|i| all.get(i as usize)) else { continue };
        let f = |v: &Value, d: f32| v.as_f64().map_or(d, |x| x as f32);
        let kind = match l["type"].as_str() {
            Some("directional") => LightKind::Sun,
            Some("spot") => LightKind::Spot,
            _ => LightKind::Point,
        };
        let color = std::array::from_fn(|k| f(&l["color"][k], 1.0));
        let name = l["name"].as_str().or(n["name"].as_str()).map_or_else(|| format!("light{node}"), str::to_string);
        let cone = if kind == LightKind::Spot { f(&l["spot"]["outerConeAngle"], std::f32::consts::FRAC_PI_4) } else { 0.0 };
        out.push(AssetLight { name, node, local: Mat4::IDENTITY, kind, color, intensity: f(&l["intensity"], 1.0), range: l["range"].as_f64().map(|x| x as f32), cone });
    }
    out
}
