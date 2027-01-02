use crate::book::CHECKS;
use crate::digest::{Hash, Pack, Sink};
use crate::script::Core;
use crate::stage::Stage;
use crate::voice::{cry, tell};
use engine_api::{ApiError, Value, json};
use engine_core_mesh::v::*;
use std::path::{Path, absolute};
use std::time::Instant;

pub const OWN: [&str; 5] = ["model.glb", "sheet.png", "report.json", "budget.png", "fmesh/model.fmesh"];

pub struct Opts {
    pub sheet: bool,
    pub check: bool,
    pub views: Vec<String>,
    pub cell: u32,
    pub fmesh: bool,
    pub plan_tune: bool,
    pub pack: bool,
}

impl Default for Opts {
    fn default() -> Opts {
        Opts { sheet: true, check: true, views: Vec::new(), cell: 0, fmesh: false, plan_tune: false, pack: false }
    }
}

fn place_of(text: &str) -> Option<String> {
    let mut l = crate::jslib::spots(text).filter(|x| !x.1.contains("livwerk-query-"));
    Some(match l.next()? {
        (None, at) => format!("at {at}"),
        (Some(_), at) => l.find(|x| x.0.is_none()).map_or_else(|| format!("in library at {at}"), |x| format!("at {}, in library at {at}", x.1)),
    })
}

pub fn told(core: &Core, text: &str) -> ApiError {
    if !core.libs.missing.is_empty() {
        return ApiError::new("missing", format!("Missing {}", core.libs.lacking())).hint("Place parts in parts/<name>.livwerk.js and assets in assets/<name>/ with asset.json alongside the script, or specify --parts and --assets");
    }
    let hit = core.last_err.as_ref().filter(|e| text.contains(&e.msg));
    let head = text.lines().take_while(|l| !l.trim_start().starts_with("at ") && !l.trim_start().starts_with("Hint:") && !l.trim_start().starts_with("Context:")).collect::<Vec<_>>().join("\n");
    let text = place_of(text).map_or(head.clone(), |p| format!("{head} ({p})"));
    let old = text.contains("Material cannot be a string") || text.contains("材质不能写成一句话") || text.contains("tex.pbr");
    let text = if old { text + &worded(core) } else { text };
    let hint = hit.map(|e| e.hint.clone()).filter(|h| !h.is_empty()).unwrap_or_else(|| if head.contains("help ") { String::new() } else { page_of(&head) });
    let text = clipped(text.trim_start_matches("Error: "));
    ApiError::new(hit.map_or("script_error", |e| e.code), text).hint(hint)
}

fn clipped(s: &str) -> String {
    const MOST: u32 = 190;
    let mut used = 0;
    let end = s.char_indices().find(|(_, c)| { used += crate::context::weight(*c); used > MOST * 100 }).map_or(s.len(), |x| x.0);
    if end == s.len() { s.to_string() } else { format!("{}…", &s[..end]) }
}

fn page_of(msg: &str) -> String {
    const PAGES: &[(&str, &[&str])] = &[
        ("motion", &["go does not", " go ", "keys ", "attach", "follow ", "release ", "animate ", "event ", "draw "]),
        ("character", &["bone", "rig ", "play ", "pose ", "face shape"]),
        ("export budget", &["预算", "budget", "detail"]),
        ("crowd", &["crowd"]),
        ("parts parameters", &["--var", "params", "tune", "零件参数", "part parameter"]),
        ("materials basic", &["look", "材质", "颜色", "on 的第", "tex.pbr", "material", "color", "colour"]),
        ("parts files", &["零件文件", "预设", "part:", "没有参数", "part file", "preset", "has no parameter"]),
        ("assets", &["asset:", "素材", "asset "]),
        ("repetition", &["both", "corners", "around", "row", "scatter", "group", "fuse", "cut "]),
        ("shapes", &["lathe", "plate", "slab", "section", "tube", "ribbon", "limb", "圆角", "没给尺寸", "missing dimensions", "round", "路径", "path point", "radius", "bevel"]),
        ("export render", &["render", "snow", "雪落", "这档"]),
        ("film", &["shot", "镜头", "film", " go ", "camera shot"]),
        ("physics", &["fall", "break", "settle", "物理", "physics"]),
        ("joints hinge", &["hinge", "rail", "collide"]),
        ("scene", &["scene.", "没有叫", "剖面", "机位", "不在场景里", "not in the scene", "no part named", "camera position"]),
        ("placement relation", &["lean", "turn", "slide", "射线", "摆", "靠", "挂点", "anchor", "ray ", "lay(", "left", "right", "偏"]),
    ];
    let own = msg.strip_prefix("Error: ").unwrap_or("").to_ascii_lowercase();
    PAGES.iter().find(|(_, l)| !own.is_empty() && l.iter().any(|w| own.contains(w))).map_or(String::new(), |(p, _)| format!("See livwerk help {p}"))
}

