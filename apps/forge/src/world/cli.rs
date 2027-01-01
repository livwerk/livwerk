use super::export::{Ask, export};
use crate::script::Core;
use engine_api::{ApiError, Value, json};
use engine_jshost::Js;
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

type Open<'a> = &'a dyn Fn(Core) -> Result<(Rc<RefCell<Core>>, Js), ApiError>;

impl Ask {
    pub fn flag(&mut self, name: &str, it: &mut dyn Iterator<Item = String>) -> Result<bool, ApiError> {
        let bad = |how: &str| ApiError::bad_args(format!("{name} requires {how}"));
        match name {
            "--tile" => {
                for t in it.next().unwrap_or_default().split([',', ' ']).filter(|t| !t.is_empty()) {
                    let l: Vec<u32> = t.split('/').filter_map(|x| x.parse().ok()).collect();
                    self.only.push(l.try_into().map_err(|_| bad("level/column/row, such as 0/3/4"))?);
                }
            }
            "--near" => {
                let l: Vec<f64> = it.next().unwrap_or_default().split(',').filter_map(|x| x.trim().parse().ok()).collect();
                self.near = Some(l.try_into().map_err(|_| bad("x,z,radius in meters"))?);
            }
            "--check" => self.check = it.next().and_then(|n| n.parse().ok()).ok_or_else(|| bad("a number of tiles to build again on their own"))?,
            "--fresh" => self.fresh = true,
            _ => return Ok(false),
        }
        Ok(true)
    }
}

fn told(v: &Value) -> String {
    let n = |k: &str| v[k].as_u64().unwrap_or(0);
    let secs = n("ms") as f64 / 1000.0;
    if v["files"].is_null() {
        return format!("{}  nothing changed: {} tiles, {secs:.1} s", v["path"].as_str().unwrap_or_default(), n("tiles"));
    }
    let mut l = vec![
        format!("{}  {} tiles, {:.1} MB ({:.1} MB in {} shared files, index {:.0} KB), {secs:.1} s", v["path"].as_str().unwrap_or_default(), n("tiles"), n("bytes") as f64 / 1e6, n("shared") as f64 / 1e6, n("files"), n("index") as f64 / 1e3),
        format!("Built {}, unchanged {}, open sea {}, old files removed {}", n("built"), n("same"), n("empty"), n("removed")),
    ];
    if let Some(c) = v["checked"].as_array() {
        let d = v["differ"].as_array().map_or(0, Vec::len);
        l.push(if d == 0 { format!("{} tiles built on their own match the whole world byte for byte", c.len()) } else { format!("{d} of {} tiles built on their own differ: {}. The recipe reads something other than its position and seed", c.len(), v["differ"]) });
    }
    l.join("\n")
}

pub fn run(mut core: Core, dir: &Path, ask: &Ask, open: Open) -> Result<String, ApiError> {
    core.asked["world"] = json!({"export": true});
    core.libs.outs.push(dir.to_path_buf());
    let (json, vars, draft, asked, libs) = (core.json, core.vars.clone(), core.draft, core.asked.clone(), core.libs.clone());
    let (core, mut js) = open(core)?;
    let again = || {
        let (reg, ctx) = crate::boot_with(&[]);
        let mut c = Core::new(reg, ctx);
        (c.vars, c.draft, c.asked, c.libs) = (vars.clone(), draft, asked.clone(), libs.clone());
        open(c)
    };
    let v = export(&mut js, &core, dir, ask, &again)?;
    if json { Ok(v.to_string()) } else { Ok(told(&v)) }
}
