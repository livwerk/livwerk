use super::{Bridge, Form, MATH, with};
use serde_json::json;
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

type Handler = Rc<dyn Fn(&str, &str) -> Result<String, String>>;
thread_local! {
    static HOST: RefCell<Option<Handler>> = const { RefCell::new(None) };
}

struct Reset(Option<Handler>);

impl Drop for Reset {
    fn drop(&mut self) {
        HOST.with(|slot| slot.replace(self.0.take()));
    }
}

pub fn drive<T>(host: impl Fn(&str, &str) -> Result<String, String> + 'static, f: impl FnOnce() -> T) -> T {
    let _reset = Reset(HOST.with(|slot| slot.replace(Some(Rc::new(host)))));
    f()
}

pub fn dispatch(kind: &str, payload: &str) -> Result<String, String> {
    let host = HOST.with(|slot| slot.borrow().clone()).ok_or("Livwerk: no active JavaScript runtime on this thread")?;
    host(kind, payload)
}

fn link(b: &mut dyn Bridge, spec: &str, from: &Path) -> Result<String, String> {
    let (key, text) = match b.library(spec, from, false) {
        Some(Ok(book)) if book.form == Form::Module => (book.path, book.text),
        Some(Ok(book)) => return Err(format!("{} requires the standalone CLI; the native JS host loads ESM only", book.name)),
        Some(Err(e)) => return Err(e),
        None => b.module(spec, from).ok_or_else(|| format!("Cannot import {spec}"))??,
    };
    Ok(json!({"key":key,"text":text}).to_string())
}

fn pair(input: &str) -> Result<[String; 2], String> {
    serde_json::from_str(input).map_err(|e| e.to_string())
}

pub fn exchange(kind: &str, payload: &str) -> Result<String, String> {
    with(|bridge| match kind {
        "call" => {
            let [name, body] = pair(payload)?;
            Ok(bridge.call(&name, &body))
        }
        "link" => {
            let [spec, from] = pair(payload)?;
            link(bridge, &spec, Path::new(&from))
        }
        "source" => bridge.source(Path::new(payload)).ok_or("No source available")?,
        "linked" => bridge.linked().map(|_| String::new()),
        "read" => serde_json::to_string(&bridge.read_file(payload)?).map_err(|e| e.to_string()),
        "log" => { bridge.log(payload); Ok(String::new()) }
        "info" => Ok(bridge.info()),
        "mathNames" => Ok(MATH.join(",")),
        _ => Err(format!("Unknown Livwerk request: {kind}")),
    }).ok_or("No active model")?
}
