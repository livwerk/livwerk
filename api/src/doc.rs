use crate::ApiError;
use serde_json::{Map, Value};
use std::collections::BTreeMap;

pub const DOC_HEADER: &str = "#engine-doc 1";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Doc {
    pub entities: BTreeMap<String, Map<String, Value>>,
    pub versions: BTreeMap<String, u32>,
}

#[derive(Clone, Copy)]
pub struct Fnv(pub u64);

impl Default for Fnv {
    fn default() -> Fnv {
        Fnv(0xcbf2_9ce4_8422_2325)
    }
}

impl Fnv {
    pub fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 ^= *b as u64;
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    pub fn hex(&self) -> String {
        format!("{:016x}", self.0)
    }
    pub fn of(bytes: &[u8]) -> String {
        let mut h = Fnv::default();
        h.write(bytes);
        h.hex()
    }
}

pub(crate) fn short32(v: f32) -> f64 {
    let bits = v.to_bits();
    let (ex, m) = ((bits >> 23) & 0xff, (bits & 0x007f_ffff) | 0x0080_0000);
    if ex != 0 {
        let frac_bits = 150 - ex as i32 - m.trailing_zeros() as i32;
        if frac_bits <= 0 {
            if ex < 151 {
                return v as f64;
            }
        } else {
            let mut buf = zmij::Buffer::new();
            let s = buf.format_finite(v);
            let plain = s.find('.').is_some_and(|dot| !s.contains('e') && (s.len() - dot) as i32 != frac_bits);
            if plain && let Ok(x) = s.parse() {
                return x;
            }
        }
    }
    format!("{v}").parse().unwrap_or(v as f64)
}

pub fn num32(v: f32) -> Value {
    if !v.is_finite() {
        return Value::Null;
    }
    let short = short32(v);
    let exact = if (short as f32).to_bits() == v.to_bits() { short } else { v as f64 };
    serde_json::Number::from_f64(exact).map_or(Value::Null, Value::Number)
}

pub fn vec32(v: &[f32]) -> Value {
    Value::Array(v.iter().map(|x| num32(*x)).collect())
}

fn bare(seg: &str) -> bool {
    !seg.is_empty() && seg.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

pub fn join_path(segs: &[String]) -> String {
    segs.iter().map(|s| if bare(s) { s.clone() } else { Value::from(s.as_str()).to_string() }).collect::<Vec<_>>().join(".")
}

pub fn split_path(text: &str) -> Result<(Vec<String>, usize), String> {
    let b = text.as_bytes();
    let (mut segs, mut i) = (Vec::new(), 0);
    loop {
        if i < b.len() && b[i] == b'"' {
            let mut j = i + 1;
            while j < b.len() && b[j] != b'"' {
                j += if b[j] == b'\\' { 2 } else { 1 };
            }
            if j >= b.len() {
                return Err("路径里的引号没有配对".into());
            }
            segs.push(serde_json::from_str::<String>(&text[i..=j]).map_err(|e| format!("路径段不是合法的 JSON 字符串:{e}"))?);
            i = j + 1;
        } else {
            let start = i;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_' || b[i] == b'-') {
                i += 1;
            }
            if i == start {
                return Err("路径段是空的(段里有特殊字符时要写成 \"…\")".into());
            }
            segs.push(text[start..i].to_string());
        }
        if i < b.len() && b[i] == b'.' {
            i += 1;
        } else {
            return Ok((segs, i));
        }
    }
}

fn flatten(prefix: &mut Vec<String>, v: &Value, out: &mut Vec<(Vec<String>, String)>) {
    match v {
        Value::Object(m) if !m.is_empty() => {
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort();
            for k in keys {
                prefix.push(k.clone());
                flatten(prefix, &m[k], out);
                prefix.pop();
            }
        }
        _ => out.push((prefix.clone(), v.to_string())),
    }
}

impl Doc {
    pub fn new() -> Doc {
        Doc::default()
    }

    pub fn put(&mut self, entity: &str, path: &[&str], value: Value) {
        assert!(!path.is_empty(), "路径不能为空");
        let mut cur = self.entities.entry(entity.to_string()).or_default();
        for seg in &path[..path.len() - 1] {
            let next = cur.entry(seg.to_string()).or_insert_with(|| Value::Object(Map::new()));
            if !next.is_object() {
                *next = Value::Object(Map::new());
            }
            cur = next.as_object_mut().unwrap();
        }
        cur.insert(path[path.len() - 1].to_string(), value);
    }

    pub fn get(&self, entity: &str, path: &[&str]) -> Option<&Value> {
        let mut cur = self.entities.get(entity)?.get(path[0])?;
        for seg in &path[1..] {
            cur = cur.get(seg)?;
        }
        Some(cur)
    }

