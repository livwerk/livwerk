use crate::script::{Core, ForgeBridge};
use engine_jshost::Js;
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

const ROOM: usize = 6 << 30;

const KIT: &[(&str, &str)] = &[
    ("frame.js", include_str!("kit/frame.js")),
    ("rules.js", include_str!("kit/rules.js")),
    ("piece.js", include_str!("kit/piece.js")),
    ("shape.js", include_str!("kit/shape.js")),
    ("build.js", include_str!("kit/build.js")),
    ("place.js", include_str!("kit/place.js")),
    ("look.js", include_str!("kit/look.js")),
    ("asset.js", include_str!("kit/asset.js")),
    ("curve.js", include_str!("kit/curve.js")),
    ("act.js", include_str!("kit/act.js")),
    ("timeline.js", include_str!("kit/timeline.js")),
    ("joint.js", include_str!("kit/joint.js")),
    ("cast.js", include_str!("kit/cast.js")),
    ("lights.js", include_str!("kit/lights.js")),
    ("limbs.js", include_str!("kit/limbs.js")),
    ("moves.js", include_str!("kit/moves.js")),
    ("event.js", include_str!("kit/event.js")),
    ("draw.js", include_str!("kit/draw.js")),
    ("seat.js", include_str!("kit/seat.js")),
    ("clay.js", include_str!("kit/clay.js")),
    ("sim.js", include_str!("kit/sim.js")),
    ("cord.js", include_str!("kit/cord.js")),
    ("pour.js", include_str!("kit/pour.js")),
    ("flow.js", include_str!("kit/flow.js")),
    ("air.js", include_str!("kit/air.js")),
    ("land.js", include_str!("kit/land.js")),
    ("film.js", include_str!("kit/film.js")),
    ("post.js", include_str!("kit/post.js")),
    ("tone.js", include_str!("kit/tone.js")),
    ("looks.js", include_str!("kit/looks.js")),
    ("render.js", include_str!("kit/render.js")),
    ("emit.js", include_str!("kit/emit.js")),
    ("unit.js", include_str!("kit/unit.js")),
    ("gear.js", include_str!("kit/gear.js")),
    ("seal.js", include_str!("kit/seal.js")),
    ("csg.js", include_str!("kit/csg.js")),
    ("port.js", include_str!("kit/port.js")),
    ("mate.js", include_str!("kit/mate.js")),
    ("stairs.js", include_str!("kit/stairs.js")),
    ("roofs.js", include_str!("kit/roofs.js")),
    ("plan.js", include_str!("kit/plan.js")),
    ("slots.js", include_str!("kit/slots.js")),
    ("params.js", include_str!("kit/params.js")),
    ("query.js", include_str!("kit/query.js")),
    ("graph.js", include_str!("kit/graph.js")),
    ("snow.js", include_str!("kit/snow.js")),
    ("curvy.js", include_str!("kit/curvy.js")),
    ("panel.js", include_str!("kit/panel.js")),
    ("sweep.js", include_str!("kit/sweep.js")),
    ("faces.js", include_str!("kit/faces.js")),
    ("room.js", include_str!("kit/room.js")),
    ("scene.js", include_str!("kit/scene.js")),
    ("time.js", include_str!("kit/time.js")),
    ("crowd.js", include_str!("kit/crowd.js")),
    ("budget.js", include_str!("kit/budget.js")),
    ("stock.js", include_str!("kit/stock.js")),
    ("fur.js", include_str!("kit/fur.js")),
    ("ware.js", include_str!("kit/ware.js")),
    ("soft.js", include_str!("kit/soft.js")),
    ("low.js", include_str!("kit/low.js")),
    ("vet.js", include_str!("kit/vet.js")),
    ("select.js", include_str!("kit/select.js")),
    ("mount.js", include_str!("kit/mount.js")),
    ("socket.js", include_str!("kit/socket.js")),
    ("mods.js", include_str!("kit/mods.js")),
    ("fitting.js", include_str!("kit/fitting.js")),
    ("skin.js", include_str!("kit/skin.js")),
    ("along.js", include_str!("kit/along.js")),
    ("matter.js", include_str!("kit/matter.js")),
    ("mats.js", include_str!("kit/mats.js")),
    ("pattern.js", include_str!("kit/pattern.js")),
    ("state.js", include_str!("kit/state.js")),
    ("track.js", include_str!("kit/track.js")),
    ("lookup.js", include_str!("kit/lookup.js")),
    ("extract.js", include_str!("kit/extract.js")),
    ("design.js", include_str!("kit/design.js")),
    ("regions.js", include_str!("kit/regions.js")),
    ("frames.js", include_str!("kit/frames.js")),
    ("spans.js", include_str!("kit/spans.js")),
    ("arrays.js", include_str!("kit/arrays.js")),
    ("paths.js", include_str!("kit/paths.js")),
    ("sections.js", include_str!("kit/sections.js")),
    ("features.js", include_str!("kit/features.js")),
    ("carve.js", include_str!("kit/carve.js")),
    ("revise.js", include_str!("kit/revise.js")),
    ("verify.js", include_str!("kit/verify.js")),
    ("furniture.js", include_str!("kit/furniture.js")),
    ("building.js", include_str!("kit/building.js")),
    ("machine.js", include_str!("kit/machine.js")),
    ("casing.js", include_str!("kit/casing.js")),
    ("archive.js", include_str!("kit/archive.js")),
    ("restore.js", include_str!("kit/restore.js")),
    ("style.js", include_str!("kit/style.js")),
    ("opening.js", include_str!("kit/opening.js")),
    ("axle.js", include_str!("kit/axle.js")),
    ("body.js", include_str!("kit/body.js")),
    ("of.js", include_str!("kit/of.js")),
    ("operate.js", include_str!("kit/operate.js")),
    ("goals.js", include_str!("kit/goals.js")),
    ("graft.js", include_str!("kit/graft.js")),
    ("instance.js", include_str!("kit/instance.js")),
    ("contract.js", include_str!("kit/contract.js")),
    ("world.js", include_str!("kit/world.js")),
    ("world_tiles.js", include_str!("kit/world_tiles.js")),
    ("unsaved.js", include_str!("kit/unsaved.js")),
    ("last.js", include_str!("kit/last.js")),
    ("gather.js", include_str!("kit/gather.js")),
];

