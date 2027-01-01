use engine_api::{Plugin, Value, json};
use std::io::{BufRead, Write};

const MODERN: &str = "2026-07-28";
const LEGACY: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const SERVER: &str = "io.modelcontextprotocol/serverInfo";

pub struct Reply {
    pub content: Vec<Value>,
    pub bad: bool,
}

impl Reply {
    pub fn text(text: impl Into<String>, bad: bool) -> Reply {
        Reply { content: vec![json!({"type": "text", "text": text.into()})], bad }
    }
}

fn send(v: &Value) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{v}");
    let _ = out.flush();
}

pub fn listen(tools: &Value, about: &str, mut call: impl FnMut(&str, &Value) -> Reply) {
    let who = json!({"name": "livwerk", "version": env!("CARGO_PKG_VERSION")});
    let can = json!({"tools": {}});
    let mut input = std::io::stdin().lock();
    let mut line = Vec::new();
    while { line.clear(); input.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) } {
        let Ok(req) = serde_json::from_str::<Value>(String::from_utf8_lossy(&line).trim()) else { continue };
        let (id, p) = (&req["id"], &req["params"]);
        let Some(method) = req["method"].as_str().filter(|_| !id.is_null()) else { continue };
        let fail = |code: i32, text: String, data: Value| send(&json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": text, "data": data}}));
        let asked = p["_meta"][VERSION].as_str();
        if let Some(v) = asked.filter(|v| *v != MODERN) {
            let known: Vec<&str> = [MODERN].into_iter().chain(LEGACY).collect();
            fail(-32022, "Unsupported protocol version".into(), json!({"supported": known, "requested": v}));
            continue;
        }
        let mut result = match method {
            "initialize" => {
                let v = p["protocolVersion"].as_str().filter(|v| LEGACY.contains(v)).unwrap_or(LEGACY[0]);
                json!({"protocolVersion": v, "capabilities": can, "serverInfo": who, "instructions": about})
            }
            "server/discover" => json!({"supportedVersions": [MODERN], "capabilities": can, "instructions": about}),
            "ping" => json!({}),
            "tools/list" => json!({"tools": tools}),
            "tools/call" => {
                let r = call(p["name"].as_str().unwrap_or_default(), &p["arguments"]);
                json!({"content": r.content, "isError": r.bad})
            }
            m => {
                fail(-32601, format!("Unknown method {m}"), Value::Null);
                continue;
            }
        };
        if asked.is_some() || method == "server/discover" {
            result["resultType"] = json!("complete");
            result["_meta"] = json!({SERVER: who});
            if method != "tools/call" {
                (result["ttlMs"], result["cacheScope"]) = (json!(3_600_000), json!("public"));
            }
        }
        send(&json!({"jsonrpc": "2.0", "id": id, "result": result}));
    }
}

pub fn early(argv: &[String], extra: &[&dyn Plugin]) -> Option<i32> {
    let bench = argv.iter().any(|a| a == "--workbench");
    match argv.first()?.as_str() {
        #[cfg(not(target_arch = "wasm32"))]
        "setup" => Some(crate::setup::main(&argv[1..])),
        "mcp" if bench && cfg!(feature = "node") => {
            crate::voice::err("Error: livwerk mcp --workbench requires the standalone Livwerk CLI");
            Some(1)
        }
        "mcp" if !bench => Some(crate::mcp_tools::main(&argv[1..], extra)),
        _ => None,
    }
}
