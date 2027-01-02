use crate::digest::{Hash, In, Out, Sink};
use crate::runout::{Clock, OWN, Opts};
use crate::script::Core;
use crate::stage::Stage;
use engine_api::{ApiError, Value, json};
use std::path::Path;

fn key(core: &Core, o: &Opts, sum: &Value) -> Option<u128> {
    let st = core.ctx.get::<Stage>();
    let mut h = Hash::default();
    core.keep.as_ref()?.stamp(&mut h);
    h.text(&format!("{sum}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{}{}{}", core.lines, st.links, st.zones, st.afloat, st.crews, st.through, st.names, core.draft, o.check, o.sheet));
    Some(h.end())
}

fn old(core: &mut Core, key: Option<u128>, dir: &Path) -> Option<Value> {
    let b = core.keep.as_mut()?.load(key?, "v")?;
    let mut r = In(&b);
    let j: Value = serde_json::from_str(&r.text()?).ok()?;
    let n = r.word()? as usize;
    let b = r.take(n)?;
    if n > 0 {
        std::fs::write(dir.join(OWN[1]), b).ok()?;
    }
    Some(j)
}

pub fn see(core: &mut Core, dir: &Path, o: &Opts, report: &mut Value, clock: &mut Clock) -> Result<Vec<(String, f64)>, ApiError> {
    if cfg!(target_arch = "wasm32") && !o.check {
        return Ok(Vec::new());
    }
    let plain = core.film.is_none() && o.views.is_empty() && o.cell == 0;
    let key = if plain { key(core, o, &report["mark"]["sum"]) } else { None };
    let back = |j: &Value| j["back"].as_array().into_iter().flatten().filter_map(|x| Some((x[0].as_str()?.to_string(), x[1].as_f64()?))).collect::<Vec<_>>();
    if let Some(mut j) = old(core, key, dir) {
        if !j["issues"].is_null() {
            report["issues"] = j["issues"].take();
        }
        core.pics.push((dir.join(OWN[1]), j["cells"].take()));
        clock.lap("seen");
        return Ok(back(&j));
    }
    let st = core.ctx.get::<Stage>();
    let ids: Vec<String> = st.objs.keys().cloned().collect();
    let sc = crate::scene::RScene::quick(st, &ids);
    clock.lap("scene");
    let mut j = json!({"back": crate::measure::backs::check(&sc, &ids, st, core.keep.as_ref())?});
    clock.lap("backs");
    let mut found = if o.check { crate::ask::list(st, core.draft, &None) } else { Vec::new() };
    found.retain(|i| core.film.is_none() || !["Hidden", "Above the ground"].contains(&i.0.kind));
    if o.check {
        j["issues"] = crate::ask::tell(&found, 30, &core.lines);
        clock.lap("audit");
    }
    if o.sheet && plain {
        let ask = crate::inspect::Ask { own: None, show: crate::inspect::SHOW.map(String::from).to_vec(), from: None, cut: Value::Null, lines: &core.lines, most: 8, wide: 0 };
        let (pic, cells) = crate::inspect::picture(st, &crate::space::World::of(st), &sc, &found, &ask)?;
        crate::cmd_io::save_png(&dir.join(OWN[1]), &pic)?;
        j["cells"] = json!(cells);
        clock.lap("sheet");
    }
    if let (Some(key), Some(k)) = (key, &core.keep) {
        let mut b = Out::default();
        b.text(&j.to_string());
        let x = std::fs::read(dir.join(OWN[1])).unwrap_or_default();
        b.word(x.len() as u32);
        b.bytes(&x);
        k.save(key, "v", &b.0);
    }
    if !j["issues"].is_null() {
        report["issues"] = j["issues"].clone();
    }
    if !j["cells"].is_null() {
        core.pics.push((dir.join(OWN[1]), j["cells"].clone()));
    }
    Ok(back(&j))
}
