use engine_api::Value;

struct Member {
    key: String,
    from: usize,
    at: usize,
    to: usize,
}

struct Scan<'a>(&'a [u8]);

impl Scan<'_> {
    fn bad<T>(&self, at: usize) -> Result<T, String> {
        let line = self.0[..at.min(self.0.len())].iter().filter(|c| **c == b'\n').count() + 1;
        Err(format!("invalid JSON near line {line}"))
    }

    fn gap(&self, mut i: usize) -> usize {
        let b = self.0;
        loop {
            match (b.get(i), b.get(i + 1)) {
                (Some(c), _) if c.is_ascii_whitespace() => i += 1,
                (Some(b'/'), Some(b'/')) => i += b[i..].iter().position(|c| *c == b'\n').unwrap_or(b.len() - i),
                (Some(b'/'), Some(b'*')) => i = b[i + 2..].windows(2).position(|w| w == b"*/").map_or(b.len(), |k| i + 4 + k),
                _ => return i,
            }
        }
    }

    fn string(&self, mut i: usize) -> Result<usize, String> {
        let from = i;
        if self.0.get(i) != Some(&b'"') {
            return self.bad(i);
        }
        i += 1;
        while let Some(c) = self.0.get(i) {
            match c {
                b'"' => return Ok(i + 1),
                b'\\' => i += 2,
                _ => i += 1,
            }
        }
        self.bad(from)
    }

    fn value(&self, i: usize) -> Result<usize, String> {
        match self.0.get(i) {
            Some(b'{') => self.object(i).map(|x| x.1),
            Some(b'[') => {
                let mut i = self.gap(i + 1);
                while self.0.get(i) != Some(&b']') {
                    i = self.gap(self.value(i)?);
                    match self.0.get(i) {
                        Some(b',') => i = self.gap(i + 1),
                        Some(b']') => {}
                        _ => return self.bad(i),
                    }
                }
                Ok(i + 1)
            }
            Some(b'"') => self.string(i),
            _ => {
                let n = self.0[i.min(self.0.len())..].iter().take_while(|c| c.is_ascii_alphanumeric() || b"+-.".contains(c)).count();
                if n == 0 { self.bad(i) } else { Ok(i + n) }
            }
        }
    }

    fn object(&self, i: usize) -> Result<(Vec<Member>, usize), String> {
        if self.0.get(i) != Some(&b'{') {
            return self.bad::<()>(i).map(|_| (Vec::new(), i)).map_err(|e| e + ": expected an object");
        }
        let (mut l, mut i) = (Vec::new(), self.gap(i + 1));
        while self.0.get(i) != Some(&b'}') {
            let (from, end) = (i, self.string(i)?);
            let Ok(key) = serde_json::from_slice::<String>(&self.0[from..end]) else { return self.bad(from) };
            i = self.gap(end);
            if self.0.get(i) != Some(&b':') {
                return self.bad(i);
            }
            let at = self.gap(i + 1);
            let to = self.value(at)?;
            l.push(Member { key, from, at, to });
            i = self.gap(to);
            match self.0.get(i) {
                Some(b',') => i = self.gap(i + 1),
                Some(b'}') => {}
                _ => return self.bad(i),
            }
        }
        Ok((l, i + 1))
    }

    fn walk(&self, path: &[&str]) -> Result<(usize, usize), String> {
        let (mut at, mut deep) = (self.gap(0), 0);
        for key in path {
            match self.object(at)?.0.into_iter().find(|m| m.key == *key) {
                Some(m) => (at, deep) = (m.at, deep + 1),
                None => break,
            }
        }
        Ok((at, deep))
    }
}

fn lead(text: &str, at: usize) -> Option<&str> {
    let line = &text[text[..at].rfind('\n')? + 1..at];
    line.bytes().all(|c| c == b' ' || c == b'\t').then_some(line)
}

fn own_lead(text: &str, at: usize) -> &str {
    let line = &text[text[..at].rfind('\n').map_or(0, |i| i + 1)..at];
    &line[..line.len() - line.trim_start_matches([' ', '\t']).len()]
}