fn worded(core: &Core) -> String {
    let marks = ["look(\"", "look('", "look(`", "mat: \"", "mat: '", "tex.pbr("];
    let l: Vec<String> = core.libs.sources.keys().filter_map(|p| {
        let text = std::fs::read_to_string(p).ok()?;
        let rows: Vec<String> = text.lines().enumerate().filter(|(_, l)| marks.iter().any(|m| l.contains(m))).map(|(i, _)| (i + 1).to_string()).collect();
        (!rows.is_empty()).then(|| format!("{} line(s) {}", p.file_name().unwrap_or_default().to_string_lossy(), rows.join(", ")))
    }).collect();
    if l.is_empty() { String::new() } else { format!(". Other material strings: {}", l.join("; ")) }
}

fn objects(st: &Stage) -> (Vec<Value>, usize, Value) {
    let (mut out, mut tris) = (Vec::new(), 0);
    let mut all: Option<(V3, V3)> = None;
    let list: Vec<(&String, &crate::stage::Obj)> = st.objs.iter().collect();
    let told = crate::par::rows(list.len() as u32, &|i| {
        let (id, o) = list[i as usize];
        CHECKS.of(st.objs.digest_of(id).unwrap_or(0) ^ st.scans.contains(id) as u128, || {
            let mut r = engine_core_mesh::check::check(&o.mesh, 1e-5);
            if !r.closed() {
                r = Some(engine_core_mesh::check::check(&o.mesh, 0.0)).filter(|x| x.closed()).unwrap_or(r);
            }

            r.uv_degenerate = 0;
            r.bad_weights = 0;
            if r.degenerate <= 24 { r.degenerate = 0; }
            let mut problems = r.problems();
            if st.scans.contains(id) {
                problems.clear();
            } else if r.boundary_edges > 0 {
                problems.push(format!("{} open edges (only seal for 3D printing)", r.boundary_edges));
            }
            std::sync::Arc::new(json!({"verts": r.verts, "tris": r.tris, "closed": r.closed(), "problems": problems}).to_string())
        })
    });
    for ((id, o), r) in list.into_iter().zip(told) {
        let r: Value = serde_json::from_str(&r).unwrap_or_default();
        let each = r["tris"].as_u64().unwrap_or(0) as usize * o.copies();
        let m = o.bounds();
        if o.mesh.nv() > 0 {
            all = Some(all.map_or(m, |(l, h)| (vmin(l, m.0), vmax(h, m.1))));
        }
        tris += each;
        let mut j = json!({"id": id, "verts": r["verts"], "tris": each, "size": sub(m.1, m.0), "closed": r["closed"], "problems": r["problems"]});
        if !o.inst.is_empty() {
            j["instances"] = json!(o.inst.len());
        }
        out.push(j);
    }
    (out, tris, all.map_or(json!([0, 0, 0]), |(l, h)| json!(sub(h, l))))
}

fn gather(l: &[String]) -> Vec<String> {
    let mut out: Vec<(String, String, Vec<String>)> = Vec::new();
    for w in l {
        let mut p = w.splitn(3, ':');
        let (a, b, c) = (p.next().unwrap_or("").trim(), p.next().unwrap_or("").trim(), p.next().map(str::trim));
        let Some(c) = c.filter(|_| b.len() < 40) else {
            out.push((String::new(), w.clone(), Vec::new()));
            continue;
        };
        match out.iter_mut().find(|x| x.0 == a && x.1 == c && !x.2.is_empty()) {
            Some(x) => x.2.push(b.into()),
            None => out.push((a.into(), c.into(), vec![b.into()])),
        }
    }
    out.into_iter().map(|(a, c, ids)| match ids.len() {
        0 => c,
        1 => format!("{a}: {}: {c}", ids[0]),
        n if n <= 6 => format!("{a}: {}: {c}", ids.join(", ")),
        n => format!("{a}: {} ({n} total): {c}", ids[..5].join(", ")),
    }).collect()
}