    pub fn with<'a>(&'a self, component: &'a str) -> impl Iterator<Item = (&'a String, &'a Value)> + 'a {
        self.entities.iter().filter_map(move |(id, m)| m.get(component).map(|v| (id, v)))
    }

    pub fn lines(&self) -> Vec<(String, Vec<String>, String)> {
        let mut out = Vec::new();
        for (id, comps) in &self.entities {
            let mut leaves = Vec::new();
            flatten(&mut Vec::new(), &Value::Object(comps.clone()), &mut leaves);
            out.extend(leaves.into_iter().filter(|(p, _)| !p.is_empty()).map(|(p, v)| (id.clone(), p, v)));
        }
        out
    }

    pub fn to_text(&self) -> String {
        let mut s = String::from(DOC_HEADER);
        s.push('\n');
        for (c, v) in &self.versions {
            s += &format!("#version {c} {v}\n");
        }
        for (id, path, v) in self.lines() {
            s += &format!("{id} {} = {v}\n", join_path(&path));
        }
        s
    }

    pub fn from_text(text: &str) -> Result<Doc, ApiError> {
        let mut doc = Doc::new();
        let mut seen = std::collections::BTreeSet::new();
        for (n, raw) in text.lines().enumerate() {
            let line = raw.trim();
            let bad = |why: String| ApiError::new("bad_doc", format!("文档第 {} 行:{why}", n + 1)).with("line", n + 1).with("text", raw).hint("每行写成:<实体> <组件>.<字段> = <JSON 值>");
            if let Some(v) = line.strip_prefix("#engine-doc") {
                match v.trim().parse::<u32>() {
                    Ok(1) => continue,
                    Ok(v) => return Err(ApiError::new("newer_version", format!("文档的语法是第 {v} 版(#engine-doc {v}),这个引擎只认第 1 版")).with("file", v).with("engine", 1).with("line", n + 1)),
                    Err(_) => return Err(bad("#engine-doc 后面要是版本号".into())),
                }
            }
            if let Some(v) = line.strip_prefix("#version ") {
                let (c, num) = v.trim().split_once(char::is_whitespace).ok_or_else(|| bad("写成 #version <组件> <整数>".into()))?;
                let num: u32 = num.trim().parse().ok().filter(|x| *x >= 1).ok_or_else(|| bad("#version 的版本号要是从 1 起的整数".into()))?;
                if doc.versions.insert(c.to_string(), num).is_some_and(|old| old != num) {
                    return Err(bad(format!("组件 {c} 的 #version 写了两次而且不一样")));
                }
                continue;
            }
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (id, rest) = line.split_once(char::is_whitespace).ok_or_else(|| bad("缺路径".into()))?;
            let rest = rest.trim_start();
            let (segs, used) = split_path(rest).map_err(&bad)?;
            let value = rest[used..].trim_start().strip_prefix('=').ok_or_else(|| bad("路径后面要有 =".into()))?;
            let value: Value = serde_json::from_str(value.trim()).map_err(|e| bad(format!("值不是合法 JSON:{e}")))?;
            if !seen.insert((id.to_string(), segs.clone())) {
                return Err(bad(format!("{id} {} 出现了两次(合并冲突没解干净?)", join_path(&segs))));
            }
            let refs: Vec<&str> = segs.iter().map(String::as_str).collect();
            doc.put(id, &refs, value);
        }
        Ok(doc)
    }

    pub fn to_json(&self) -> Value {
        Value::Object(self.entities.iter().map(|(k, v)| (k.clone(), Value::Object(v.clone()))).collect())
    }

    pub fn from_json(v: &Value) -> Result<Doc, ApiError> {
        let m = v.as_object().ok_or_else(|| ApiError::bad_args("文档要是 {实体: {组件: 值}}"))?;
        let mut doc = Doc::new();
        for (id, comps) in m {
            doc.entities.insert(id.clone(), comps.as_object().cloned().ok_or_else(|| ApiError::bad_args(format!("实体 {id} 的内容要是对象")))?);
        }
        Ok(doc)
    }

    pub fn digest(&self) -> (String, BTreeMap<String, String>) {
        let mut all = Fnv::default();
        let mut parts: BTreeMap<String, Fnv> = BTreeMap::new();
        for (id, path, v) in self.lines() {
            let line = format!("{id} {} = {v}\n", join_path(&path));
            all.write(line.as_bytes());
            parts.entry(path[0].clone()).or_default().write(line.as_bytes());
        }
        (all.hex(), parts.into_iter().map(|(k, h)| (k, h.hex())).collect())
    }

