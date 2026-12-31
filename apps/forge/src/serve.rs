use crate::env::env;
use crate::script::Core;
use crate::stage::{Stage, stage};
use engine_api::{Value, json};
use engine_jshost::Js;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::{BufRead, Write};
use std::rc::Rc;

pub struct Session {
    core: Rc<RefCell<Core>>,
    js: Js,
    undo: Vec<Stage>,
    marks: BTreeMap<String, Stage>,
}

fn tools() -> Value {
    let obj = |props: Value, req: &[&str]| json!({"type": "object", "properties": props, "required": req});
    json!([
        {"name": "run", "description": "在常驻的工作台上跑一段 JS(livwerk 的脚本环境:livwerk.mesh.box({…})、livwerk.call、parts、fm、sind …;写法见 help {topic: \"script\"})。最后一个表达式的值交回;顶层的 var / globalThis.x 留到下一次,const / let 只在这一段里。strict:跑完有不封闭的物体就整个退回去", "inputSchema": obj(json!({"code": {"type": "string"}, "strict": {"type": "boolean"}}), &["code"])},
        {"name": "call", "description": "调一条命令(名字 + 参数,同 livwerk call)", "inputSchema": obj(json!({"name": {"type": "string"}, "args": {"type": "object"}}), &["name"])},
        {"name": "inspect", "description": "工作台上有什么:各物体的三角形数、尺寸、封闭没有、体积;材质;存档点", "inputSchema": obj(json!({}), &[])},
        {"name": "tx", "description": "撤销和存档点:action = undo(退回上一步改动之前)/ checkpoint(存档点 tag)/ rollback(回到存档点 tag)/ reset(清空工作台)", "inputSchema": obj(json!({"action": {"type": "string", "enum": ["undo", "checkpoint", "rollback", "reset"]}, "tag": {"type": "string"}}), &["action"])},
        {"name": "help", "description": "说明,分层看:不给 topic = 有哪些页和组;mesh = 这一组一行一条;mesh.lathe = 一条命令,后面加参数名或 full 看细节", "inputSchema": obj(json!({"topic": {"type": "string"}}), &[])},
    ])
}

impl Session {
    pub fn new(core: Rc<RefCell<Core>>) -> Result<Session, String> {
        core.borrow_mut().capture = Some(Vec::new());
        let js = env(core.clone())?;
        Ok(Session { core, js, undo: Vec::new(), marks: BTreeMap::new() })
    }

    fn snap(&self) -> Stage {
        stage(&mut self.core.borrow_mut().ctx).clone()
    }
    fn put(&self, s: Stage) {
        *stage(&mut self.core.borrow_mut().ctx) = s;
    }
    fn save_undo(&mut self) {
        let s = self.snap();
        self.undo.push(s);
        if self.undo.len() > 20 {
            self.undo.remove(0);
        }
    }

    fn inspect(&self) -> Value {
        let mut c = self.core.borrow_mut();
        let st = stage(&mut c.ctx);
        let objs: Vec<Value> = st.objs.iter().map(|(id, o)| {
            let mut b = crate::cmd_mesh::brief(id, &o.mesh);
            b["solid"] = crate::cmd_mesh::solid(&o.mesh);
            b
        }).collect();
        json!({"objects": objs, "mats": st.mats.keys().collect::<Vec<_>>(), "checkpoints": self.marks.keys().collect::<Vec<_>>(), "undo": self.undo.len()})
    }

