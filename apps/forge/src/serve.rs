use crate::env::env;
use crate::mcp::{Reply, listen};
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
        {"name": "run", "description": "Run JS on the live workbench, e.g. livwerk.mesh.box({...}). Returns the last expression. globalThis.x persists; const and let do not. strict rolls everything back if an object ends up open", "inputSchema": obj(json!({"code": {"type": "string"}, "strict": {"type": "boolean"}}), &["code"])},
        {"name": "call", "description": "Call one command by name, like livwerk call", "inputSchema": obj(json!({"name": {"type": "string"}, "args": {"type": "object"}}), &["name"])},
        {"name": "inspect", "description": "What is on the workbench: triangles, size, closed or open, volume, materials, checkpoints", "inputSchema": obj(json!({}), &[])},
        {"name": "tx", "description": "undo the last change, save or roll back to a checkpoint by tag, or reset the workbench", "inputSchema": obj(json!({"action": {"type": "string", "enum": ["undo", "checkpoint", "rollback", "reset"]}, "tag": {"type": "string"}}), &["action"])},
        {"name": "help", "description": "Reference. Omit topic for the index; mesh lists a group, mesh.lathe shows one command", "inputSchema": obj(json!({"topic": {"type": "string"}}), &[])},
    ])
}

impl Session {
    pub fn new(core: Rc<RefCell<Core>>) -> Result<Session, String> {
        core.borrow_mut().capture = Some(Vec::new());
        let mut js = env(core.clone())?;
        crate::talk::module(&mut js, &core, "import * as api from 'livwerk'; Object.assign(globalThis, api); export default '';".into())?;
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
                            Err(format!("strict: rolled back because these objects are open: {open:?}. Inspect them with mesh.check {{solid: true}}"))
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
                        None => Err("Nothing to undo".into()),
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
                        None => Err(format!("No checkpoint {tag}. Available: {:?}", self.marks.keys().collect::<Vec<_>>())),
                    },
                    "reset" => {
                        self.save_undo();
                        self.put(Stage::default());
                        Ok(json!({"reset": true}))
                    }
                    other => Err(format!("Unknown action {other}. Use undo, checkpoint, rollback or reset")),
                }
            }
            other => Err(format!("Unknown tool {other}. Use run, call, inspect, tx or help")),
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
                send(&mut out, &json!({"err": format!("Invalid JSON: {e}")}));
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
    listen(&tools(), "A live Livwerk workbench. Objects stay between calls. Start with help, build with run or call, and use tx to undo or save checkpoints.", |name, a| {
        let (res, log) = s.handle(name, a);
        let (v, bad) = match res {
            Ok(v) => (json!({"result": v, "log": log}), false),
            Err(e) => (json!({"error": e, "log": log}), true),
        };
        Reply::text(v.to_string(), bad)
    });
    Ok(())
}
