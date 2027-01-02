use engine_api::{Value, json};
use std::collections::BTreeMap;
use std::sync::OnceLock;

pub const KIT: &str = concat!(
    include_str!("kit/kit.d.ts"),
    include_str!("kit/construction.d.ts"),
    include_str!("kit/world.d.ts"),
    include_str!("kit/sim.d.ts"),
    include_str!("kit/contract.d.ts"),
    include_str!("kit/motion.d.ts"),
    include_str!("kit/post.d.ts"),
    include_str!("kit/style.d.ts"),
    include_str!("kit/fur.d.ts"),
    include_str!("kit/air.d.ts"),
    include_str!("kit/land.d.ts"),
    include_str!("kit/of.d.ts"),
);
const DEEP: usize = 7;

struct Decl<'a> {
    params: Vec<&'a str>,
    base: Vec<&'a str>,
    body: &'a str,
}

type Scope<'a> = BTreeMap<String, Value>;

pub struct Defs<'a> {
    types: BTreeMap<&'a str, Vec<Decl<'a>>>,
}

fn word(s: &str) -> &str {
    let end = s.find(|c: char| !c.is_alphanumeric() && c != '_' && c != '$').unwrap_or(s.len());
    &s[..end]
}

fn closing(s: &str) -> usize {
    let (mut deep, mut quote, mut was) = (0i32, None, ' ');
    for (i, c) in s.char_indices() {
        if let Some(q) = quote {
            if c == q {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' | '`' => quote = Some(c),
            '(' | '[' | '{' | '<' => deep += 1,
            '>' if was == '=' => {}
            ')' | ']' | '}' | '>' => {
                deep -= 1;
                if deep == 0 {
                    return i;
                }
            }
            _ => {}
        }
        was = c;
    }
    s.len().saturating_sub(1)
}

pub fn split(s: &str, sep: char) -> Vec<&str> {
    let (mut deep, mut quote, mut was, mut from, mut out) = (0i32, None, ' ', 0, Vec::new());
    for (i, c) in s.char_indices() {
        if let Some(q) = quote {
            if c == q {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' | '`' => quote = Some(c),
            '(' | '[' | '{' | '<' => deep += 1,
            '>' if was == '=' => {}
            ')' | ']' | '}' | '>' => deep -= 1,
            c if c == sep && deep == 0 => {
                out.push(s[from..i].trim());
                from = i + c.len_utf8();
            }
            _ => {}
        }
        was = c;
    }
    out.push(s[from..].trim());
    out.retain(|x| !x.is_empty());
    out
}

fn rows(text: &str) -> Vec<String> {
    let mut out = Vec::<String>::new();
    for line in text.lines() {
        match out.last_mut().filter(|_| line.starts_with([' ', '}'])) {
            Some(last) => {
                last.push(' ');
                last.push_str(line.trim());
            }
            None => out.push(line.to_string()),
        }
    }
    out
}

fn generics(s: &str) -> (Vec<&str>, &str) {
    if !s.starts_with('<') {
        return (Vec::new(), s);
    }
    let end = closing(s);
    (split(&s[1..end], ',').into_iter().map(word).collect(), &s[end + 1..])
}

impl<'a> Defs<'a> {
    fn new(list: &'a [String]) -> Defs<'a> {
        let mut types: BTreeMap<&str, Vec<Decl>> = BTreeMap::new();
        for row in list {
            if let Some(r) = row.strip_prefix("interface ") {
                let name = word(r);
                let (params, rest) = generics(&r[name.len()..]);
                let Some(open) = rest.find('{') else { continue };
                let base = rest[..open].trim().strip_prefix("extends ").map_or(Vec::new(), |b| split(b, ','));
                types.entry(name).or_default().push(Decl { params, base, body: rest[open..].trim() });
            } else if let Some(r) = row.strip_prefix("type ") {
                let name = word(r);
                let (params, rest) = generics(&r[name.len()..]);
                if let Some((_, body)) = rest.split_once('=') {
                    types.entry(name).or_default().push(Decl { params, base: Vec::new(), body: body.trim().trim_end_matches(';') });
                }
            }
        }
        Defs { types }
    }

    fn fields(&self, body: &str, sc: &Scope, deep: usize, out: &mut serde_json::Map<String, Value>, first: &mut Vec<String>) {
        let inner = body.trim().trim_start_matches('{').trim_end_matches('}');
        for m in split(inner, ';') {
            let m = m.strip_prefix("readonly ").unwrap_or(m);
            if let Some(rest) = m.strip_prefix('[') {
                let Some((head, ty)) = rest.split_once("]") else { continue };
                let Some((_, keys)) = head.split_once(" in ") else {
                    out.insert("*".into(), json!([false, "*"]));
                    continue;
                };
                let ty = self.read(ty.trim_start_matches('?').trim_start_matches(':').trim(), sc, deep + 1);
                let mut names = Vec::new();
                self.literals(keys, &mut names);
                names.into_iter().for_each(|n| drop(out.insert(n, json!([false, ty.clone()]))));
                continue;
            }
            let name = word(m);
            let rest = &m[name.len()..];
            if name.is_empty() || rest.trim_start_matches('?').starts_with(['(', '<']) {
                continue;
            }
            let Some((mark, ty)) = rest.split_once(':') else { continue };
            first.push(name.to_string());
            out.insert(name.to_string(), json!([!mark.contains('?'), self.read(ty.trim(), sc, deep + 1)]));
        }
    }

    fn literals(&self, s: &str, out: &mut Vec<String>) {
        for part in split(s, '|') {
            if let Some(t) = part.strip_prefix('"').and_then(|t| t.strip_suffix('"')) {
                out.push(t.to_string());
            } else if let Some(d) = self.types.get(word(part)).and_then(|l| l.first()) {
                self.literals(d.body, out);
            }
        }
    }

    fn object(&self, s: &str, sc: &Scope, deep: usize, first: &mut Vec<String>) -> Option<serde_json::Map<String, Value>> {
        let mut out = serde_json::Map::new();
        for part in split(s, '&') {
            if part.starts_with('{') {
                self.fields(part, sc, deep, &mut out, first);
                continue;
            }
            if part.starts_with('(') {
                let end = closing(part);
                for one in split(&part[1..end], '|') {
                    for (k, v) in self.object(one, sc, deep + 1, &mut Vec::new())? {
                        out.entry(k).or_insert_with(|| json!([false, v[1]]));
                    }
                }
                continue;
            }
            let name = word(part);
            let l = self.types.get(name)?;
            for d in l {
                for b in &d.base {
                    out.extend(self.object(b, sc, deep + 1, &mut Vec::new()).unwrap_or_default());
                }
                if d.body.starts_with('{') && closing(d.body) + 1 >= d.body.len() {
                    self.fields(d.body, sc, deep, &mut out, &mut Vec::new());
                } else {
                    out.extend(self.object(d.body, sc, deep + 1, &mut Vec::new())?);
                }
            }
        }
        Some(out)
    }

    fn read(&self, s: &str, sc: &Scope, deep: usize) -> Value {
        let s = s.trim().trim_start_matches('|').trim();
        if deep > DEEP || s.is_empty() {
            return json!("*");
        }
        let any = split(s, '|');
        if any.len() > 1 {
            let l: Vec<Value> = any.iter().map(|x| self.read(x, sc, deep)).collect();
            return if l.contains(&json!("*")) { json!("*") } else { json!({"o": l}) };
        }
        if s.contains("=>") && !s.starts_with(['{', '[']) && split(s, '=').len() > 1 {
            return json!("fn");
        }
        if let Some(t) = s.strip_suffix("[]") {
            return json!({"a": self.read(t, sc, deep + 1)});
        }
        if split(s, '&').len() > 1 {
            return self.object(s, sc, deep, &mut Vec::new()).map_or(json!("*"), |m| json!({"m": m}));
        }
        match s.chars().next().unwrap_or(' ') {
            '(' => return self.read(&s[1..closing(s)], sc, deep),
            '"' => return json!({"l": s.trim_matches('"')}),
            '`' => return json!("%"),
            '[' => return json!({"t": split(&s[1..s.len() - 1], ',').into_iter().map(|x| {
                let ty = if word(x).len() < x.len() && x[word(x).len()..].trim_start_matches('?').starts_with(':') { x.split_once(':').map_or(x, |y| y.1) } else { x };
                self.read(ty, sc, deep + 1)
            }).collect::<Vec<_>>()}),
            '{' => {
                let mut m = serde_json::Map::new();
                self.fields(s, sc, deep, &mut m, &mut Vec::new());
                return json!({"m": m});
            }
            _ => {}
        }
        if let Ok(n) = s.parse::<f64>() {
            return json!({"l": n});
        }
        match s {
            "number" => return json!("n"),
            "string" => return json!("s"),
            "boolean" => return json!("b"),
            "true" | "false" => return json!({"l": s == "true"}),
            "Piece" | "Spot" | "Room" | "Where" | "Look" | "Rim3" | "Contour3" | "Crowd" | "Socket" | "unknown" | "any" => return json!("*"),
            _ => {}
        }
        let name = word(s);
        if let Some(v) = sc.get(name) {
            return v.clone();
        }
        let Some(d) = self.types.get(name).and_then(|l| l.first()).filter(|_| !s[name.len()..].starts_with(['.', '['])) else { return json!("*") };
        let mut inner = Scope::new();
        if let Some(g) = s[name.len()..].strip_prefix('<').and_then(|g| g.strip_suffix('>')) {
            for (p, a) in d.params.iter().zip(split(g, ',')) {
                inner.insert(p.to_string(), self.read(a, sc, deep + 1));
            }
        }
        if !d.base.is_empty() || d.body.starts_with('{') {
            return self.object(name, &inner, deep, &mut Vec::new()).map_or(json!("*"), |m| json!({"m": m}));
        }
        self.read(d.body, &inner, deep + 1)
    }
}

fn build() -> Value {
    let list = rows(KIT);
    let defs = Defs::new(&list);
    let mut out = serde_json::Map::new();
    let none = Scope::new();
    for row in &list {
        if let Some(r) = row.strip_prefix("declare var ") {
            let name = word(r);
            let Some((body, _)) = r[name.len()..].strip_prefix(": Shape<").and_then(|b| b.rsplit_once('>')) else { continue };
            let mut first = Vec::new();
            if let Some(m) = defs.object(body, &none, 0, &mut first) {
                out.insert(name.into(), json!({"shape": true, "own": first, "keys": m}));
            }
        } else if let Some(r) = row.strip_prefix("declare function ") {
            let name = word(r);
            let (_, rest) = generics(&r[name.len()..]);
            if !rest.starts_with('(') {
                continue;
            }
            for (i, p) in split(&rest[1..closing(rest)], ',').into_iter().enumerate() {
                let Some(ty) = p.strip_prefix("o?: ").or_else(|| p.strip_prefix("o: ")) else { continue };
                let mut first = Vec::new();
                let Some(m) = defs.object(ty, &none, 0, &mut first) else { continue };
                let keys = out.entry(name).or_insert_with(|| json!({"at": i, "own": [], "keys": {}}));
                if let Some(l) = keys["keys"].as_object_mut().filter(|l| !l.is_empty()) {
                    l.iter_mut().filter(|(k, _)| !m.contains_key(*k)).for_each(|(_, v)| v[0] = json!(false));
                }
                let later = keys["keys"].as_object().is_some_and(|l| !l.is_empty());
                for (k, v) in m {
                    if let Some(l) = keys["own"].as_array_mut().filter(|l| first.contains(&k) && !l.contains(&json!(k))) {
                        l.push(json!(k));
                    }
                    let was = &mut keys["keys"][&k];
                    *was = if was.is_null() { json!([v[0] == true && !later, v[1]]) } else { json!([was[0] == true && v[0] == true, if was[1] == v[1] { v[1].clone() } else { json!("*") }]) };
                }
            }
        }
    }
    Value::Object(out)
}

pub fn text() -> &'static str {
    static TEXT: OnceLock<String> = OnceLock::new();
    TEXT.get_or_init(|| build().to_string())
}
