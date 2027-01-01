use crate::stage::{Mat, Stage};
use std::collections::{BTreeMap, BTreeSet};

const BEYOND: [(&str, &str); 10] = [
    ("water.on", "moving water ripples"),
    ("pile.deep", "raised carpet pile"),
    ("nap.much", "velvet nap"),
    ("relief.deep", "parallax relief"),
    ("linen.through", "sunlight passing through the cloth"),
    ("weave.size", "thread-level weave"),
    ("surf.mirror", "screen-space mirror reflection"),
    ("surf.micro", "micro surface normals"),
    ("detail.color", "tiled detail color"),
    ("detail.normal", "tiled detail normals"),
];

fn used(st: &Stage, ids: &[String]) -> BTreeMap<String, Vec<String>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (i, o) in ids.iter().filter_map(|i| Some((i, st.objs.get(i)?))) {
        o.mesh.tri_mat.iter().copied().collect::<BTreeSet<_>>().into_iter().for_each(|k| out.entry(o.mesh.mats[k as usize].clone()).or_default().push(i.clone()));
    }
    out
}

pub fn named(mat: &str, on: &[String]) -> String {
    format!("Material \"{mat}\" (on {}{})", on.first().map_or("", String::as_str), others(on))
}

fn hidden(m: &Mat) -> Option<&'static str> {
    match m.params.get("stock.on").and_then(|v| v.first()).map_or(0, |x| *x as u8) {
        1 => Some("wood grain"),
        2 => Some("rain streaks"),
        3 => Some("machining lines, scratches and tarnish"),
        4 => Some("ripening color, pores and bloom"),
        5 => Some("crust, holes and flour"),
        _ => (!m.layers().is_empty()).then_some("procedural layers"),
    }
}

pub fn plain(st: &Stage, ids: &[String]) -> Vec<String> {
    used(st, ids).into_iter().filter(|(n, _)| st.mats.get(n).is_some_and(|m| hidden(m).is_some())).map(|(_, on)| on[0].clone() + &others(&on)).collect()
}

fn others(on: &[String]) -> String {
    if on.len() > 1 { format!(" and {} more", on.len() - 1) } else { String::new() }
}

fn each(st: &Stage, ids: &[String], tell: &dyn Fn(String, &str) -> String) -> Vec<String> {
    used(st, ids).iter().filter_map(|(n, on)| Some(tell(named(n, on), hidden(st.mats.get(n)?)?))).collect()
}

pub fn raw(st: &Stage, ids: &[String]) -> Vec<String> {
    each(st, ids, &|who, what| format!("{who} was saved with bake: false, so its {what} will be missing in other viewers; they show only the base color, roughness and metalness. Remove bake: false to write them as textures"))
}

pub fn cut(st: &Stage, ids: &[String]) -> Vec<String> {
    each(st, ids, &|who, what| format!("{who} does not fit the budget with textures, so its {what} will be missing in other viewers. Raise the budget for draws, tex or file to keep them"))
}

pub fn beyond(st: &Stage, ids: &[String]) -> Vec<String> {
    used(st, ids).iter().filter_map(|(n, on)| {
        let m = st.mats.get(n)?;
        let l: Vec<&str> = BEYOND.iter().filter(|(k, _)| m.params.get(*k).is_some_and(|v| v.iter().any(|x| *x > 0.0))).map(|x| x.1).collect();
        (!l.is_empty()).then(|| format!("{} uses {}, which glTF cannot store, so other viewers will not show it. Model it as geometry, or paint it into the color and normal textures", named(n, on), l.join(" and ")))
    }).collect()
}
