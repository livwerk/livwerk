use crate::modules::Modules;
use crate::{bridge, describe, run_value, string, throw};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Form {
    Module,
    Common,
    Json,
    Guess,
}

pub struct Book {
    pub name: String,
    pub path: PathBuf,
    pub text: String,
    pub form: Form,
}

struct Realm {
    context: v8::Global<v8::Context>,
    loading: Option<v8::Global<v8::Function>>,
}

#[derive(Default)]
pub(crate) struct Shelf {
    realm: Option<Realm>,
    depth: usize,
    modules: HashMap<PathBuf, v8::Global<v8::Module>>,
    common: HashMap<PathBuf, v8::Global<v8::Object>>,
    lent: HashMap<PathBuf, v8::Global<v8::Module>>,
    values: HashMap<i32, v8::Global<v8::Object>>,
}

fn shelf<'a>(scope: &'a mut v8::PinScope) -> &'a mut Shelf {
    if scope.get_slot::<Shelf>().is_none() {
        scope.set_slot(Shelf::default());
    }
    scope.get_slot_mut::<Shelf>().expect("刚放进去")
}

fn global_of<'s>(scope: &mut v8::PinScope<'s, '_>, name: &str) -> Option<v8::Local<'s, v8::Value>> {
    let key = string(scope, name);
    scope.get_current_context().global(scope).get(scope, key.into()).filter(|v| !v.is_undefined())
}

fn realm(scope: &mut v8::PinScope) -> Result<v8::Global<v8::Context>, String> {
    if let Some(r) = &shelf(scope).realm {
        return Ok(r.context.clone());
    }
    let main = scope.get_current_context();
    let lent = match global_of(scope, "__lend").and_then(|f| v8::Local::<v8::Function>::try_from(f).ok()) {
        Some(f) => {
            let this = v8::undefined(scope).into();
            f.call(scope, this, &[]).ok_or("主脚本这头没备好")?
        }
        None => v8::undefined(scope).into(),
    };
    main.set_allow_generation_from_strings(false);
    let code = bridge(scope).borrow_mut().shelf();
    let own = v8::Context::new(scope, Default::default());
    own.set_allow_generation_from_strings(false);
    let token = main.get_security_token(scope);
    own.set_security_token(token);
    let loading = {
        let scope = &mut v8::ContextScope::new(scope, own);
        match run_value(scope, &code, "engine:shelf.js")? {
            Some(f) => {
                let (f, this) = (v8::Local::new(scope, f), v8::undefined(scope).into());
                f.call(scope, this, &[lent]).and_then(|f| v8::Local::<v8::Function>::try_from(f).ok()).map(|f| v8::Global::new(scope, f))
            }
            None => None,
        }
    };
    let context = v8::Global::new(scope, own);
    shelf(scope).realm = Some(Realm { context: context.clone(), loading });
    Ok(context)
}

fn busy(scope: &mut v8::PinScope, on: bool) {
    let s = shelf(scope);
    s.depth = if on { s.depth + 1 } else { s.depth.saturating_sub(1) };
    if s.depth != on as usize {
        return;
    }
    let Some(f) = s.realm.as_ref().and_then(|r| r.loading.clone()) else { return };
    let (f, this, on) = (v8::Local::new(scope, f), v8::undefined(scope).into(), v8::Boolean::new(scope, on).into());
    f.call(scope, this, &[on]);
}

fn fetch(scope: &mut v8::PinScope, spec: &str, from: &Path, common: bool) -> Result<Book, String> {
    let got = bridge(scope).borrow_mut().library(spec, from, common);
    got.unwrap_or_else(|| Err(format!("库里引用了 {spec}(在 {}):找不到", from.display())))
}

