use crate::env::env;
use crate::script::{Core, run_src};
use engine_api::{ApiError, Value, json};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::Path;
use std::rc::Rc;

struct Take {
    code: Value,
    params: Vec<Value>,
}

fn take(src: &str, who: &str, like: &Core, more: Option<(&str, Value)>, keep: bool) -> Result<Take, String> {
    let (reg, ctx) = crate::boot_with(&[]);
    let mut core = Core::new(reg, ctx);
    (core.quiet, core.terse, core.draft, core.vars, core.libs) = (true, true, true, like.vars.clone(), like.libs.clone());
    core.capture = Some(Vec::new());
    (core.asked["render"], core.asked["plain"]) = (json!(false), json!(true));
    core.keep = crate::keep::dir_default().filter(|_| keep).and_then(crate::keep::Keep::open);
    if let Some((k, v)) = more {
        core.vars.insert(k.into(), v);
    }
    let core = Rc::new(RefCell::new(core));
    let mut js = env(core.clone())?;
    run_src(&mut js, &core, src)?;
    let s = js.eval(&format!("JSON.stringify(__kit.extractCode({}))", json!(who)))?;
    let params = core.borrow().params.clone();
    Ok(Take { code: serde_json::from_str(&s).map_err(|e| e.to_string())?, params })
}

fn split(v: &Value) -> (Vec<String>, Vec<f64>) {
    let (mut text, mut nums) = (Vec::new(), Vec::new());
    let mut lay = |x: &Value| {
        if let Some(n) = x["n"].as_f64() {
            nums.push(n);
            text.push("\u{1}".to_string());
        } else {
            text.push(x.to_string());
        }
    };
    v["out"].as_array().into_iter().flatten().for_each(&mut lay);
    (text, nums)
}

fn tidy(x: f64) -> String {
    let r = (x * 1e6).round() / 1e6;
    format!("{}", if r == 0.0 { 0.0 } else { r })
}

type Slope = BTreeMap<usize, Vec<(String, f64, f64)>>;

fn slopes(base: &Take, src: &str, who: &str, like: &Core, keep: bool, notes: &mut Vec<String>) -> (Slope, Vec<Value>) {
    let (text, nums) = split(&base.code);
    let (mut by, mut used): (Slope, Vec<Value>) = Default::default();
    for p in &base.params {
        let (Some(name), Some(now)) = (p["name"].as_str(), p["now"].as_f64()) else { continue };
        let (Some(lo), Some(hi)) = (p["min"].as_f64(), p["max"].as_f64()) else { continue };
        let whole = p["type"] == "int";
        let mut d = if whole { p["step"].as_f64().unwrap_or(1.0) } else { (hi - lo) * 0.11 };
        if now + 2.0 * d > hi {
            d = -d;
        }
        if now + 2.0 * d < lo {
            continue;
        }
        let got: Vec<_> = [1.0, 2.0].iter().map(|k| take(src, who, like, Some((name, json!(now + d * k))), keep).map(|t| split(&t.code))).collect();
        let [Ok(a), Ok(b)] = &got[..] else { continue };
        if a.0 != text || b.0 != text {
            notes.push(format!("{name} 会改变零件的数量或种类,没有带成参数,按现在的值定死了"));
            continue;
        }
        let mut hit = false;
        for i in 0..nums.len() {
            let (x, y, z) = (nums[i], a.1[i], b.1[i]);
            let k = (y - x) / d;
            if (y - x).abs() < 2e-6 && (z - x).abs() < 2e-6 {
                continue;
            }
            if ((z - x) - 2.0 * (y - x)).abs() > 1e-4 * x.abs().max(0.01) + 3e-6 {
                notes.push(format!("{name} 对其中一处不是按比例变的,那一处用直线近似"));
            }
            by.entry(i).or_default().push((name.into(), k, now));
            hit = true;
        }
        if hit {
            used.push(p.clone());
        }
    }
    notes.dedup();
    (by, used)
}

fn value(n: f64, l: Option<&Vec<(String, f64, f64)>>) -> String {
    let Some(l) = l else { return tidy(n) };
    let base = l.iter().fold(n, |s, (_, k, now)| s - k * now);
    let mut out = if (base * 1e6).round() == 0.0 { String::new() } else { tidy(base) };
    for (name, k, _) in l {
        let one = (k - 1.0).abs() < 1e-5;
        let term = if one { name.clone() } else if (k + 1.0).abs() < 1e-5 { format!("-{name}") } else { format!("{name} * {}", tidy(*k)) };
        out = if out.is_empty() { term } else { format!("{out} + {term}") };
    }
    if out.is_empty() { "0".into() } else { out }
}

fn spec(p: &Value) -> String {
    let more = ["min", "max", "step", "note", "unit"].iter().filter(|k| !p[**k].is_null() && p[**k] != "").map(|k| format!(", {k}: {}", p[*k])).collect::<String>();
    format!("{{ value: {}{more} }}", p["now"])
}

