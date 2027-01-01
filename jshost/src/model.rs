use crate::{Arg, Js, invoke_text, run_value, string, failure, MATH};

pub(crate) struct Runtime {
    pub bindings: v8::Global<v8::Value>,
    pub meta: v8::Global<v8::Function>,
    pub lend: v8::Global<v8::Function>,
    dispatch: v8::Global<v8::Function>,
}

pub(crate) fn install<'s>(scope: &mut v8::PinScope<'s, '_>, native: v8::Local<'s, v8::Object>, code: &str) -> Result<(), String> {
    let factory = run_value(scope, code, "engine:kit.js")?.ok_or("Expected a model factory")?;
    v8::tc_scope!(let tc, scope);
    let factory = v8::Local::new(tc, factory);
    let this = v8::undefined(tc).into();
    let value = factory.call(tc, this, &[native.into()]).ok_or_else(|| failure(tc))?;
    let host = v8::Local::<v8::Object>::try_from(value).map_err(|_| "Invalid model runtime")?;
    let field = |scope: &mut v8::PinScope<'_, '_>, key: &str| {
        let k = string(scope, key);
        host.get(scope, k.into()).map(|v| v8::Global::new(scope, v)).ok_or_else(|| format!("Missing runtime member {key}"))
    };
    let bindings = field(tc, "bindings")?;
    let standard = field(tc, "builtins")?;
    let standard = v8::Local::new(tc, standard);
    let standard = v8::Local::<v8::Object>::try_from(standard).map_err(|_| "Invalid model builtins")?;
    let global = tc.get_current_context().global(tc);
    for key in ["Math", "Date", "console", "performance", "queueMicrotask"] {
        let k = string(tc, key);
        let value = standard.get(tc, k.into()).ok_or("Missing standard binding")?;
        global.set(tc, k.into(), value).ok_or_else(|| failure(tc))?;
    }
    let mut function = |name: &str| -> Result<_, String> {
        let value = field(tc, name)?;
        let f = v8::Local::<v8::Function>::try_from(v8::Local::new(tc, value)).map_err(|_| format!("Invalid runtime function {name}"))?;
        Ok(v8::Global::new(tc, f))
    };
    let runtime = Runtime { bindings, meta: function("meta")?, lend: function("lend")?, dispatch: function("dispatch")? };
    tc.set_slot(runtime);
    Ok(())
}

impl Js {
    pub fn model(bridge: Box<dyn crate::Bridge>, code: &str) -> Result<Self, String> {
        Self::create(bridge, &MATH.join(","), code)
    }

    pub fn action(&mut self, command: &str, data: &str) -> Result<String, String> {
        self.enter(|scope| {
            let f = scope.get_slot::<Runtime>().ok_or("Not a model runtime")?.dispatch.clone();
            invoke_text(scope, &f, &[Arg::Text(command), Arg::Text(data)], true)
        })
    }
}