fn mark(core: &Core) -> Value {
    let st = core.ctx.get::<Stage>();
    let skin: std::collections::BTreeMap<&String, u128> = st.mats.iter().map(|(n, m)| {
        let mut h = Hash::default();
        m.put(&mut h);
        for t in [&m.base_tex, &m.normal_tex, &m.data_tex, &m.emit_tex, &m.ao_tex].into_iter().flatten().filter_map(|t| st.texs.get(t)) {
            t.put(&mut h);
        }
        (n, h.end())
    }).collect();
    let mut all = Hash::default();
    let mut objs = serde_json::Map::new();
    for (id, o) in &st.objs {
        let mut h = Hash::default();
        h.text(&format!("{:x}", st.objs.digest_of(id).unwrap_or(0)));
        o.mesh.mats.iter().filter_map(|m| skin.get(m)).for_each(|x| h.text(&format!("{x:x}")));
        let x = h.end();
        all.text(&format!("{id}{x:x}"));
        if objs.len() < 60 {
            objs.insert(id.clone(), json!(format!("{:08x}", x as u32)));
        }
    }
    json!({"livwerk": env!("CARGO_PKG_VERSION"), "src": format!("{:016x}", crate::fnv(format!("{:x}{:?}{}", core.libs.mark(), core.vars, core.draft).as_bytes())), "sum": format!("{:016x}", all.end() as u64), "objs": objs})
}

pub(crate) mod output;

fn textures(b: &[u8]) -> Option<Value> {
    let n = u32::from_le_bytes([b[12], b[13], b[14], b[15]]) as usize;
    let text = std::str::from_utf8(&b[20..20 + n]).ok()?;
    if !text.contains("\"images\":[") { return None; }
    let j: Value = serde_json::from_str(text).ok()?;
    let size = |i: usize| j["bufferViews"][j["images"][i]["bufferView"].as_u64()? as usize]["byteLength"].as_u64();
    let mut own = std::collections::BTreeSet::new();
    let mats: Vec<&Value> = j["materials"].as_array().into_iter().flatten().filter(|m| m["name"].as_str().is_some_and(|n| n.contains(crate::wear::OWN))).collect();
    for m in &mats {
        let mut look = vec![*m];
        while let Some(v) = look.pop() {
            match v {
                Value::Object(o) => o.iter().for_each(|(k, x)| if k.ends_with("Texture") { own.extend(x["index"].as_u64()) } else { look.push(x) }),
                Value::Array(l) => look.extend(l),
                _ => {}
            }
        }
    }
    let image = |t: u64| { let t = &j["textures"][t as usize]; t["source"].as_u64().or_else(|| t["extensions"].as_object()?.values().find_map(|e| e["source"].as_u64())) };
    let own: std::collections::BTreeSet<u64> = own.into_iter().filter_map(image).collect();
    let mb = |x: u64| (x as f64 / 1e4).round() / 100.0;
    let all: u64 = (0..j["images"].as_array()?.len()).filter_map(size).sum();
    (all > 0).then(|| json!({"mb": mb(all), "own": mats.len(), "own_mb": mb(own.iter().filter_map(|i| size(*i as usize)).sum())}))
}

