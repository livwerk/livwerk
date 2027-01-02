use crate::blend::{Blend, View};
use crate::cmd_blend::id_name;
use engine_api::ApiError;
use std::collections::{HashMap, HashSet};

const COLLECTION_HIDE_RENDER: i64 = 1 << 3;
const LAYER_COLLECTION_EXCLUDE: i64 = 1 << 4;
const OB_HIDE_RENDER: i64 = 1 << 2;

struct Walk {
    seen: HashSet<u64>,
    reason: HashMap<u64, String>,
    steps: usize,
}

fn walk(b: &Blend, lc: &View, hide: Option<String>, w: &mut Walk) -> Result<(), ApiError> {
    w.steps += 1;
    if w.steps > 100_000 {
        return Err(ApiError::new("bad_file", "The collection tree is too large or loops"));
    }
    let Some(coll) = lc.deref("collection", "Collection")? else { return Ok(()) };
    let name = id_name(&coll).unwrap_or_default();
    let hide = hide.or_else(|| (coll.int("flag").unwrap_or(0) & COLLECTION_HIDE_RENDER != 0).then(|| format!("collection {name} is off for renders")));
    let off = if lc.int("flag")? & LAYER_COLLECTION_EXCLUDE != 0 { Some(format!("collection {name} is excluded from the view layer")) } else { hide.clone() };
    for co in coll.list("gobject", "CollectionObject", 10_000_000)? {
        let ob = co.ptr("ob")?;
        match &off {
            None => {
                w.seen.insert(ob);
            }
            Some(why) => {
                w.reason.entry(ob).or_insert_with(|| why.clone());
            }
        }
    }
    for child in lc.list("layer_collections", "LayerCollection", 1_000_000)? {
        walk(b, &child, hide.clone(), w)?;
    }
    Ok(())
}

pub fn hidden(b: &Blend) -> Result<Option<HashMap<u64, String>>, ApiError> {
    let glob = b.blocks.iter().find(|k| &k.code == b"GLOB").map(|k| b.view(k, 0)).transpose()?;
    let pick = |f: &str| glob.as_ref().filter(|g| g.has(f)).and_then(|g| g.ptr(f).ok()).filter(|p| *p != 0);
    let scene = match pick("curscene").and_then(|p| b.view_as(p, "Scene").ok().flatten()) {
        Some(s) => s,
        None => match b.blocks.iter().find(|k| &k.code == b"SC\0\0") {
            Some(k) => b.view(k, 0)?,
            None => return Ok(None),
        },
    };
    if !scene.has("view_layers") || b.dna.find("LayerCollection").is_none() {
        return Ok(None);
    }
    let layers = scene.list("view_layers", "ViewLayer", 10_000)?;
    let cur = pick("cur_view_layer").and_then(|p| b.block_at(p).map(|k| k.start));
    let Some(vl) = layers.iter().find(|v| Some(v.at) == cur).or(layers.first()) else { return Ok(None) };
    let mut w = Walk { seen: HashSet::new(), reason: HashMap::new(), steps: 0 };
    for lc in vl.list("layer_collections", "LayerCollection", 1_000_000)? {
        walk(b, &lc, None, &mut w)?;
    }
    let mut out = HashMap::new();
    for k in b.blocks.iter().filter(|k| &k.code == b"OB\0\0") {
        let ob = b.view(k, 0)?;
        let own = ob.pick(&["visibility_flag", "restrictflag"]).map(|f| ob.int(f)).transpose()?.is_some_and(|f| f & OB_HIDE_RENDER != 0);
        if own {
            out.insert(k.old, "the object is off for renders".to_string());
        } else if !w.seen.contains(&k.old) {
            out.insert(k.old, w.reason.get(&k.old).cloned().unwrap_or_else(|| "not in a collection of the current scene".to_string()));
        }
    }
    Ok(Some(out))
}