pub fn env(core: Rc<RefCell<Core>>) -> Result<Js, String> {
    let shared = include_str!("../../../ts/engine/step.js").replace("export ", "");
    let mut source = format!("(function() {{\n\"use strict\";\n{shared}\nreturn ");
    let (start, end) = include_str!("runtime.js").split_once("LIVWERK_KIT();").unwrap();
    source.push_str(start);
    source.push_str(include_str!("kit/fast.js"));
    source.push_str(include_str!("script.js"));
    source.push_str(&format!("K.defs = {};\n", crate::defs::text()));
    source.push_str(&format!("K.packs = {};\n", include_str!("kit/styles.json").trim_end()));
    source.push_str(&format!("K.matters = {};\n", include_str!("kit/matters.json").trim_end()));
    let dev = crate::setting("KIT").and_then(|v| v.into_string().ok());
    for (name, src) in KIT {
        let own = dev.as_ref().and_then(|d| std::fs::read_to_string(Path::new(d).join(name)).ok());
        if let (Some(t), Some(k)) = (&own, &mut core.borrow_mut().keep) { k.also(t); }
        source.push_str(own.as_deref().unwrap_or(src));
        source.push('\n');
    }
    source.push_str(end);
    source.push_str(";})()");
    let mut js = Js::model(Box::new(ForgeBridge(core.clone())), &source)?;
    js.guard(Duration::from_secs(crate::jslib::seconds()), ROOM, crate::jslib::stuck);
    core.borrow_mut().libs.names = js.action("names", "")?;
    Ok(js)
}
