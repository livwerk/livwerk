use engine_api::json;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const COMMIT: &str = match option_env!("LIVWERK_COMMIT") { Some(id) => id, None => "unknown" };

pub fn line(as_json: bool) -> String {
    let gpu = cfg!(all(feature = "gpu", not(target_arch = "wasm32")));
    if as_json {
        json!({"version": VERSION, "gpu": gpu, "commit": COMMIT}).to_string()
    } else {
        format!("livwerk {VERSION} ({COMMIT}{})", if gpu { ", GPU rendering" } else { "" })
    }
}
