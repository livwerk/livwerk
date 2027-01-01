use crate::script::Core;
use engine_api::{ApiError, json};
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

#[path = "cards.rs"]
pub(crate) mod cards;

pub fn read(mut core: Core, args: &[String]) -> Result<String, ApiError> {
    let usage = || ApiError::bad_args("Usage: livwerk inspect parts/foo.livwerk.js --describe [--preset library] [--param width] [--slot handle] [--contract]");
    let [src, flag, options @ ..] = args else { return Err(usage()) };
    if flag != "--describe" || !crate::pkg::script_name(src) {
        return Err(usage());
    }
    let (options, target) = match options {
        [key, out] if key == "--card" => (&options[..0], Some(out)),
        _ => (options, None),
    };
    let whole = target.is_some() || options.iter().any(|o| o == "--contract");
    let options: Vec<String> = options.iter().filter(|o| *o != "--contract").cloned().collect();
    let mut filter = json!({});
    let mut preset = None;
    for pair in options.chunks(2) {
        let [key, name] = pair else { return Err(usage()) };
        let key = match key.as_str() {
            "--preset" if preset.is_none() && !name.is_empty() && !name.starts_with("--") => {
                preset = Some(json!(name));
                continue;
            }
            "--param" => "param",
            "--slot" => "slot",
            _ => return Err(usage()),
        };
        if !filter[key].is_null() || name.is_empty() || name.starts_with("--") {
            return Err(usage());
        }
        filter[key] = json!(name);
    }
    if whole {
        filter["contract"] = json!(true);
    }
    let path = Path::new(src);
    if !path.is_file() {
        return Err(ApiError::not_found(format!("No part file {src}")));
    }
    let start = crate::pkgs::start(Some(src))?;
    core.project = crate::pkgs::told(&start.forge);
    core.asked["render"] = json!(false);
    core.quiet = true;
    core.capture = Some(Vec::new());
    core.libs.around(path);
    let mut file = engine_jshost::tidy(&std::path::absolute(path).map_err(|e| ApiError::bad_args(e.to_string()))?);
    if crate::jslib::is(&file) {
        file = core.libs.admit(&file).map_err(|e| ApiError::new("lock", e))?;
    }
    let home = file.parent().ok_or_else(usage)?;
    let parts = if file.file_name().is_some_and(|n| crate::pkg::part_name(n)) { home.parent().unwrap_or(home) } else { home };
    core.libs.parts.insert(0, parts.to_path_buf());
    let entry = engine_jshost::tidy(&crate::temp().join(format!("livwerk-{}.mjs", crate::pid())));
    let spec = json!(format!("part-at:{}", file.display()));
    let query = match preset {
        None => format!("scene.describe(factory, {filter})"),
        Some(name) => format!(r#"(() => {{
            const filter = {filter};
            const result = scene.describe(factory.derive({{preset: {name}}}), filter);
            const before = scene.describe(factory, filter).params;
            result.changed = Object.keys(result.params).filter(k =>
                JSON.stringify(before[k].value) !== JSON.stringify(result.params[k].value));
            return result;
        }})()"#),
    };
    core.libs.overlay.insert(entry.clone(), format!(
        "import {{ scene }} from 'livwerk'; import factory from {spec}; export default JSON.stringify({query});"
    ));
    let core = Rc::new(RefCell::new(core));
    let error = |e| ApiError::new("script", crate::jslib::named(e));
    let mut js = crate::env::env(core.clone()).map_err(error)?;
    if !whole {
        core.borrow_mut().reg = Default::default();
    }
    let description = js.import_result(&entry).map_err(error)?;
    match target {
        Some(out) => cards::save(&file, out, &description),
        None => Ok(description),
    }
}