    pub fn merge(&mut self, other: Doc) -> Result<(), ApiError> {
        fn join(a: &mut Map<String, Value>, b: Map<String, Value>, at: &mut Vec<String>) -> Result<(), String> {
            for (k, v) in b {
                at.push(k.clone());
                match (a.get_mut(&k), v) {
                    (None, v) => {
                        a.insert(k, v);
                    }
                    (Some(Value::Object(x)), Value::Object(y)) if !x.is_empty() && !y.is_empty() => join(x, y, at)?,
                    _ => return Err(join_path(at)),
                }
                at.pop();
            }
            Ok(())
        }
        for (id, comps) in other.entities {
            join(self.entities.entry(id.clone()).or_default(), comps, &mut Vec::new()).map_err(|p| ApiError::new("bad_doc", format!("{id} {p} 出现了两次(两个片段都写了它)")).with("entity", id.as_str()).with("path", p))?;
        }
        self.versions.extend(other.versions);
        Ok(())
    }

    pub fn take(&mut self, entity: &str, path: &[&str]) -> Option<Value> {
        fn go(m: &mut Map<String, Value>, path: &[&str]) -> Option<Value> {
            if path.len() == 1 {
                return m.remove(path[0]);
            }
            let child = m.get_mut(path[0])?.as_object_mut()?;
            let out = go(child, &path[1..]);
            if child.is_empty() {
                m.remove(path[0]);
            }
            out
        }
        let comps = self.entities.get_mut(entity)?;
        let out = go(comps, path);
        if comps.is_empty() {
            self.entities.remove(entity);
        }
        out
    }

    pub fn rename(&mut self, from: &[&str], to: &[&str]) {
        for id in self.entities.keys().cloned().collect::<Vec<_>>() {
            if let Some(v) = self.take(&id, from) {
                self.put(&id, to, v);
            }
        }
    }

    pub fn retain_components(&mut self, keep: impl Fn(&str) -> bool) {
        for comps in self.entities.values_mut() {
            comps.retain(|k, _| keep(k));
        }
        self.entities.retain(|_, c| !c.is_empty());
    }
}

pub fn lookup<'a>(comps: &'a Map<String, Value>, path: &str) -> Option<&'a Value> {
    let (segs, used) = split_path(path).ok()?;
    if used != path.len() {
        return None;
    }
    let mut cur = comps.get(&segs[0])?;
    for s in &segs[1..] {
        cur = cur.get(s).or_else(|| s.parse::<usize>().ok().and_then(|i| cur.get(i)))?;
    }
    Some(cur)
}

pub fn glob(pattern: &str, text: &str) -> bool {
    match pattern.split_once('*') {
        None => pattern == text,
        Some((head, tail)) => text.starts_with(head) && (0..=text.len() - head.len()).any(|i| text.is_char_boundary(head.len() + i) && glob(tail, &text[head.len() + i..])),
    }
}

pub fn condition(comps: &Map<String, Value>, cond: &Value) -> Result<bool, ApiError> {
    let bad = || ApiError::bad_args(format!("条件要写成 [路径, 运算, 值]:{cond}")).hint("运算:== != < <= > >= near has exists missing like");
    let a = cond.as_array().filter(|a| a.len() >= 2).ok_or_else(bad)?;
    let (path, op) = (a[0].as_str().ok_or_else(bad)?, a[1].as_str().ok_or_else(bad)?);
    let got = lookup(comps, path);
    let want = a.get(2).unwrap_or(&Value::Null);
    let num = |f: fn(f64, f64) -> bool| got.and_then(Value::as_f64).zip(want.as_f64()).is_some_and(|(x, y)| f(x, y));
    Ok(match op {
        "exists" => got.is_some(),
        "missing" => got.is_none(),
        "==" => got.is_some_and(|g| g == want || g.as_f64().zip(want.as_f64()).is_some_and(|(x, y)| x == y)),
        "!=" => !got.is_some_and(|g| g == want || g.as_f64().zip(want.as_f64()).is_some_and(|(x, y)| x == y)),
        "<" => num(|x, y| x < y),
        "<=" => num(|x, y| x <= y),
        ">" => num(|x, y| x > y),
        ">=" => num(|x, y| x >= y),
        "near" => {
            let tol = a.get(3).and_then(Value::as_f64).unwrap_or(1e-6);
            let close = |g: &Value, w: &Value| g.as_f64().zip(w.as_f64()).is_some_and(|(x, y)| (x - y).abs() <= tol);
            match (got, want) {
                (Some(Value::Array(g)), Value::Array(w)) => g.len() == w.len() && g.iter().zip(w).all(|(x, y)| close(x, y)),
                (Some(g), w) => close(g, w),
                _ => false,
            }
        }
        "has" => match got {
            Some(Value::Array(v)) => v.contains(want),
            Some(Value::Object(m)) => want.as_str().is_some_and(|k| m.contains_key(k)),
            Some(Value::String(s)) => want.as_str().is_some_and(|k| s.contains(k)),
            _ => false,
        },
        "like" => got.and_then(Value::as_str).zip(want.as_str()).is_some_and(|(g, p)| glob(p, g)),
        _ => return Err(bad()),
    })
}
