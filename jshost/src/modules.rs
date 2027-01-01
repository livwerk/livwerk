use crate::{bridge, describe, failure, library, string, throw};
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};

#[derive(Default)]
pub(crate) struct Modules {
    pub(crate) by_path: HashMap<PathBuf, v8::Global<v8::Module>>,
    pub(crate) by_hash: HashMap<i32, PathBuf>,
    pub(crate) main: Option<PathBuf>,
}

pub(crate) unsafe extern "C" fn meta(context: v8::Local<v8::Context>, module: v8::Local<v8::Module>, to: v8::Local<v8::Object>) {
    v8::callback_scope!(unsafe scope, context);
    let Some((path, main)) = scope.get_slot::<Modules>().and_then(|m| { let p = m.by_hash.get(&module.get_identity_hash().get())?; Some((p.clone(), m.main.as_ref() == Some(p))) }) else { return };
    let (key, yes) = (string(scope, "main"), v8::Boolean::new(scope, main));
    to.create_data_property(scope, key.into(), yes.into());
    for (k, v) in [("path", path.to_string_lossy()), ("dir", path.parent().unwrap_or(Path::new("")).to_string_lossy())] {
        let (key, v) = (string(scope, k), string(scope, &v));
        to.create_data_property(scope, key.into(), v.into());
    }
    if let Some(runtime) = scope.get_slot::<crate::model::Runtime>() {
        if path == Path::new("livwerk:bindings") {
            let bindings = v8::Local::new(scope, runtime.bindings.clone());
            let key = string(scope, "bindings");
            to.create_data_property(scope, key.into(), bindings);
        } else {
            let f = v8::Local::new(scope, runtime.meta.clone());
            let this = v8::undefined(scope).into();
            let own = module.get_module_namespace();
            f.call(scope, this, &[to.into(), own]);
        }
    }
}

pub fn tidy(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => drop(out.pop()),
            other => out.push(other),
        }
    }
    out
}

pub(crate) fn module_at<'s>(scope: &mut v8::PinScope<'s, '_>, path: &Path) -> Option<v8::Local<'s, v8::Module>> {
    let path = tidy(path);
    if let Some(known) = scope.get_slot::<Modules>().and_then(|m| m.by_path.get(&path)).cloned() {
        return Some(v8::Local::new(scope, known));
    }
    let own = bridge(scope).borrow_mut().source(&path);
    match own.unwrap_or_else(|| std::fs::read_to_string(&path).map_err(|e| format!("Cannot read module {}: {e}", path.display()))) {
        Ok(text) => compile(scope, path, &text),
        Err(e) => {
            throw(scope, &e);
            None
        }
    }
}

fn compile<'s>(scope: &mut v8::PinScope<'s, '_>, path: PathBuf, text: &str) -> Option<v8::Local<'s, v8::Module>> {
    let (code, name) = (string(scope, text), string(scope, &path.to_string_lossy()));
    let origin = v8::ScriptOrigin::new(scope, name.into(), 0, 0, false, 0, None, false, false, true, None);
    let mut source = v8::script_compiler::Source::new(code, Some(&origin));
    let module = v8::script_compiler::compile_module(scope, &mut source)?;
    let (kept, hash) = (v8::Global::new(scope, module), module.get_identity_hash().get());
    let known = scope.get_slot_mut::<Modules>()?;
    known.by_hash.insert(hash, path.clone());
    known.by_path.insert(path, kept);
    Some(module)
}

fn resolve<'s>(context: v8::Local<'s, v8::Context>, specifier: v8::Local<'s, v8::String>, _attributes: v8::Local<'s, v8::FixedArray>, referrer: v8::Local<'s, v8::Module>) -> Option<v8::Local<'s, v8::Module>> {
    v8::callback_scope!(unsafe scope, context);
    let spec = specifier.to_rust_string_lossy(scope);
    let from = scope.get_slot::<Modules>().and_then(|m| m.by_hash.get(&referrer.get_identity_hash().get())).cloned().unwrap_or_default();
    let lent = bridge(scope).borrow_mut().library(&spec, &from, false);
    match lent {
        Some(Ok(book)) => return library::lend(scope, book),
        Some(Err(e)) => {
            throw(scope, &e);
            return None;
        }
        None => {}
    }
    let given = bridge(scope).borrow_mut().module(&spec, &from);
    match given {
        Some(Ok((key, text))) => {
            return match scope.get_slot::<Modules>().and_then(|m| m.by_path.get(&key)).cloned() {
                Some(known) => Some(v8::Local::new(scope, known)),
                None => compile(scope, key, &text),
            };
        }
        Some(Err(e)) => {
            throw(scope, &e);
            return None;
        }
        None => {}
    }
    if !spec.starts_with("./") && !spec.starts_with("../") {
        throw(scope, &format!("import \"{spec}\" (in {}): only relative imports starting with ./ or ../ are supported", from.display()));
        return None;
    }
    module_at(scope, &from.parent().unwrap_or(Path::new("")).join(spec))
}

pub(crate) fn load_module(scope: &mut v8::PinScope, path: &Path) -> Result<v8::Global<v8::Value>, String> {
    v8::tc_scope!(let tc, scope);
    if let Some(m) = tc.get_slot_mut::<Modules>()
        && m.main.is_none()
    {
        m.main = Some(tidy(path));
    }
    let Some(module) = module_at(tc, path) else { return Err(failure(tc)) };
    if module.instantiate_module(tc, resolve) != Some(true) {
        return Err(failure(tc));
    }
    let linked = bridge(tc).borrow_mut().linked();
    linked?;
    let Some(done) = module.evaluate(tc) else { return Err(failure(tc)) };
    tc.perform_microtask_checkpoint();
    if let Ok(promise) = v8::Local::<v8::Promise>::try_from(done)
        && promise.state() == v8::PromiseState::Rejected
    {
        let why = promise.result(tc);
        return Err(describe(tc, why));
    }
    let exports = module.get_module_namespace();
    Ok(v8::Global::new(tc, exports))
}
