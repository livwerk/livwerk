use engine_api::Value;
use toml_edit::{Array, DocumentMut, Item, Table, value};

fn item(v: &Value) -> Item {
    match v {
        Value::Number(n) => value(n.as_i64().unwrap_or_default()),
        Value::Array(l) => value(l.iter().filter_map(Value::as_str).collect::<Array>()),
        v => value(v.as_str().unwrap_or_default()),
    }
}

fn same(a: &Item, b: &Item) -> bool {
    let flat = |i: &Item| i.as_value().map(|v| v.clone().decorated("", "").to_string().split_whitespace().collect::<String>().replace(",]", "]").replace('\'', "\"").replace("\\\\", "\\"));
    flat(a).is_some() && flat(a) == flat(b)
}

pub fn has(text: &str) -> bool {
    text.parse::<DocumentMut>().is_ok_and(|d| d.get("mcp_servers").and_then(|s| s.get("livwerk")).is_some())
}

pub fn edit(old: Option<&str>, entry: Option<&[(&str, Value)]>) -> Result<Option<String>, String> {
    let (mark, body) = old.map_or(("", ""), |t| t.strip_prefix('\u{feff}').map_or(("", t), |t| ("\u{feff}", t)));
    let crlf = body.contains("\r\n") && body.matches('\n').count() == body.matches("\r\n").count();
    let plain = if crlf { body.replace("\r\n", "\n") } else { body.to_string() };
    let mut doc: DocumentMut = plain.parse().map_err(|e: toml_edit::TomlError| format!("invalid TOML: {}", e.message()))?;
    let had = doc.get("mcp_servers").and_then(|s| s.get("livwerk")).is_some();
    match entry {
        Some(entry) => {
            let servers = doc.entry("mcp_servers").or_insert_with(|| { let mut t = Table::new(); t.set_implicit(true); Item::Table(t) });
            let servers = servers.as_table_like_mut().ok_or("mcp_servers is not a table")?;
            if !had {
                let mut t = Table::new();
                if !plain.trim().is_empty() {
                    t.decor_mut().set_prefix("\n");
                }
                servers.insert("livwerk", Item::Table(t));
            }
            let own = servers.get_mut("livwerk").and_then(Item::as_table_like_mut).ok_or("mcp_servers.livwerk is not a table")?;
            if own.contains_key("url") {
                return Err("a remote server named livwerk is already configured. Remove it first".into());
            }
            let mut moved = !had;
            for (k, v) in entry {
                let now = item(v);
                let limit = k.ends_with("_sec") && own.contains_key(k);
                if !limit && own.get(k).is_none_or(|was| !same(was, &now)) {
                    own.insert(k, now);
                    moved = true;
                }
            }
            if !moved {
                return Ok(old.map(String::from));
            }
        }
        None if !had => return Ok(old.map(String::from)),
        None => {
            let empty = doc.get_mut("mcp_servers").and_then(Item::as_table_like_mut).is_some_and(|s| { s.remove("livwerk"); s.is_empty() });
            if empty {
                doc.remove("mcp_servers");
            }
        }
    }
    let text = doc.to_string();
    if entry.is_none() && text.trim().is_empty() {
        return Ok(None);
    }
    Ok(Some(format!("{mark}{}", if crlf { text.replace('\n', "\r\n") } else { text })))
}
