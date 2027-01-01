#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Word,
    Num,
    Str,
    Mark,
}

struct Tok {
    kind: Kind,
    at: usize,
    end: usize,
}

fn lex(s: &str) -> Vec<Tok> {
    let c: Vec<(usize, char)> = s.char_indices().collect();
    let pos = |i: usize| c.get(i).map_or(s.len(), |x| x.0);
    let ch = |i: usize| c.get(i).map_or('\0', |x| x.1);
    let (mut i, mut out): (usize, Vec<Tok>) = (0, Vec::new());
    while i < c.len() {
        let (from, x) = (i, ch(i));
        let kind = if x.is_whitespace() {
            i += 1;
            continue;
        } else if x == '/' && ch(i + 1) == '/' {
            while i < c.len() && ch(i) != '\n' {
                i += 1;
            }
            continue;
        } else if x == '/' && ch(i + 1) == '*' {
            i += 2;
            while i < c.len() && !(ch(i) == '*' && ch(i + 1) == '/') {
                i += 1;
            }
            i += 2;
            continue;
        } else if x == '"' || x == '\'' || x == '`' || x == '/' && out.last().is_none_or(|t| t.kind == Kind::Mark && !s[t.at..t.end].ends_with([')', ']', '}'])) {
            i += 1;
            let mut set = false;
            while i < c.len() && (ch(i) != x || set) && (x == '`' || ch(i) != '\n') {
                match ch(i) {
                    '\\' => i += 1,
                    '[' if x == '/' => set = true,
                    ']' => set = false,
                    _ => {}
                }
                i += 1;
            }
            i += 1;
            Kind::Str
        } else if x.is_ascii_digit() || x == '.' && ch(i + 1).is_ascii_digit() {
            while ch(i).is_ascii_alphanumeric() || ch(i) == '.' || ch(i) == '_' || (ch(i) == '-' || ch(i) == '+') && matches!(ch(i - 1), 'e' | 'E') {
                i += 1;
            }
            Kind::Num
        } else if x.is_alphabetic() || x == '_' || x == '$' {
            while ch(i).is_alphanumeric() || ch(i) == '_' || ch(i) == '$' {
                i += 1;
            }
            Kind::Word
        } else {
            i += 1;
            Kind::Mark
        };
        out.push(Tok { kind, at: pos(from), end: pos(i) });
    }
    out
}

struct Code<'a> {
    s: &'a str,
    t: Vec<Tok>,
}

impl Code<'_> {
    fn is(&self, i: usize, want: &str) -> bool {
        self.t.get(i).is_some_and(|t| t.kind != Kind::Str && &self.s[t.at..t.end] == want)
    }

    fn name(&self, i: usize) -> Option<&str> {
        let t = self.t.get(i)?;
        match t.kind {
            Kind::Word => Some(&self.s[t.at..t.end]),
            Kind::Str => self.s.get(t.at + 1..t.end - 1),
            _ => None,
        }
    }

    fn ended(&self, i: usize) -> bool {
        self.is(i, ",") || self.is(i, "}")
    }

    fn num(&self, i: usize) -> Option<(usize, usize, usize)> {
        let j = i + self.is(i, "-") as usize;
        let t = self.t.get(j).filter(|t| t.kind == Kind::Num)?;
        Some((self.t[i].at, t.end, j + 1))
    }

    fn skip(&self, mut i: usize) -> usize {
        let mut deep = 0;
        while i < self.t.len() {
            if ["(", "[", "{"].iter().any(|b| self.is(i, b)) {
                deep += 1;
            } else if [")", "]", "}"].iter().any(|b| self.is(i, b)) {
                if deep == 0 {
                    return i;
                }
                deep -= 1;
            } else if deep == 0 && self.is(i, ",") {
                return i;
            }
            i += 1;
        }
        i
    }

    fn field(&self, open: usize, key: &str) -> Option<usize> {
        let mut i = open + 1;
        while i < self.t.len() && !self.is(i, "}") {
            if self.name(i) == Some(key) && self.is(i + 1, ":") {
                return Some(i + 2);
            }
            i = self.skip(i) + 1;
        }
        None
    }

    fn palette(&self, i: usize) -> bool {
        self.is(i, "theme") && self.is(i + 1, "(") && self.is(i + 2, "{")
            && (i == 0 || !self.is(i - 1, ".") || i >= 2 && self.is(i - 2, "f"))
    }

    fn pick(&self, value: &str) -> Option<String> {
        let mut calls = (0..self.t.len()).filter(|&i| self.palette(i) && self.field(i + 2, value).is_some());
        let i = calls.next()?;
        if calls.next().is_some() { return None; }
        let end = self.skip(i + 2);
        let mut code = self.s.to_string();
        let text = serde_json::Value::String(value.into()).to_string();
        if self.is(end, ")") {
            code.insert_str(self.t[end].at, &format!(", {text}"));
        } else if self.is(end, ",") {
            let t = self.t.get(end + 1)?;
            if self.is(end + 1, ")") {
                code.insert_str(t.at, &text);
            } else if t.kind == Kind::Str && (self.is(end + 2, ")") || self.is(end + 2, ",")) {
                code.replace_range(t.at..t.end, &text);
            } else { return None; }
        } else { return None; }
        Some(code)
    }

    fn tunes(&self, name: &str) -> Vec<(usize, usize)> {
        (0..self.t.len()).filter(|i| self.is(*i, "tune") && self.is(i + 1, "(") && self.t.get(i + 2).is_some_and(|t| t.kind == Kind::Str) && self.name(i + 2) == Some(name) && self.is(i + 3, ",") && self.is(i + 4, "{")).filter_map(|i| self.num(self.field(i + 4, "value")?).filter(|x| self.ended(x.2)).map(|x| (x.0, x.1))).collect()
    }

    fn params(&self, name: &str) -> Vec<(usize, usize)> {
        (0..self.t.len()).filter(|i| self.is(*i, "params") && self.is(i + 1, "(") && self.is(i + 2, "{")).filter_map(|i| {
            let v = self.field(i + 2, name)?;
            let at = if self.is(v, "{") { self.field(v, "value")? } else { v };
            self.num(at).filter(|x| self.ended(x.2)).map(|x| (x.0, x.1))
        }).collect()
    }

    fn asked(&self, key: &str) -> Vec<(usize, usize)> {
        (0..self.t.len()).filter(|i| self.name(*i) == Some(key) && self.is(i + 1, ":") && self.is(i + 2, "tune")).filter_map(|i| {
            if !self.is(i + 3, "(") {
                return Some((self.t[i + 2].at, self.t[i + 2].end));
            }
            let end = if self.is(i + 4, ")") { i + 4 } else { self.num(i + 4)?.2 };
            self.is(end, ")").then(|| (self.t[i + 2].at, self.t[end].end))
        }).collect()
    }
}

