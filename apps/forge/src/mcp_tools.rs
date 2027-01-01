use crate::mcp::{Reply, listen};
use engine_api::{ApiError, Plugin, Value, json};
use std::path::{Path, PathBuf};
use std::time::Duration;

const ABOUT: &str = "Livwerk builds parametric 3D models from .livwerk.js files on disk. Loop: edit the file, build, view, query issues, pick a pixel to find its source line, edit, build again, compare. Before writing model code call help with topic guide; the API is not guessable. Units are meters, +Y up, front faces +Z. Paths may be absolute or relative to the project.";
const MOST: usize = 12_000;
const BARRED: [&str; 7] = ["mcp", "serve", "setup", "stop", "--resident", "--live", "-"];
const ALONE: [&str; 3] = ["fit", "extract", "import"];

pub fn tools() -> Value {
    let file = json!({"type": "string", "description": "Path to a .livwerk.js model"});
    let vars = json!({"type": "object", "description": "Parameter overrides, e.g. {\"height\": 0.8}"});
    let tool = |name: &str, about: &str, props: Value, must: &[&str], safe: bool| json!({"name": name, "description": about, "inputSchema": {"type": "object", "properties": props, "required": must}, "annotations": {"readOnlyHint": safe, "openWorldHint": false}});
    json!([
        tool("build", "Run a model and write model.glb and report.json. Returns size, changes, top issues, or the error with file:line. Skips render() images.", json!({"file": file, "vars": vars, "out": {"type": "string", "description": "Output folder; default: out beside the model, out/<name> unless it is main"}, "draft": {"type": "boolean", "description": "Coarser, faster"}}), &["file"], false),
        tool("view", "Look at the current model. Returns an image plus its path for pick.", json!({
            "file": file,
            "angle": {"type": "string", "description": "iso (default), iso2, front, back, left, right, top, bottom or az30el20; comma-separate for a grid"},
            "part": {"type": "string", "description": "Frame this part"},
            "mode": {"type": "string", "enum": ["issues", "parts", "explode", "section", "wire", "normal", "uv", "zebra", "depth"], "description": "issues adds numbered close-ups"},
            "section": {"type": "string", "description": "Cut plane, e.g. y=0.5 or x=50%"},
            "size": {"type": "integer", "description": "Image width, 256-1536; default 768"},
            "vars": vars,
        }), &["file"], true),
        tool("query", "List all issues with source lines, or ask one scene question.", json!({"file": file, "question": {"type": "string", "description": "Omit for issues. Else e.g. \"distance chair#2 table\", \"inspect door\", \"list\", or a JS expression on scene. See help checking"}, "vars": vars}), &["file"], true),
        tool("pick", "Identify what a pixel of a view image shows: part name, source file:line, material, editable parameters.", json!({"image": {"type": "string", "description": "Path returned by view"}, "x": {"type": "integer"}, "y": {"type": "integer"}, "rect": {"type": "string", "description": "x0,y0,x1,y1 to list all parts in a box instead"}}), &["image"], true),
        tool("compare", "List what changed between an earlier step and the file as it is now.", json!({"file": file, "step": {"type": "string", "description": "Step number or good; default: previous step"}, "image": {"type": "boolean", "description": "Also return a before/after image"}}), &["file"], true),
        tool("steps", "List saved steps (each build or view of changed source is one), or restore the source files of a step.", json!({"file": file, "restore": {"type": "string", "description": "Step number, or good for the last one without issues"}}), &["file"], false),
        tool("cli", "Run any other livwerk command, e.g. [\"export\",\"m.livwerk.js\",\"--target\",\"web\"], vary, tune, report, or run with render(). See help cli.", json!({"args": {"type": "array", "items": {"type": "string"}}}), &["args"], false),
        tool("help", "API and workflow reference. Start with topic guide. Then a page (placement), a name (lathe), several names, or topics for the list.", json!({"topic": {"type": "string"}}), &[], true),
    ])
}

struct Desk<'a> {
    shots: PathBuf,
    count: usize,
    trust: bool,
    extra: &'a [&'a dyn Plugin],
}

fn said(e: &ApiError) -> String {
    if e.hint.is_empty() { e.msg.clone() } else { format!("{}\nHint: {}", e.msg, e.hint) }
}

fn clip(s: &str) -> String {
    let s = s.trim_end();
    let many = s.chars().count();
    if many <= MOST { s.to_string() } else { format!("{}\n… {} more characters. Ask for less at a time.", s.chars().take(MOST).collect::<String>(), many - MOST) }
}

fn joined(l: &[&str]) -> String {
    l.iter().map(|s| s.trim_end()).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n")
}

