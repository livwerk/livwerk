use crate::pkg::Libs;
use crate::scene::RScene;
use crate::env::env;
use crate::script::{Core, run_src};
use crate::stage::{Stage, Tex};
use crate::view::{Mode, sheet};
use engine_api::{Value, json};
use engine_core_mesh::v::*;
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

const MOST: usize = 24;
const GAP: u32 = 2;

pub struct Ask<'a> {
    pub src: &'a str,
    pub libs: &'a Libs,
    pub vars: &'a serde_json::Map<String, Value>,
    pub axes: Vec<(String, Vec<Value>)>,
    pub draft: bool,
    pub keep: bool,
    pub cell: u32,
}

struct Shown {
    sc: Option<RScene>,
    line: Value,
}

fn one(o: &Ask, more: &[(String, Value)]) -> Result<Shown, String> {
    let (reg, ctx) = crate::boot_with(&[]);
    let mut core = Core::new(reg, ctx);
    (core.quiet, core.terse, core.draft) = (true, true, o.draft);
    core.capture = Some(Vec::new());
    core.libs = o.libs.clone();
    core.vars = o.vars.clone();
    core.vars.extend(more.iter().cloned());
    core.keep = crate::keep::dir_default().filter(|_| o.keep).and_then(crate::keep::Keep::open);
    let core = Rc::new(RefCell::new(core));
    let mut js = env(core.clone())?;
    let done = run_src(&mut js, &core, o.src);
    let c = core.borrow();
    if !c.libs.missing.is_empty() {
        return Err(json!({"ok": false, "missing": c.libs.missing}).to_string());
    }
    let vars: serde_json::Map<String, Value> = more.iter().cloned().collect();
    if let Err(e) = done {
        return Ok(Shown { sc: None, line: json!({"vars": vars, "error": e.lines().next().unwrap_or_default()}) });
    }
    let st = c.ctx.get::<Stage>();
    let ids: Vec<String> = st.objs.keys().cloned().collect();
    let sc = RScene::quick(st, &ids);
    let tris: usize = st.objs.values().map(|x| x.mesh.nt() * x.copies()).sum();
    let issues: Vec<String> = crate::ask::list(st, o.draft, &None).iter().take(12).map(|(i, n)| crate::audit::worded(i, *n)).collect();
    let mut line = json!({"vars": vars, "tris": tris, "size": sub(sc.hi, sc.lo).map(|x| (x * 1000.0).round() / 1000.0)});
    if !issues.is_empty() {
        line["issues"] = json!(issues);
    }
    Ok(Shown { sc: (tris > 0).then_some(sc), line })
}

pub fn vary(o: &Ask, dir: &Path) -> Result<String, String> {
    let n: usize = o.axes.iter().map(|a| a.1.len()).product();
    if o.axes.is_empty() || n == 0 {
        return Err("Usage: livwerk vary <script | part:name> name=value,value,value [name=value,value] --out <directory>".into());
    }
    if n > MOST {
        return Err(format!("{n} combinations exceed the limit of {MOST}. Use fewer values"));
    }
    let cols = if o.axes.len() > 1 { o.axes[0].1.len() } else { (1..=n).find(|c| c * c >= n).unwrap_or(1) };
    let mut all = Vec::new();
    for i in 0..n {
        let mut k = i;
        let more: Vec<(String, Value)> = o.axes.iter().map(|(name, vals)| {
            let v = vals[k % vals.len()].clone();
            k /= vals.len();
            (name.clone(), v)
        }).collect();
        all.push(one(o, &more)?);
    }
    let (lo, hi) = all.iter().filter_map(|s| s.sc.as_ref()).fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), s| (vmin(l, s.lo), vmax(h, s.hi)));
    let (rows, step) = (n.div_ceil(cols) as u32, o.cell + GAP);
    let mut pic = Tex::new(cols as u32 * step - GAP, rows * step - GAP, true);
    pic.px.fill(255);
    let mode = Mode::parse("shaded").map_err(|e| e.msg)?;
    let mut out = Vec::new();
    for (i, s) in all.into_iter().enumerate() {
        if let Some(mut sc) = s.sc {
            (sc.lo, sc.hi) = (lo, hi);
            let t = sheet(&sc, &["iso".into()], o.cell, 2, mode).map_err(|e| e.msg)?.0;
            crate::reel_out::paste(&mut pic, &t, (i % cols) as u32 * step, (i / cols) as u32 * step);
        }
        out.push(s.line);
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("Cannot create {}: {e}", dir.display()))?;
    let png = dir.join("vary.png");
    crate::cmd_io::save_png(&png, &pic).map_err(|e| e.msg)?;
    let all = json!({"picture": png.display().to_string(), "cols": cols, "rows": rows, "cell": o.cell, "list": out});
    std::fs::write(dir.join("vary.json"), all.to_string()).map_err(|e| format!("Cannot write vary.json: {e}"))?;
    let told: Vec<String> = out.iter().enumerate().map(|(i, l)| {
        let v = l["vars"].as_object().into_iter().flatten().map(|(k, v)| format!("{k}={}", v.as_str().map_or_else(|| v.to_string(), str::to_string))).collect::<Vec<_>>().join(" ");
        let more = match l["error"].as_str() {
            Some(e) => format!("error: {e}"),
            None => format!("{} triangles{}", l["tris"], l["issues"].as_array().map_or(String::new(), |x| format!(", {} issues: {}", x.len(), x[0].as_str().unwrap_or_default()))),
        };
        format!("row {} column {}  {v}  {more}", i / cols + 1, i % cols + 1)
    }).collect();
    if out.iter().all(|l| l["error"].is_string()) {
        return Err(format!("Every combination failed\n{}", told.join("\n")));
    }
    Ok(format!("{}  {} variants at the same scale\n{}", png.display(), n, told.join("\n")))
}