fn compile<'s>(scope: &mut v8::PinScope<'s, '_>, book: &Book) -> Option<v8::Local<'s, v8::Module>> {
    let (code, name) = (string(scope, &book.text), string(scope, &book.path.to_string_lossy()));
    let origin = v8::ScriptOrigin::new(scope, name.into(), 0, 0, false, 0, None, false, false, true, None);
    let mut source = v8::script_compiler::Source::new(code, Some(&origin));
    let module = v8::script_compiler::compile_module(scope, &mut source)?;
    keep(scope, &book.path, module);
    Some(module)
}

fn keep(scope: &mut v8::PinScope, path: &Path, module: v8::Local<v8::Module>) {
    let (kept, hash) = (v8::Global::new(scope, module), module.get_identity_hash().get());
    shelf(scope).modules.insert(path.to_path_buf(), kept);
    if let Some(m) = scope.get_slot_mut::<Modules>() {
        m.by_hash.insert(hash, path.to_path_buf());
    }
}

fn names<'s>(scope: &mut v8::PinScope<'s, '_>, object: v8::Local<'s, v8::Object>) -> Vec<v8::Local<'s, v8::String>> {
    listed(scope, object, v8::PropertyFilter::ONLY_ENUMERABLE | v8::PropertyFilter::SKIP_SYMBOLS)
}

fn listed<'s>(scope: &mut v8::PinScope<'s, '_>, object: v8::Local<'s, v8::Object>, filter: v8::PropertyFilter) -> Vec<v8::Local<'s, v8::String>> {
    let args = v8::GetPropertyNamesArgsBuilder::new().mode(v8::KeyCollectionMode::OwnOnly).property_filter(filter).key_conversion(v8::KeyConversionMode::ConvertToString).build();
    let Some(l) = object.get_own_property_names(scope, args) else { return Vec::new() };
    (0..l.length()).filter_map(|i| v8::Local::<v8::String>::try_from(l.get_index(scope, i)?).ok()).collect()
}

fn exporting(scope: &mut v8::PinScope, book: &Book) -> bool {
    v8::tc_scope!(let tc, scope);
    let Some(m) = compile(tc, book) else { return false };
    if m.get_module_requests().length() > 0 {
        return true;
    }
    let own = m.instantiate_module(tc, within) == Some(true) && v8::Local::<v8::Object>::try_from(m.get_module_namespace()).is_ok_and(|n| !listed(tc, n, v8::PropertyFilter::SKIP_SYMBOLS).is_empty());
    if !own {
        shelf(tc).modules.remove(&book.path);
    }
    own
}

fn settle(scope: &mut v8::PinScope, book: Book) -> Book {
    if book.form != Form::Guess {
        return book;
    }
    let s = shelf(scope);
    let form = if s.modules.contains_key(&book.path) { Form::Module } else if s.common.contains_key(&book.path) || !exporting(scope, &book) { Form::Common } else { Form::Module };
    Book { form, ..book }
}

fn module<'s>(scope: &mut v8::PinScope<'s, '_>, book: Book) -> Option<v8::Local<'s, v8::Module>> {
    if let Some(m) = shelf(scope).modules.get(&book.path).cloned() {
        return Some(v8::Local::new(scope, m));
    }
    let book = settle(scope, book);
    if book.form == Form::Module {
        return match shelf(scope).modules.get(&book.path).cloned() {
            Some(m) => Some(v8::Local::new(scope, m)),
            None => compile(scope, &book),
        };
    }
    let path = book.path.clone();
    let value = common(scope, book)?;
    let m = wrap(scope, &path, value);
    keep(scope, &path, m);
    Some(m)
}

fn wrap<'s>(scope: &mut v8::PinScope<'s, '_>, path: &Path, value: v8::Local<'s, v8::Value>) -> v8::Local<'s, v8::Module> {
    let (fallback, marked) = (string(scope, "default"), string(scope, "__esModule"));
    let table = v8::Object::new(scope);
    if let Ok(o) = v8::Local::<v8::Object>::try_from(value) {
        for n in names(scope, o) {
            if let Some(v) = o.get(scope, n.into()) {
                table.create_data_property(scope, n.into(), v);
            }
        }
        let own = o.get(scope, marked.into()).is_some_and(|v| v.boolean_value(scope)) && o.has(scope, fallback.into()) == Some(true);
        if !own {
            table.create_data_property(scope, fallback.into(), value);
        }
    } else {
        table.create_data_property(scope, fallback.into(), value);
    }
    synthetic(scope, path, table)
}