    pub fn handle(&mut self, tool: &str, a: &Value) -> (Result<Value, String>, Vec<String>) {
        self.core.borrow_mut().failed_checks = 0;
        let res = match tool {
            "run" => {
                let code = a["code"].as_str().unwrap_or("");
                self.save_undo();
                let before = self.undo.last().cloned();
                let src = format!("JSON.stringify((0, eval)({}) ?? null)", serde_json::to_string(&format!("{{\n{code}\n}}")).unwrap_or_default());
                match self.js.eval(&src) {
                    Ok(text) => {
                        let v: Value = serde_json::from_str(&text).unwrap_or(Value::String(text));
                        let open: Vec<String> = if a["strict"].as_bool() == Some(true) {
                            let mut c = self.core.borrow_mut();
                            stage(&mut c.ctx).objs.iter().filter(|(_, o)| o.mesh.nt() > 0 && !engine_core_mesh::check::check(&o.mesh, 1e-5).closed()).map(|(k, _)| k.clone()).collect()
                        } else {
                            Vec::new()
                        };
                        if open.is_empty() {
                            Ok(json!({"value": v, "failed_checks": self.core.borrow().failed_checks}))
                        } else {
                            if let Some(s) = before {
                                self.put(s);
                            }
                            self.undo.pop();
                            Err(format!("strict:跑完这些物体不封闭,整段退回去了:{open:?}(mesh.check {{solid: true}} 看毛病)"))
                        }
                    }
                    Err(e) => Err(e),
                }
            }
            "call" => {
                self.save_undo();
                let name = a["name"].as_str().unwrap_or("").to_string();
                let r = self.core.borrow_mut().call(&name, &a["args"]);
                r.map_err(|e| e.to_json().to_string())
            }
            "inspect" => Ok(self.inspect()),
            "help" => {
                let c = self.core.borrow();
                crate::help::help(&c.reg, &a["topic"].as_str().unwrap_or("").split_whitespace().collect::<Vec<_>>()).map(Value::String).map_err(|e| e.to_json().to_string())
            }
            "tx" => {
                let tag = a["tag"].as_str().unwrap_or("default").to_string();
                match a["action"].as_str().unwrap_or("") {
                    "undo" => match self.undo.pop() {
                        Some(s) => {
                            self.put(s);
                            Ok(json!({"undone": true, "left": self.undo.len()}))
                        }
                        None => Err("没有可以撤销的".into()),
                    },
                    "checkpoint" => {
                        let s = self.snap();
                        self.marks.insert(tag.clone(), s);
                        Ok(json!({"checkpoint": tag}))
                    }
                    "rollback" => match self.marks.get(&tag).cloned() {
                        Some(s) => {
                            self.save_undo();
                            self.put(s);
                            Ok(json!({"rolled_back_to": tag}))
                        }
                        None => Err(format!("没有存档点 {tag}(有:{:?})", self.marks.keys().collect::<Vec<_>>())),
                    },
                    "reset" => {
                        self.save_undo();
                        self.put(Stage::default());
                        Ok(json!({"reset": true}))
                    }
                    other => Err(format!("不认识的 action {other}:undo / checkpoint / rollback / reset")),
                }
            }
            other => Err(format!("没有工具 {other}:run / call / inspect / tx / help")),
        };
        let log = self.core.borrow_mut().capture.as_mut().map(std::mem::take).unwrap_or_default();
        (res, log)
    }
}

fn send(out: &mut impl Write, v: &Value) {
    let _ = writeln!(out, "{v}");
    let _ = out.flush();
}

pub fn serve(core: Rc<RefCell<Core>>) -> Result<(), String> {
    let mut s = Session::new(core)?;
    let (stdin, mut out) = (std::io::stdin(), std::io::stdout());
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let req: Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(e) => {
                send(&mut out, &json!({"err": format!("不是合法 JSON:{e}")}));
                continue;
            }
        };
        let (res, log) = s.handle(req["tool"].as_str().unwrap_or(""), &req["args"]);
        send(&mut out, &match res {
            Ok(v) => json!({"ok": v, "log": log}),
            Err(e) => json!({"err": e, "log": log}),
        });
    }
    Ok(())
}

pub fn mcp(core: Rc<RefCell<Core>>) -> Result<(), String> {
    let mut s = Session::new(core)?;
    let (stdin, mut out) = (std::io::stdin(), std::io::stdout());
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let Ok(req) = serde_json::from_str::<Value>(&line) else { continue };
        let id = req["id"].clone();
        if id.is_null() {
            continue;
        }
        let p = &req["params"];
        let result = match req["method"].as_str().unwrap_or("") {
            "initialize" => json!({"protocolVersion": p["protocolVersion"].as_str().unwrap_or("2024-11-05"), "capabilities": {"tools": {}}, "serverInfo": {"name": "livwerk", "version": env!("CARGO_PKG_VERSION")}, "instructions": "livwerk:给 AI 用的建模工坊。先 help 看命令;run 跑 JS(livwerk.mesh.box({…}) …),工作台在几次调用之间留着;tx 撤销、存档点;实体做完 mesh.check {solid: true}"}),
            "ping" => json!({}),
            "tools/list" => json!({"tools": tools()}),
            "tools/call" => {
                let (res, log) = s.handle(p["name"].as_str().unwrap_or(""), &p["arguments"]);
                let (text, is_err) = match res {
                    Ok(v) => (serde_json::to_string_pretty(&json!({"result": v, "log": log})).unwrap_or_default(), false),
                    Err(e) => (serde_json::to_string_pretty(&json!({"error": e, "log": log})).unwrap_or_default(), true),
                };
                json!({"content": [{"type": "text", "text": text}], "isError": is_err})
            }
            m => {
                send(&mut out, &json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": format!("没有方法 {m}")}}));
                continue;
            }
        };
        send(&mut out, &json!({"jsonrpc": "2.0", "id": id, "result": result}));
    }
    Ok(())
}
