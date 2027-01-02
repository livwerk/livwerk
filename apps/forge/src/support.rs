use crate::stage::{Alpha, Mat, Stage};
use engine_api::{Value, json};
use std::collections::BTreeMap;

const AT: [&str; 4] = ["cpu", "gpu", "web", "glb"];

pub struct Trait {
    pub what: &'static str,
    how: [&'static str; 4],
    why: &'static str,
}

const fn t(what: &'static str, how: [&'static str; 4], why: &'static str) -> Trait {
    Trait { what, how, why }
}

const CLEAR: Trait = t("refraction", ["full", "full", "close", "close"], "web and other viewers bend what is on screen behind the first surface; nested glass and caustics need render()");
const DEEP: Trait = t("depth color", ["full", "full", "close", "close"], "the tint uses the average thickness of the piece instead of the real light path");
const FILM: Trait = t("bumpy clear coat", ["full", "full", "close", "close"], "the coat on top is drawn smooth");
const THROUGH: Trait = t("light through the material", ["full", "full", "close", "close"], "the web view shows it for the sun only; GLB stores KHR_materials_diffuse_transmission, which few viewers draw");
const LAMP: Trait = t("light on nearby pieces", ["full", "full", "none", "none"], "the glow itself is kept, but it does not light its surroundings");
const PAINT: Trait = t("procedural layers", ["full", "full", "baked", "baked"], "written as a texture; very large pieces get a coarser pattern");
const STOCK: Trait = t("cut stock", ["full", "full", "baked", "baked"], "written as textures at export size");
const HAIR: Trait = t("strand shading", ["full", "full", "close", "close"], "strands are shaded as flat ribbons");
const WAVE: Trait = t("moving water", ["still", "still", "still", "still"], "a still surface here; film() animates water made with pour or flow");

const GAME: [(&str, &str); 9] = [
    ("pile.deep", "raised carpet pile"),
    ("nap.much", "velvet nap"),
    ("relief.deep", "parallax relief"),
    ("linen.through", "sunlight through the weave"),
    ("weave.size", "thread-level weave"),
    ("surf.mirror", "screen-space mirror"),
    ("surf.micro", "micro normals"),
    ("detail.color", "tiled detail color"),
    ("detail.normal", "tiled detail normals"),
];

pub fn traits(m: &Mat) -> Vec<Trait> {
    let on = |k: &str| m.get(k).iter().any(|x| *x > 0.0);
    let clear = on("surf.transmit");
    let mut out = Vec::new();
    let mut when = |yes: bool, t: Trait| if yes { out.push(t) };
    when(clear, CLEAR);
    when(clear && on("surf.absorb"), DEEP);
    when(on("surf.coat") && m.normal_tex.is_some() && m.num("surf.coat_even") < 1.0, FILM);
    when(on("surf.trans") && !clear, THROUGH);
    when(on("surf.emit") || on("surf.emit_rgb"), LAMP);
    when(m.params.contains_key("stock.on"), STOCK);
    when(!m.layers().is_empty(), PAINT);
    when(m.kind == "hair", HAIR);
    when(on("water.on"), WAVE);
    for (k, what) in GAME {
        when(m.params.get(k).is_some_and(|v| v.iter().any(|x| *x > 0.0)), t(what, ["none"; 4], "a game-engine setting; only the .fmesh export carries it"));
    }
    out
}

fn worst(l: &[Trait], k: usize) -> &'static str {
    const ORDER: [&str; 5] = ["full", "baked", "still", "close", "none"];
    l.iter().map(|t| t.how[k]).max_by_key(|h| ORDER.iter().position(|o| o == h)).unwrap_or("full")
}

pub fn tell(m: &Mat) -> Value {
    let l = traits(m);
    let mut out = json!({});
    for (k, at) in AT.iter().enumerate() {
        out[*at] = json!(worst(&l, k));
    }
    out["changes"] = json!(l.iter().filter(|t| t.how.iter().any(|h| *h != "full")).map(|t| {
        let mut j = json!({"what": t.what, "why": t.why});
        for (k, at) in AT.iter().enumerate().filter(|(k, _)| t.how[*k] != "full") {
            j[*at] = json!(t.how[k]);
        }
        j
    }).collect::<Vec<_>>());
    out
}

pub fn report(st: &Stage, own: Option<&[String]>) -> Value {
    let mut users: BTreeMap<&String, Vec<&String>> = BTreeMap::new();
    for (id, o) in st.objs.iter().filter(|(id, _)| own.is_none_or(|l| l.contains(id))) {
        let mut used = vec![false; o.mesh.mats.len()];
        o.mesh.tri_mat.iter().for_each(|k| if let Some(x) = used.get_mut(*k as usize) { *x = true });
        o.mesh.mats.iter().zip(used).filter(|x| x.1).for_each(|(m, _)| users.entry(m).or_default().push(id));
    }
    let list: Vec<Value> = users.into_iter().map(|(name, on)| {
        let m = st.mat(name);
        let mut j = tell(&m);
        (j["material"], j["pieces"]) = (json!(name), json!(on.len()));
        j["on"] = json!(on.iter().take(3).map(|i| st.names.get(*i).unwrap_or(i)).collect::<Vec<_>>());
        if m.alpha == Alpha::Blend {
            j["alpha"] = json!(m.base[3]);
        }
        j
    }).collect();
    json!(list)
}

pub fn brief(st: &Stage) -> (Value, Value) {
    let Value::Array(mut l) = report(st, None) else { return (Value::Null, Value::Null) };
    l.retain(|j| j["changes"].as_array().is_some_and(|c| !c.is_empty()));
    let weak = |c: &Value| c["what"] != THROUGH.what && ["web", "glb"].iter().any(|k| c[*k] == "close" || c[*k] == "none");
    let odd: Vec<String> = l.iter().filter_map(|j| {
        let what: Vec<&str> = j["changes"].as_array().into_iter().flatten().filter(|c| weak(c)).filter_map(|c| c["what"].as_str()).collect();
        (!what.is_empty()).then(|| format!("{}: {}", j["material"].as_str().unwrap_or("?"), what.join(", ")))
    }).collect();
    let note = match odd.len() {
        0 => Value::Null,
        n => json!(format!("{n} material{} simpler on the web and in other viewers than in render(). {}{}. Details: livwerk ask <file> materials", if n == 1 { " looks" } else { "s look" }, odd.iter().take(3).cloned().collect::<Vec<_>>().join("; "), if n > 3 { " …" } else { "" })),
    };
    (json!(l), note)
}