fn synthetic<'s>(scope: &mut v8::PinScope<'s, '_>, path: &Path, table: v8::Local<'s, v8::Object>) -> v8::Local<'s, v8::Module> {
    let (name, list) = (string(scope, &path.to_string_lossy()), names(scope, table));
    let m = v8::Module::create_synthetic_module(scope, name, &list, fill);
    let (hash, table) = (m.get_identity_hash().get(), v8::Global::new(scope, table));
    shelf(scope).values.insert(hash, table);
    m
}

fn fill<'s>(context: v8::Local<'s, v8::Context>, module: v8::Local<'s, v8::Module>) -> Option<v8::Local<'s, v8::Value>> {
    v8::callback_scope!(unsafe scope, context);
    let table = shelf(scope).values.get(&module.get_identity_hash().get()).cloned()?;
    let table = v8::Local::new(scope, table);
    for n in names(scope, table) {
        let v = table.get(scope, n.into())?;
        module.set_synthetic_module_export(scope, n, v)?;
    }
    let done = v8::PromiseResolver::new(scope)?;
    let nothing = v8::undefined(scope).into();
    done.resolve(scope, nothing);
    Some(done.get_promise(scope).into())
}

fn within<'s>(context: v8::Local<'s, v8::Context>, specifier: v8::Local<'s, v8::String>, _attributes: v8::Local<'s, v8::FixedArray>, referrer: v8::Local<'s, v8::Module>) -> Option<v8::Local<'s, v8::Module>> {
    v8::callback_scope!(unsafe scope, context);
    let spec = specifier.to_rust_string_lossy(scope);
    let from = scope.get_slot::<Modules>().and_then(|m| m.by_hash.get(&referrer.get_identity_hash().get())).cloned().unwrap_or_default();
    match fetch(scope, &spec, &from, false) {
        Ok(book) => module(scope, book),
        Err(e) => {
            throw(scope, &e);
            None
        }
    }
}

fn require(scope: &mut v8::PinScope, args: v8::FunctionCallbackArguments, mut rv: v8::ReturnValue) {
    let (spec, from) = (args.get(0).to_rust_string_lossy(scope), args.data().to_rust_string_lossy(scope));
    match fetch(scope, &spec, Path::new(&from), true) {
        Ok(book) => {
            if let Some(v) = value(scope, book) {
                rv.set(v);
            }
        }
        Err(e) => throw(scope, &e),
    }
}

fn value<'s>(scope: &mut v8::PinScope<'s, '_>, book: Book) -> Option<v8::Local<'s, v8::Value>> {
    let book = settle(scope, book);
    if book.form != Form::Module {
        return common(scope, book);
    }
    let m = module(scope, book)?;
    evaluate(scope, m).map(|o| o.into())
}

fn evaluate<'s>(scope: &mut v8::PinScope<'s, '_>, m: v8::Local<'s, v8::Module>) -> Option<v8::Local<'s, v8::Object>> {
    if m.get_status() == v8::ModuleStatus::Uninstantiated {
        m.instantiate_module(scope, within)?;
    }
    if m.get_status() == v8::ModuleStatus::Instantiated {
        let done = m.evaluate(scope)?;
        scope.perform_microtask_checkpoint();
        if let Ok(p) = v8::Local::<v8::Promise>::try_from(done) {
            match p.state() {
                v8::PromiseState::Rejected => {
                    p.mark_as_handled();
                    let why = p.result(scope);
                    scope.throw_exception(why);
                    return None;
                }
                v8::PromiseState::Pending => {
                    throw(scope, "这个库载入时在等一件外面的事(顶层 await),这里等不来");
                    return None;
                }
                v8::PromiseState::Fulfilled => {}
            }
        }
    }
    if m.get_status() == v8::ModuleStatus::Errored {
        let why = m.get_exception();
        scope.throw_exception(why);
        return None;
    }
    v8::Local::<v8::Object>::try_from(m.get_module_namespace()).ok()
}

