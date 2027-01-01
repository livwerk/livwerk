use engine_api::{ApiError, Command, Param, Registry};
use std::sync::atomic::{AtomicBool, Ordering};

static ON: AtomicBool = AtomicBool::new(false);

const ENGINE: &[&str] = &["camera.look", "fog.set", "light.env", "light.envmap", "light.list", "light.rig", "light.set", "look.params", "render.set", "style.set"];

const PARAMS: &[(&str, &[&str])] = &[("render.set", &["background", "dof", "focus", "exposure"]), ("light.envmap", &["path", "rotate", "gain", "background", "off"])];

pub fn set(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

pub const CORE: [&str; 48] = [
    "mesh.box", "mesh.cylinder", "mesh.sphere", "mesh.lathe", "mesh.extrude", "mesh.sweep", "mesh.text", "mesh.tree", "mesh.heightfield", "mesh.raw",
    "mesh.boolean", "mesh.bevel", "mesh.place", "mesh.array", "mesh.mirror", "mesh.move", "mesh.join", "mesh.delete", "mesh.fuse",
    "sculpt.form", "sculpt.stroke", "sculpt.folds", "sculpt.hand", "sculpt.remesh",
    "stone.rock", "stone.break", "stone.weather", "stone.joints", "garment.drape", "scatter.crowd",
    "tex.surface", "tex.from_image", "tex.load", "mat.set", "uv.box", "uv.unwrap", "bake.layers", "bake.grime",
    "camera.look", "film.sky", "film.render", "light.set", "render.set",
    "file.load", "file.save", "ref.solve", "ref.compare", "print.check",
];

const _: () = assert!(CORE.len() <= 50, "At most 50 core commands. Prefer a library part");

const PRIVATE: &[&str] = &["figure.", "hair."];

pub fn modelling(c: &Command) -> bool {
    (c.plugin == "forge" && !PRIVATE.iter().any(|p| c.name.starts_with(p))) || ENGINE.contains(&c.name)
}

pub fn shown(c: &Command) -> bool {
    !on() || modelling(c)
}

pub fn params(c: &Command) -> Vec<&Param> {
    let only = PARAMS.iter().find(|p| on() && p.0 == c.name).map(|p| p.1);
    c.params.iter().filter(|p| only.is_none_or(|l| l.contains(&p.name))).collect()
}

pub fn info<'a>(reg: &'a Registry, name: &str) -> Option<&'a Command> {
    reg.command_info(name).filter(|c| shown(c))
}

pub fn commands(reg: &Registry) -> impl Iterator<Item = &Command> {
    reg.commands().filter(|c| shown(c))
}

pub fn check(reg: &Registry, name: &str) -> Result<(), ApiError> {
    if !on() || info(reg, name).is_some() {
        return Ok(());
    }
    let (group, last) = name.split_once('.').unwrap_or((name, ""));
    let near: Vec<&str> = commands(reg).map(|c| c.name).filter(|n| n.split_once('.').is_some_and(|(g, l)| g == group || (!last.is_empty() && l == last))).take(12).collect();
    Err(ApiError::not_found(format!("Unknown command {name}")).with("similar", near).hint("livwerk help groups lists them"))
}