pub struct Clock(Instant, Vec<(&'static str, f64)>);

impl Clock {
    pub fn lap(&mut self, what: &'static str) {
        self.1.push((what, (self.0.elapsed().as_secs_f64() * 1000.0).round()));
        self.0 = Instant::now();
    }
}

fn write_all(core: &mut Core, dir: &Path, o: &Opts, report: &mut Value) -> Result<(), ApiError> {
    let mut clock = Clock(Instant::now(), Vec::new());
    let st = core.ctx.get::<Stage>();
    let (objs, tris, size) = objects(st);
    clock.lap("objects");
    (report["materials"], report["note"]) = crate::support::brief(st);
    if st.style.is_object() {
        report["style"] = st.style.clone();
    }
    if crate::surface_more::capped(st) {
        report["capped"] = json!(true);
    }
    let used: std::collections::BTreeSet<String> = st.objs.values().flat_map(|o| o.mesh.mats.iter().cloned()).collect();
    (report["objects"], report["tris"], report["size"], report["mats"]) = (json!(objs), json!(tris), size, json!(used));
    if tris == 0 {
        if !core.asked["worlds"].is_null() {
            report["worlds"] = core.asked["worlds"].clone();
        } else if report["error"].is_null() {
            core.warn("Empty scene: model.glb and sheet.png were not written".into());
        }
        return Ok(());
    }
    if o.check || !cfg!(target_arch = "wasm32") {
        report["mark"] = mark(core);
    }
    clock.lap("mark");
    let (glb, name) = if o.fmesh { (dir.join(OWN[4]), OWN[4]) } else { (dir.join(OWN[0]), OWN[0]) };
    let mut told = report["mark"].clone();
    if !o.fmesh { told["view"] = crate::hand_off::viewer(core); }
    let save = || core.reg.call(&mut core.ctx, "file.save", &json!({"path": glb.display().to_string(), "compare": dir.join(OWN[3]).display().to_string(), "pack": o.pack, "textures": if o.pack { json!("jpg") } else { Value::Null }}));
    let (done, stats) = output::capture(&glb, told.clone(), save);
    let done = done?;
    if let Some(t) = stats {
        if !t.is_null() { report["textures"] = t; }
    } else if !o.fmesh {
        let b = std::fs::read(&glb).map_err(|e| crate::cmd_io::io_err("read file", &glb, e))?;
        if let Some(t) = textures(&b) { report["textures"] = t; }
        let (head, rest) = output::marked(&b, &told);
        std::fs::write(&glb, [head.as_slice(), rest].concat()).map_err(|e| crate::cmd_io::io_err("write file", &glb, e))?;
    }
    let mb = done["bytes"].as_f64().unwrap_or(0.0) / 1e6;
    for k in ["budget", "fmesh"].into_iter().filter(|k| done[*k].is_object()) {
        report[k] = done[k].clone();
    }
    if done["budget"].is_null() && mb > 60.0 {
        core.warn(format!("{name} is {mb:.0} MB, too large for mobile. Retry with --budget file=40"));
    }
    for n in ["engine_notes", "warnings"].iter().flat_map(|k| done[*k].as_array().into_iter().flatten()).filter_map(Value::as_str) {
        core.warn(format!("{name}: {n}"));
    }
    clock.lap("save");
    let back = crate::seen::see(core, dir, o, report, &mut clock)?;
    report["spent"] = clock.1.into_iter().collect::<std::collections::BTreeMap<_, _>>().into_iter().map(|(k, v)| (k.to_string(), json!(v))).collect::<serde_json::Map<_, _>>().into();
    if !back.is_empty() {
        let l: Vec<String> = back.iter().take(12).map(|(i, k)| format!("{i}({:.0}%)", k * 100.0)).collect();
        core.warn(format!("Exposed backfaces (magenta in preview, invisible in viewer): {}. Use mesh.flip {{id}} for reversed faces or mat.set {{two_sided: true}} for sheets", l.join(", ")));
    }
    if o.sheet && (core.film.is_none() && o.cell > 0 || !o.views.is_empty()) {
        let mut a = json!({"path": dir.join(OWN[1]).display().to_string(), "cell": if o.cell > 0 { o.cell } else { 512 }});
        if !o.views.is_empty() {
            a["views"] = json!(o.views);
        }
        core.reg.call(&mut core.ctx, "view.sheet", &a)?;
    }
    Ok(())
}

fn stuck(core: &Core, msg: String) -> i32 {
    if core.json {
        tell!("{}", json!({"ok": false, "exit": 1, "error": {"code": "io", "msg": msg}}));
    } else {
        cry!("Error: {msg}");
    }
    1
}

pub fn finish(core: &mut Core, res: Result<(), String>, dir: &Path, o: &Opts, t0: Instant, src: &str) -> i32 {
    if let Err(e) = std::fs::create_dir_all(dir) {
        return stuck(core, format!("Cannot create directory {}: {e}", dir.display()));
    }
    let good = res.is_err() && std::fs::read_to_string(dir.join(OWN[2])).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()).is_some_and(|r| r["ok"] == true || r["kept"] == true) && dir.join(OWN[0]).is_file();
    for f in OWN.iter().filter(|_| !good) {
        let _ = std::fs::remove_file(dir.join(f));
    }
    let script = t0.elapsed().as_secs_f64() * 1000.0;
    let mut report = json!({"ok": true, "ms": 0, "tris": 0, "size": [0, 0, 0], "objects": [], "mats": [], "files": [], "warnings": []});
    let mut code = 0;
    if !core.libs.missing.is_empty() {
        report["missing"] = json!(core.libs.missing);
        core.last_err = None;
    }
    if res.is_err() {
        let st = core.ctx.get_mut::<Stage>();
        let left: Vec<String> = st.objs.keys().filter(|k| k.starts_with('_')).cloned().collect();
        left.iter().for_each(|k| drop(st.objs.remove(k)));
    }
    if let Err(e) = &res {
        let e = told(core, e);
        (report["ok"], report["error"], code) = (json!(false), json!({"code": e.code, "msg": e.msg, "hint": e.hint}), 1);
    } else if core.failed_checks > 0 {
        (report["ok"], code) = (json!(false), 3);
        report["error"] = json!({"code": "check_failed", "msg": format!("{} checks failed", core.failed_checks), "hint": "Fix the reported issues or disable strict checks in the script"});
    }
    if good {
        report["kept"] = json!(true);
        core.warn("model.glb and sheet.png are from the last successful run".into());
    }
    if let Err(e) = if good { Ok(()) } else { write_all(core, dir, o, &mut report) } {
        if code != 1 {
            (report["ok"], report["error"], code) = (json!(false), json!({"code": e.code, "msg": e.msg, "hint": e.hint}), 1);
        } else {
            core.warn(format!("Final save incomplete: {}", e.msg));
        }
    }
    let root = absolute(dir).unwrap_or_else(|_| dir.to_path_buf());
    let own = OWN.map(|f| root.join(f));
    report["files"] = json!(core.files.iter().filter(|f| !own.contains(f)).map(|f| f.display().to_string()).collect::<Vec<_>>());
    report["warnings"] = json!(gather(&core.warnings));
    if !core.checks.is_empty() {
        report["checks"] = json!(core.checks);
    }
    if let Some(l) = report["issues"].as_array().filter(|_| core.film.is_none()) {
        crate::steps::rate(src, l.len());
    }
    if let Some(f) = &core.film {
        report["film"] = f.clone();
    }
    if let Some(p) = &core.placed {
        report["scene"] = p.clone();
    }
    if core.draft {
        report["draft"] = json!(true);
    }
    if !core.params.is_empty() {
        report["params"] = json!(core.params);
    }
    if let Value::Array(l) = crate::unit::report(core) && !l.is_empty() {
        report["parts"] = Value::Array(l);
    }
    if code == 0 {
        let l = crate::locks::check(core, src);
        if !l.is_empty() {
            code = 3;
            cry!("{}\nUse --accept for intentional changes", l.join("\n"));
            report["locked"] = json!(l);
        }
    }
    if code == 0 && o.plan_tune && let Err(msg) = crate::rewrite::plan(core, src, dir) {
        (report["ok"], report["error"], code) = (json!(false), json!({"code": "tune", "msg": msg}), 1);
    }
    if code != 1 && !core.preview && core.film.is_none() {
        let l = crate::changes::since(core, src);
        if !l.is_empty() {
            report["changes"] = json!(l);
        }
    }
    let pics = core.pics.clone();
    crate::imprint::stamp(core, src, &pics);
    report["incremental"] = crate::unit::incremental(core, src, code == 0 && !core.preview);
    if let Some(k) = &core.keep {
        report["reused"] = json!({"commands": k.hits, "saved_ms": k.saved_ms.round()});
        k.tidy(core.started);
    }
    if report["spent"].is_object() {
        report["spent"]["script"] = json!(script.round());
    }
    report["ms"] = json!((t0.elapsed().as_secs_f64() * 1000.0).round());
    let text = serde_json::to_string_pretty(&report).unwrap_or_default();
    if let Err(e) = std::fs::write(dir.join(OWN[2]), text) {
        return stuck(core, format!("Cannot write report.json: {e}"));
    }
    if core.json {
        tell!("{}", crate::outro::digest(core, &report, Some(dir), code));
    } else if code == 1 {
        cry!("Error: {}", report["error"]["msg"].as_str().unwrap_or_default());
        if let Some(h) = report["error"]["hint"].as_str().filter(|h| !h.is_empty()) {
            cry!("Hint: {h}");
        }
    } else {
        crate::outro::tell(core, &report, dir, src);
    }
    code
}