pub fn part(core: Core, src: &str, who: &str, name: &str, dir: &Path, suffix: &str, keep: bool) -> Result<String, ApiError> {
    let mut core = core;
    core.libs.around(Path::new(src));
    let bad = |e: String| ApiError::new("extract", crate::jslib::named(e.lines().next().unwrap_or_default().trim_start_matches("Error: ").to_string()));
    let base = take(src, who, &core, None, keep).map_err(bad)?;
    let title = base.code["name"].as_str().unwrap_or("part").to_string();
    let id = if name.is_empty() { title.to_ascii_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect::<String>().trim_matches('-').to_string() } else { name.to_string() };
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
        return Err(ApiError::bad_args("零件名用小写字母、数字和短横线:--name golden-bow"));
    }
    let mut notes: Vec<String> = base.code["warn"].as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from).collect();
    let (by, used) = slopes(&base, src, who, &core, keep, &mut notes);
    let hues: Vec<(&str, &str)> = base.params.iter().filter(|p| p["type"] == "color").filter_map(|p| Some((p["name"].as_str()?, p["now"].as_str()?))).collect();
    let mats = base.code["mats"].as_array().cloned().unwrap_or_default();
    let mut colors = std::collections::BTreeSet::new();
    let (mut body, mut at) = (String::new(), 0);
    for x in base.code["out"].as_array().into_iter().flatten() {
        if let Some(n) = x["n"].as_f64() {
            body.push_str(&value(n, by.get(&at)));
            at += 1;
        } else if let Some(c) = x["c"].as_str() {
            match hues.iter().find(|h| h.1.eq_ignore_ascii_case(c)) {
                Some(h) => { colors.insert(h.0); body.push_str(h.0) }
                None => body.push_str(&json!(c).to_string()),
            }
        } else if let Some(m) = x["m"].as_str() {
            body.push_str(m);
        } else if let Some(p) = x["part"].as_str() {
            body.push_str(&format!("part_{}", p.replace('-', "_")));
        } else {
            let token = x.as_str().unwrap_or_default();
            if let Some((word, _)) = token.split_once('(')
                && !word.is_empty() && word.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
                body.push_str("__api.");
            }
            body.push_str(token);
        }
    }
    let mut params: Vec<(String, String)> = used.iter().map(|p| (p["name"].as_str().unwrap_or_default().to_string(), spec(p))).collect();
    params.extend(base.params.iter().filter(|p| p["name"].as_str().is_some_and(|n| colors.contains(n))).map(|p| (p["name"].as_str().unwrap_or_default().to_string(), spec(p))));
    params.extend(mats.iter().map(|m| (m["name"].as_str().unwrap_or_default().to_string(), format!("{{ value: {}, note: \"材质\" }}", m["spec"]))));
    if used.is_empty() && !params.iter().any(|(k, _)| k == "width") && let Some(w) = base.code["width"].as_f64().filter(|w| *w > 1e-6) {
        let width = tidy(w);
        params.insert(0, ("width".into(), format!("{{ value: {width}, min: 0.000001, note: \"宽(米)\" }}")));
        body.push_str(&format!(".grow(width / {width})"));
    }
    let imports: String = base.code["parts"].as_array().into_iter().flatten().filter_map(Value::as_str).map(|p| format!("import part_{} from \"part:{p}\"\n", p.replace('-', "_"))).collect();
    let mut tags: Vec<Value> = base.code["tags"].as_array().cloned().unwrap_or_default();
    if tags.is_empty() {
        tags.push(json!(title));
    }
    let from = Path::new(src).file_name().and_then(|n| n.to_str()).unwrap_or_default();
    let text = format!("import * as __api from \"livwerk\"\n{imports}export const part = {{\n  name: {}, tags: {}, note: {},\n  params: {{\n{}  }},\n}}\nexport default ({{ {} }}) => {body}\n", json!(title), json!(tags), json!(format!("取自 {from} 的 {who}")), params.iter().map(|(k, v)| format!("    {k}: {v},\n")).collect::<String>(), params.iter().map(|p| p.0.as_str()).collect::<Vec<_>>().join(", "));
    std::fs::create_dir_all(dir).map_err(|e| ApiError::new("io", format!("建目录 {} 失败:{e}", dir.display())))?;
    let file = dir.join(format!("{id}{suffix}"));
    if file.exists() {
        return Err(ApiError::bad_args(format!("{} 已经有了:换个 --name", file.display())));
    }
    std::fs::write(&file, &text).map_err(|e| ApiError::new("io", format!("写 {} 失败:{e}", file.display())))?;
    let tmp = std::env::temp_dir().join(format!("livwerk-extract-{}", std::process::id()));
    let run = std::process::Command::new(std::env::current_exe().map_err(|e| ApiError::new("io", e.to_string()))?).arg("run").arg(&file).args(["--draft", "--studio", "--views", "iso,front", "--cell", "400", "--out"]).arg(&tmp).output().map_err(|e| ApiError::new("io", e.to_string()))?;
    let pic = dir.join(format!("{id}.png"));
    let good = run.status.code().is_some_and(|c| c == 0 || c == 3) && std::fs::copy(tmp.join("sheet.png"), &pic).is_ok();
    let _ = std::fs::remove_dir_all(&tmp);
    if !good {
        let _ = std::fs::remove_file(&file);
        return Err(ApiError::new("extract", format!("取出来的零件单独跑不通,没有存:{}", String::from_utf8_lossy(&run.stderr).lines().next().unwrap_or_default())));
    }
    let show = |p: &Path| p.display().to_string().replace('\\', "/");
    let mut out = vec![format!("{}  缩略图 {}", show(&file), show(&pic)), format!("可调:{}", if params.is_empty() { "无".into() } else { params.iter().map(|p| p.0.clone()).collect::<Vec<_>>().join("、") }), format!("用:import make from \"part:{id}\";make({{ … }}).on(…)")];
    out.extend(notes.into_iter().map(|n| format!("注意:{n}")));
    Ok(out.join("\n"))
}
