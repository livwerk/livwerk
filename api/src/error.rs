use serde_json::{Value, json};

#[derive(Clone, Debug, PartialEq)]
pub struct ApiError {
    pub code: &'static str,
    pub msg: String,
    pub ctx: Value,
    pub hint: String,
}

impl ApiError {
    pub fn new(code: &'static str, msg: impl Into<String>) -> ApiError {
        ApiError { code, msg: msg.into(), ctx: Value::Null, hint: String::new() }
    }
    pub fn with(mut self, key: &str, value: impl Into<Value>) -> ApiError {
        if !self.ctx.is_object() {
            self.ctx = json!({});
        }
        self.ctx[key] = value.into();
        self
    }
    pub fn hint(mut self, hint: impl Into<String>) -> ApiError {
        self.hint = hint.into();
        self
    }
    pub fn to_json(&self) -> Value {
        let mut v = json!({ "code": self.code, "msg": self.msg });
        if !self.ctx.is_null() {
            v["ctx"] = self.ctx.clone();
        }
        if !self.hint.is_empty() {
            v["hint"] = Value::from(self.hint.as_str());
        }
        v
    }
    pub fn bad_args(msg: impl Into<String>) -> ApiError {
        ApiError::new("bad_args", msg)
    }
    pub fn not_found(msg: impl Into<String>) -> ApiError {
        ApiError::new("not_found", msg)
    }
}
