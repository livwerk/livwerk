use crate::stage::Tex;
use engine_api::Value;
use engine_assets::glb::Glb;
use engine_assets::img::Rgba;
use engine_assets::load_tex::{self as lt, Xf};

#[derive(Clone, Copy, PartialEq)]
pub struct Space {
    pub set: usize,
    pub xf: Xf,
}

pub const PLAIN: Space = Space { set: 0, xf: lt::IDENTITY };

fn of(info: &Value) -> Space {
    let t = &info["extensions"]["KHR_texture_transform"];
    let set = t["texCoord"].as_u64().or(info["texCoord"].as_u64()).unwrap_or(0) as usize;
    if !t.is_object() {
        return Space { set, ..PLAIN };
    }
    let f = |v: &Value, d: f32| v.as_f64().map_or(d, |x| x as f32);
    Space { set, xf: lt::khr([f(&t["offset"][0], 0.0), f(&t["offset"][1], 0.0)], f(&t["rotation"], 0.0), [f(&t["scale"][0], 1.0), f(&t["scale"][1], 1.0)]) }
}

const SLOTS: [&str; 5] = ["base", "normal", "mr", "emit", "ao"];

pub struct Used {
    pub space: Space,
    pub names: [Option<String>; 5],
    pub ao_uv2: bool,
}

pub fn material(g: &Glb, i: usize, m: &Value, name: &str, texs: &mut Vec<(String, Tex)>, notes: &mut Vec<String>) -> Used {
    let pbr = &m["pbrMetallicRoughness"];
    let infos = [&pbr["baseColorTexture"], &m["normalTexture"], &pbr["metallicRoughnessTexture"], &m["emissiveTexture"], &m["occlusionTexture"]];
    let n = g.arr("textures").len();
    let tex = |v: &Value| v["index"].as_u64().map(|t| t as usize).filter(|t| *t < n);
    let space = infos.iter().find(|v| tex(v).is_some()).map_or(PLAIN, |v| of(v));
    let who = m["name"].as_str().map_or_else(|| format!("mat{i}"), str::to_string);
    let mut ao_uv2 = false;
    let names = std::array::from_fn(|k| {
        let t = tex(infos[k])?;
        let (s, own) = (of(infos[k]), format!("{name}.tex{t}"));
        if s == space {
            return Some(own);
        }
        if s.set != space.set {
            if k == 4 && s.set == 1 && s.xf == lt::IDENTITY {
                ao_uv2 = true;
                return Some(own);
            }
            notes.push(format!("Material {who}: the {} texture uses another UV set and was ignored", SLOTS[k]));
            return None;
        }
        let Some(back) = lt::inverse(&space.xf) else { return Some(own) };
        let src = texs.iter().find(|x| x.0 == own)?.1.clone();
        let im = lt::resample(&Rgba { width: src.w, height: src.h, data: src.px }, &lt::then(&back, &s.xf), src.w, src.h);
        let made = format!("{own}.m{i}.{}", SLOTS[k]);
        texs.push((made.clone(), Tex { w: im.width, h: im.height, px: im.data, srgb: src.srgb }));
        notes.push(format!("Material {who}: the {} texture has another UV transform than the base color. Resampled to match it", SLOTS[k]));
        Some(made)
    });
    Used { space, names, ao_uv2 }
}