pub fn check(text: &str) -> Result<(), String> {
    let s = Scan(text.as_bytes());
    let end = s.object(s.gap(0))?.1;
    if s.gap(end) < text.len() { s.bad(end) } else { Ok(()) }
}

pub fn has(text: &str, path: &[&str]) -> Result<bool, String> {
    Ok(Scan(text.as_bytes()).walk(path)?.1 == path.len())
}

pub fn put(text: &str, path: &[&str], value: &Value) -> Result<String, String> {
    let s = Scan(text.as_bytes());
    let (at, deep) = s.walk(path)?;
    let Some((key, rest)) = path[deep..].split_first() else {
        let to = s.value(at)?;
        let same = serde_json::from_str::<Value>(&text[at..to]).is_ok_and(|v| v == *value);
        return Ok(if same { text.to_string() } else { format!("{}{value}{}", &text[..at], &text[to..]) });
    };
    let (l, end) = s.object(at)?;
    let value = rest.iter().rev().fold(value.clone(), |v, k| Value::Object([(k.to_string(), v)].into_iter().collect()));
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let root = s.object(s.gap(0))?.0;
    let unit = root.first().and_then(|m| lead(text, m.from)).filter(|u| !u.is_empty()).unwrap_or("  ").to_string();
    let Some(last) = l.last() else {
        let pad = own_lead(text, at);
        let inner = format!("{pad}{unit}");
        let kept = Some(&text[at + 1..end - 1]).filter(|t| !t.trim().is_empty()).map_or(format!("{nl}{pad}"), str::to_string);
        return Ok(format!("{}{{{nl}{inner}{}: {}{kept}}}{}", &text[..at], Value::from(*key), pretty(&value, &inner, &unit, nl), &text[end..]));
    };
    let more = match lead(text, last.from) {
        Some(pad) => format!(",{nl}{pad}{}: {}", Value::from(*key), pretty(&value, pad, &unit, nl)),
        None => format!(", {}: {value}", Value::from(*key)),
    };
    Ok(format!("{}{more}{}", &text[..last.to], &text[last.to..]))
}

fn pretty(v: &Value, pad: &str, unit: &str, nl: &str) -> String {
    match v {
        Value::Object(m) if !m.is_empty() => {
            let inner = format!("{pad}{unit}");
            let rows: Vec<String> = m.iter().map(|(k, v)| format!("{inner}{}: {}", Value::from(k.as_str()), pretty(v, &inner, unit, nl))).collect();
            format!("{{{nl}{}{nl}{pad}}}", rows.join(&format!(",{nl}")))
        }
        Value::Array(l) => format!("[{}]", l.iter().map(Value::to_string).collect::<Vec<_>>().join(", ")),
        v => v.to_string(),
    }
}

pub fn cut(text: &str, path: &[&str]) -> Result<String, String> {
    let (Some((key, above)), s) = (path.split_last(), Scan(text.as_bytes())) else { return Ok(text.to_string()) };
    let (at, deep) = s.walk(above)?;
    if deep < above.len() {
        return Ok(text.to_string());
    }
    let l = s.object(at)?.0;
    let Some(i) = l.iter().position(|m| m.key == *key) else { return Ok(text.to_string()) };
    let (from, to) = match (i.checked_sub(1).map(|k| &l[k]), l.get(i + 1)) {
        (Some(was), _) => (was.to, l[i].to),
        (None, Some(next)) => (l[i].from, next.from),
        (None, None) => {
            let next = s.gap(l[i].to);
            (l[i].from, if text.as_bytes()[next] == b',' { next + 1 } else { l[i].to })
        }
    };
    Ok(format!("{}{}", &text[..from], &text[to..]))
}

pub fn bare(text: &str, path: &[&str]) -> Result<bool, String> {
    let s = Scan(text.as_bytes());
    let (at, deep) = s.walk(path)?;
    if deep < path.len() || text.as_bytes().get(at) != Some(&b'{') {
        return Ok(false);
    }
    let (l, end) = s.object(at)?;
    Ok(l.is_empty() && text[at + 1..end - 1].trim().is_empty())
}