fn words(s: &str) -> Vec<String> {
    if s.contains('(') {
        return vec![s.to_string()];
    }
    let (mut out, mut open) = (vec![String::new()], false);
    for c in s.chars() {
        match c {
            '"' => open = !open,
            c if c.is_whitespace() && !open => out.push(String::new()),
            c => out.last_mut().into_iter().for_each(|w| w.push(c)),
        }
    }
    out.retain(|w| !w.is_empty());
    out
}

fn word(a: &Value, key: &str) -> Option<String> {
    match &a[key] {
        Value::String(s) => Some(s.trim().to_string()).filter(|s| !s.is_empty()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn file(a: &Value) -> Result<String, String> {
    let f = word(a, "file").ok_or("file is required: the path of a .livwerk.js model")?;
    if f.starts_with('-') {
        return Err(format!("Not a model path: {f}"));
    }
    if (f.ends_with(".js") || f.ends_with(".ts")) && !Path::new(&f).is_file() {
        let here = std::env::current_dir().unwrap_or_default();
        return Err(format!("No file {f}. Relative paths start at {}; pass an absolute path for files elsewhere", here.display()));
    }
    Ok(f)
}

fn vars(a: &Value) -> Vec<String> {
    a["vars"].as_object().into_iter().flatten().flat_map(|(k, v)| ["--var".to_string(), format!("{k}={}", v.as_str().map_or_else(|| v.to_string(), str::to_string))]).collect()
}

fn angles(s: &str) -> Result<Vec<String>, String> {
    let l: Vec<String> = s.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
    for v in &l {
        crate::cam::named(v, [0.0; 3], [1.0; 3], 1.0).map_err(|e| said(&e))?;
    }
    if l.is_empty() || l.len() > 9 { Err("angle takes 1 to 9 views".into()) } else { Ok(l) }
}

fn turned(v: &str) -> &str {
    match v { "front" => "az0el0", "back" => "az180el0", "right" => "az90el0", "left" => "az-90el0", "top" => "az0el89", "bottom" => "az0el-89", "iso" => "az33el23", "iso2" => "az213el23", v => v }
}

fn base64(b: &[u8]) -> String {
    const SET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = c.iter().fold(0u32, |n, x| n << 8 | *x as u32) << (8 * (3 - c.len()));
        (0..4).for_each(|i| out.push(if i <= c.len() { SET[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' }));
    }
    out
}

fn picture(path: &Path, text: String) -> Result<Reply, String> {
    let b = std::fs::read(path).map_err(|e| format!("No image was written: {e}"))?;
    let side = |at: usize| b.get(at..at + 4).map_or(0, |x| u32::from_be_bytes([x[0], x[1], x[2], x[3]]));
    let at = path.display().to_string().replace('\\', "/");
    let mut r = Reply::text(joined(&[&format!("Image {at} ({} × {})", side(16), side(20)), &text]), false);
    r.content.push(json!({"type": "image", "data": base64(&b), "mimeType": "image/png"}));
    Ok(r)
}

fn parted(out: &str) -> (&str, String) {
    let (log, last) = out.trim_end().rsplit_once('\n').unwrap_or(("", out.trim_end()));
    (last, if log.trim().is_empty() { String::new() } else { format!("Console:\n{}", log.trim_end()) })
}

fn rounded(v: Value) -> Value {
    match v {
        Value::Number(n) if n.is_f64() => json!((n.as_f64().unwrap_or(0.0) * 1e5).round() / 1e5),
        Value::Array(l) => l.into_iter().map(rounded).collect(),
        Value::Object(m) => Value::Object(m.into_iter().map(|(k, v)| (k, rounded(v))).collect()),
        v => v,
    }
}

fn latest(src: &str) -> String {
    crate::steps::list(src).last().map_or(String::new(), |s| format!("Step {}", s["n"]))
}

impl Desk<'_> {
    fn shell(&self, argv: Vec<String>) -> (i32, String, String) {
        crate::voice::hold();
        crate::solid::next_turn();
        let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| crate::cli::main_with(argv, self.extra)));
        let [out, err] = crate::voice::take();
        crate::book::trim();
        match done {
            Ok(code) => (code, out, err),
            Err(_) => (1, out, err + "Livwerk crashed on this call. Retry; if it repeats, reconnect the server and simplify the last change."),
        }
    }

    fn told(&self, mut argv: Vec<String>) -> Result<(String, String), String> {
        if self.trust {
            argv.push("--trust".into());
        }
        let (code, out, err) = self.shell(argv);
        if code == 0 || code == 3 { Ok((out, err)) } else { Err(joined(&[&failure(&err), &out])) }
    }

    fn shot(&mut self) -> PathBuf {
        self.count += 1;
        self.shots.join(format!("view-{}-{}.png", crate::pid(), self.count))
    }

    fn build(&mut self, a: &Value) -> Result<Reply, String> {
        let file = file(a)?;
        let start = crate::pkgs::start(Some(&file)).map_err(|e| said(&e))?;
        let beside = || {
            let script = Path::new(&start.script);
            let stem = script.file_name().and_then(|n| n.to_str()).and_then(|n| n.split('.').next()).filter(|s| *s != "main").unwrap_or("");
            script.with_file_name("out").join(stem).display().to_string()
        };
        let out = word(a, "out").or(start.out.clone()).unwrap_or_else(beside);
        let mut argv: Vec<String> = ["run", &file, "--quiet", "--no-sheet", "--render", "none", "--out", &out].map(String::from).to_vec();
        argv.extend(vars(a));
        argv.extend((a["draft"] == true).then(|| "--draft".into()));
        let (log, err) = self.told(argv)?;
        let dir = Path::new(&out);
        let report: Value = std::fs::read_to_string(dir.join("report.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        let mut l = crate::outro::summary(&report, dir, "query", 8);
        let left: Vec<&str> = report["scene"]["left"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        if !left.is_empty() {
            l.push(format!("Built but not in the scene: {}", left.join(", ")));
        }
        if report["ok"] == false || report["locked"].is_array() {
            l.push(err);
        }
        let log = if log.trim().is_empty() { String::new() } else { format!("Console:\n{}", log.trim_end()) };
        Ok(Reply::text(clip(&joined(&[&l.join("\n"), &latest(&start.script), &log])), false))
    }

    fn view(&mut self, a: &Value) -> Result<Reply, String> {
        let file = file(a)?;
        let list = angles(&word(a, "angle").unwrap_or_else(|| "iso".into()))?;
        let size = a["size"].as_u64().unwrap_or(768).clamp(256, 1536) as usize;
        let (part, mode, cut) = (word(a, "part"), word(a, "mode"), word(a, "section"));
        let path = self.shot();
        let to = path.display().to_string();
        let mut argv = vec!["inspect".to_string(), file.clone()];
        let mut push = |l: &[&str]| argv.extend(l.iter().map(|s| s.to_string()));
        if part.is_none() && mode.is_none() && cut.is_none() {
            let cols = (1..).find(|c| c * c >= list.len()).unwrap_or(1);
            push(&["--preview", &to, "--views", &list.join(","), "--cell", &((size - 2 * (cols - 1)) / cols).to_string()]);
        } else if let (Some(p), true) = (&part, list.len() > 1) {
            push(&["--focus", p, "--views", &list.len().to_string(), "--out", &to]);
        } else {
            push(&part.iter().map(String::as_str).collect::<Vec<_>>());
            let marked = mode.as_deref() == Some("issues");
            let show = match mode.as_deref() { None if cut.is_some() => "section", None | Some("issues") => "persp", Some(m) => m };
            push(&["--show", show, "--closeups", if marked { "8" } else { "0" }, "--cell", &size.to_string(), "--out", &to]);
            if a["angle"].is_string() {
                push(&["--from", turned(&list[0])]);
            }
            cut.iter().for_each(|c| push(&["--section", c]));
        }
        argv.extend(vars(a));
        let (out, _) = self.told(argv)?;
        let (last, log) = parted(&out);
        let told: Value = serde_json::from_str(last).unwrap_or_default();
        let step = crate::pkgs::start(Some(&file)).map_or(String::new(), |s| latest(&s.script));
        let marks = if mode.as_deref() == Some("issues") { told["issues"].as_array().map_or(String::new(), |l| if l.is_empty() { "No issues".into() } else { l.iter().take(8).map(|i| format!("{}. {}", i["n"], crate::outro::flaw(i).trim_start())).collect::<Vec<_>>().join("\n") }) } else { String::new() };
        picture(&path, clip(&joined(&[&step, &marks, &log])))
    }

    fn query(&mut self, a: &Value) -> Result<Reply, String> {
        let ask = word(a, "question").map_or(Vec::new(), |q| words(&q));
        let all = ask.is_empty();
        let argv = [vec!["ask".to_string(), file(a)?], ask, vars(a)].concat();
        let (out, err) = self.told(argv)?;
        let (last, log) = parted(&out);
        let told = serde_json::from_str(last).map_or_else(|_| last.to_string(), |v| rounded(v).to_string());
        Ok(Reply::text(clip(&joined(&[if all && told == "[]" { "No issues" } else { &told }, &err, &log])), false))
    }

    fn pick(&mut self, a: &Value) -> Result<Reply, String> {
        let image = word(a, "image").ok_or("image is required: the path returned by view")?;
        let mut argv = vec!["pick".to_string(), image];
        match (word(a, "rect"), word(a, "x"), word(a, "y")) {
            (Some(r), ..) => argv.extend(["--rect".into(), r]),
            (None, Some(x), Some(y)) => argv.extend([x, y]),
            _ => return Err("Give x and y in image pixels from the top left, or rect".into()),
        }
        self.told(argv).map(|(out, _)| Reply::text(clip(&out), false))
    }

    fn compare(&mut self, a: &Value) -> Result<Reply, String> {
        let mut argv = vec!["diff".to_string(), file(a)?];
        argv.extend(word(a, "step"));
        let path = (a["image"] == true).then(|| self.shot());
        if let Some(p) = &path {
            argv.extend(["--out".into(), p.display().to_string()]);
        }
        let (out, _) = self.told(argv)?;
        match path {
            Some(p) => picture(&p, clip(&out.lines().filter(|l| !l.starts_with("Comparison image")).collect::<Vec<_>>().join("\n"))),
            None => Ok(Reply::text(clip(&out), false)),
        }
    }

    fn steps(&mut self, a: &Value) -> Result<Reply, String> {
        let file = file(a)?;
        let (out, _) = match word(a, "restore") {
            Some(n) => self.told(vec!["back".into(), file, n])?,
            None => self.told(vec!["steps".into(), file])?,
        };
        Ok(Reply::text(if out.trim().is_empty() { "No steps yet. Build the model first".into() } else { clip(&out) }, false))
    }

    fn cli(&mut self, a: &Value) -> Result<Reply, String> {
        let argv: Vec<String> = a["args"].as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from).collect();
        if let Some(x) = argv.first().filter(|x| cfg!(feature = "node") && ALONE.contains(&x.as_str())) {
            return Err(format!("{x} requires the standalone Livwerk CLI"));
        }
        if let Some(x) = argv.iter().find(|x| BARRED.contains(&x.as_str())) {
            return Err(format!("{x} is not available here. Run it in a terminal"));
        }
        if argv.is_empty() {
            return Err("args is required, e.g. [\"report\", \"main.livwerk.js\"]. See help cli".into());
        }
        let (code, out, err) = self.shell(argv);
        Ok(Reply::text(clip(&joined(&[&out, &failure(&err)])), code == 1))
    }

    fn call(&mut self, name: &str, a: &Value) -> Result<Reply, String> {
        match name {
            "build" => self.build(a),
            "view" => self.view(a),
            "query" => self.query(a),
            "pick" => self.pick(a),
            "compare" => self.compare(a),
            "steps" => self.steps(a),
            "cli" => self.cli(a),
            "help" => {
                let topic = word(a, "topic").unwrap_or_default();
                let argv = std::iter::once("help").chain(topic.split_whitespace()).map(String::from).collect();
                let (code, out, err) = self.shell(argv);
                Ok(Reply::text(clip(&joined(&[&out, &failure(&err)])), code == 1))
            }
            other => Err(format!("Unknown tool {other}")),
        }
    }
}

fn failure(err: &str) -> String {
    let Some(j) = err.trim().strip_prefix("Error: ").and_then(|t| serde_json::from_str::<Value>(t).ok()) else { return err.trim_end().to_string() };
    let more: Vec<String> = j["ctx"].as_object().into_iter().flatten().map(|(k, v)| format!("{k}: {}", crate::script::inline(v, 300))).collect();
    let hint = j["hint"].as_str().filter(|h| !h.is_empty()).map_or(String::new(), |h| format!("Hint: {h}"));
    joined(&[&format!("Error: {}", j["msg"].as_str().unwrap_or_default()), &more.join("\n"), &hint])
}

fn sweep(dir: &Path) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if e.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|d| d > Duration::from_secs(86_400))) {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

pub fn main(argv: &[String], extra: &[&dyn Plugin]) -> i32 {
    let root = argv.iter().position(|a| a == "--root").and_then(|i| argv.get(i + 1)).map(PathBuf::from);
    let asked = std::env::var_os("CLAUDE_PROJECT_DIR").map(PathBuf::from);
    if let Some(d) = root.into_iter().chain(asked).find(|d| d.is_dir()) {
        let _ = std::env::set_current_dir(d);
    }
    let shots = crate::temp().join("livwerk-mcp");
    if let Err(e) = std::fs::create_dir_all(&shots) {
        crate::voice::err(format!("Error: cannot create {}: {e}", shots.display()));
        return 1;
    }
    sweep(&shots);
    let mut desk = Desk { shots, count: 0, trust: argv.iter().any(|a| a == "--trust"), extra };
    listen(&tools(), ABOUT, |name, a| desk.call(name, a).unwrap_or_else(|e| Reply::text(clip(&e), true)));
    0
}