fn common<'s>(scope: &mut v8::PinScope<'s, '_>, book: Book) -> Option<v8::Local<'s, v8::Value>> {
    let key = string(scope, "exports");
    if let Some(m) = shelf(scope).common.get(&book.path).cloned() {
        return v8::Local::new(scope, m).get(scope, key.into());
    }
    let (holder, code) = (v8::Object::new(scope), string(scope, &book.text));
    let kept = v8::Global::new(scope, holder);
    if book.form == Form::Json {
        let v = v8::json::parse(scope, code)?;
        holder.create_data_property(scope, key.into(), v);
        shelf(scope).common.insert(book.path, kept);
        return Some(v);
    }
    let exports = v8::Object::new(scope);
    holder.create_data_property(scope, key.into(), exports.into());
    shelf(scope).common.insert(book.path.clone(), kept);
    let file = string(scope, &book.path.to_string_lossy());
    let dir = string(scope, &book.path.parent().unwrap_or(Path::new("")).to_string_lossy());
    let origin = v8::ScriptOrigin::new(scope, file.into(), 0, 0, false, 0, None, false, false, false, None);
    let mut source = v8::script_compiler::Source::new(code, Some(&origin));
    let args = ["exports", "require", "module", "__filename", "__dirname"].map(|n| string(scope, n));
    let loader = v8::Function::builder(require).data(file.into()).build(scope)?;
    let done = v8::script_compiler::compile_function(scope, &mut source, &args, &[], v8::script_compiler::CompileOptions::NoCompileOptions, v8::script_compiler::NoCacheReason::NoReason).and_then(|f| f.call(scope, exports.into(), &[exports.into(), loader.into(), holder.into(), file.into(), dir.into()]));
    if done.is_none() {
        shelf(scope).common.remove(&book.path);
        return None;
    }
    holder.get(scope, key.into())
}

pub(crate) fn lend<'s>(scope: &mut v8::PinScope<'s, '_>, book: Book) -> Option<v8::Local<'s, v8::Module>> {
    if let Some(m) = shelf(scope).lent.get(&book.path).cloned() {
        return Some(v8::Local::new(scope, m));
    }
    let context = match realm(scope) {
        Ok(c) => c,
        Err(e) => {
            throw(scope, &format!("库的运行环境起不来:{e}"));
            return None;
        }
    };
    let (name, path) = (book.name.clone(), book.path.clone());
    let table = {
        let context = v8::Local::new(scope, context);
        let scope = &mut v8::ContextScope::new(scope, context);
        busy(scope, true);
        let got = {
            v8::tc_scope!(let tc, scope);
            match module(tc, book).and_then(|m| evaluate(tc, m)) {
                Some(o) => Ok(v8::Global::new(tc, o)),
                None if tc.has_terminated() => {
                    tc.rethrow();
                    Err(None)
                }
                None => Err(Some(tc.exception().map_or(String::new(), |e| describe(tc, e)))),
            }
        };
        busy(scope, false);
        got
    };
    match table {
        Ok(t) => {
            let t = v8::Local::new(scope, t);
            let m = synthetic(scope, &path, t);
            let kept = v8::Global::new(scope, m);
            shelf(scope).lent.insert(path, kept);
            Some(m)
        }
        Err(Some(e)) => {
            let e = e.strip_prefix("Error: ").unwrap_or(&e).to_string();
            throw(scope, &if e.starts_with("库 ") { e } else { format!("库 {name} 载入出错:{e}") });
            None
        }
        Err(None) => None,
    }
}