pub fn set(src: &str, name: &str, to: &serde_json::Value) -> Option<String> {
    if let Some(x) = to.as_f64() {
        return put(src, name, x);
    }
    let c = Code { s: src, t: lex(src) };
    if name == "theme" && let Some(code) = to.as_str().and_then(|v| c.pick(v)) { return Some(code); }
    let mut spots = (0..c.t.len()).filter(|i| c.palette(*i) || c.is(*i, "params") && c.is(i + 1, "(") && c.is(i + 2, "{")).filter_map(|i| {
        let v = c.field(i + 2, name)?;
        let mut at = if c.is(v, "{") { c.field(v, "value").unwrap_or(v) } else { v };
        let mut value = to;
        if c.is(at, "{") {
            at = c.field(at, "color")?;
            if to.is_object() {
                value = to.get("color")?;
            }
        }
        let t = c.t.get(at)?;
        let literal = t.kind == Kind::Str && value.is_string() && !src[t.at..t.end].contains("${")
            || (c.is(at, "true") || c.is(at, "false")) && value.is_boolean();
        (literal && c.ended(at + 1)).then(|| (t.at, t.end, value.to_string()))
    });
    let (a, b, text) = spots.next()?;
    if spots.next().is_some() { return None; }
    let mut out = src.to_string();
    out.replace_range(a..b, &text);
    Some(out)
}

pub fn plan(core: &crate::script::Core, src: &str, dir: &std::path::Path) -> Result<(), String> {
    use engine_api::{Value, json};
    use std::fs;
    let entry = fs::canonicalize(src).map_err(|e| e.to_string())?;
    let root = entry.parent().ok_or("Cannot find the project folder")?;
    let mut files = Vec::new();
    for (p, hash) in &core.libs.sources {
        let Ok(path) = fs::canonicalize(p) else { continue };
        let Ok(relative) = path.strip_prefix(root) else { continue };
        if relative.components().any(|c| c.as_os_str() == "node_modules" || c.as_os_str().to_string_lossy().starts_with('.'))
            || !matches!(path.extension().and_then(|s| s.to_str()), Some("js" | "ts" | "mjs" | "mts")) {
            continue;
        }
        let before = fs::read_to_string(&path).map_err(|e| e.to_string())?;
        if crate::fnv(before.as_bytes()) != *hash {
            return Err(format!("{} changed. Preview again", relative.display()));
        }
        files.push((relative.to_path_buf(), before.clone(), before));
    }
    for k in core.vars.keys() {
        let param = core.params.iter().find(|p| p["name"].as_str() == Some(k.as_str())).ok_or_else(|| format!("No parameter {k}"))?;
        let mut hits = files.iter_mut().filter_map(|(_, _, code)| set(code, k, &param["now"]).map(|text| (code, text)));
        let Some((code, updated)) = hits.next() else { return Err(format!("No default value for {k}. Write a literal value in params or tune")) };
        if hits.next().is_some() { return Err(format!("Several files define {k}. Use distinct parameter names")); }
        *code = updated;
    }
    let edits: Vec<Value> = files.into_iter().filter(|(_, old, new)| old != new).map(|(path, before, after)| json!({"path": path, "before": before, "after": after})).collect();
    fs::write(dir.join("tune.json"), Value::Array(edits).to_string()).map_err(|e| e.to_string())
}

pub fn put(src: &str, name: &str, to: f64) -> Option<String> {
    let c = Code { s: src, t: lex(src) };
    let own = [c.tunes(name), c.params(name)].into_iter().find(|l| !l.is_empty());
    let (spans, text) = match own {
        Some(l) => (l, format!("{to}")),
        None => (c.asked(name.split_once('.')?.1), format!("tune({to})")),
    };
    if spans.is_empty() || text.starts_with('t') && spans.len() != 1 {
        return None;
    }
    let mut out = src.to_string();
    for (a, b) in spans.into_iter().rev() {
        out.replace_range(a..b, &text);
    }
    Some(out)
}
