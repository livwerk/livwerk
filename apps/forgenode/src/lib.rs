use libloading::Library;
use std::ffi::{c_char, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::ptr::null_mut;
use std::rc::Rc;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

type Handle = *mut c_void;
type Out = *mut Handle;
type Callback = extern "C" fn(Handle, Handle) -> Handle;
type Result<T> = std::result::Result<T, String>;

fn process() -> Result<Library> {
    #[cfg(unix)]
    return Ok(libloading::os::unix::Library::this().into());
    #[cfg(windows)]
    return libloading::os::windows::Library::this()
        .map(Into::into)
        .map_err(|e| e.to_string());
}

fn symbol(name: &str) -> String {
    format!("napi_{}\0", name.trim_start_matches("r#"))
}

macro_rules! api {
    ($($name:ident($($arg:ty),*);)*) => {
        struct Api {
            $($name: unsafe extern "C" fn(Handle, $($arg),*) -> i32,)*
        }

        fn load() -> Result<Api> {
            let lib = Box::leak(Box::new(process()?));
            Ok(Api {
                $($name: unsafe {
                    *lib.get::<unsafe extern "C" fn(Handle, $($arg),*) -> i32>(symbol(stringify!($name)).as_bytes())
                        .map_err(|e| e.to_string())?
                },)*
            })
        }
    };
}

api! {
    create_function(*const c_char, usize, Callback, Handle, Out);
    set_named_property(Handle, *const c_char, Handle);
    get_cb_info(Handle, *mut usize, Out, Out, *mut Handle);
    r#typeof(Handle, *mut i32);
    get_value_string_utf8(Handle, *mut c_char, usize, *mut usize);
    create_string_utf8(*const c_char, usize, Out);
    create_int32(i32, Out);
    get_undefined(Out);
    call_function(Handle, Handle, usize, *const Handle, Out);
    open_handle_scope(Out);
    close_handle_scope(Handle);
    is_exception_pending(*mut bool);
    get_and_clear_last_exception(Out);
    coerce_to_string(Handle, Out);
    create_error(Handle, Handle, Out);
    throw(Handle);
}

#[derive(Clone, Copy)]
struct Js {
    env: Handle,
    api: &'static Api,
}

fn check(status: i32) -> Result<()> {
    if status == 0 {
        Ok(())
    } else {
        Err(format!("Node-API status {status}"))
    }
}

struct Scope(Js, Handle);

impl Drop for Scope {
    fn drop(&mut self) {
        let js = self.0;
        unsafe { (js.api.close_handle_scope)(js.env, self.1) };
    }
}

impl Js {
    fn value(self, call: impl FnOnce(Out) -> i32) -> Result<Handle> {
        let mut value = null_mut();
        check(call(&mut value))?;
        if value.is_null() {
            return Err("missing Node-API handle".into());
        }
        Ok(value)
    }

    fn args(self, info: Handle) -> Result<[Handle; 2]> {
        let mut args = [null_mut(); 2];
        let mut len = args.len();
        check(unsafe {
            (self.api.get_cb_info)(self.env, info, &mut len, args.as_mut_ptr(), null_mut(), null_mut())
        })?;
        if len < 2 {
            return Err("expected two arguments".into());
        }
        Ok(args)
    }

    fn string(self, text: &str) -> Result<Handle> {
        self.value(|out| unsafe {
            (self.api.create_string_utf8)(self.env, text.as_ptr().cast(), text.len(), out)
        })
    }

    fn text(self, value: Handle) -> Result<String> {
        let read = self.api.get_value_string_utf8;
        let mut len = 0;
        check(unsafe { read(self.env, value, null_mut(), 0, &mut len) })
            .map_err(|_| "expected a string".to_owned())?;
        let mut bytes = vec![0u8; len + 1];
        check(unsafe { read(self.env, value, bytes.as_mut_ptr().cast(), bytes.len(), &mut len) })?;
        bytes.truncate(len);
        String::from_utf8(bytes).map_err(|e| e.to_string())
    }

    fn pending(self) -> Result<bool> {
        let mut pending = false;
        check(unsafe { (self.api.is_exception_pending)(self.env, &mut pending) })?;
        Ok(pending)
    }

    fn clear(self) -> Result<Handle> {
        self.value(|out| unsafe { (self.api.get_and_clear_last_exception)(self.env, out) })
    }

    fn raise(self, message: &str) -> Result<()> {
        if !self.pending()? {
            let text = self.string(message)?;
            let error = self.value(|out| unsafe {
                (self.api.create_error)(self.env, null_mut(), text, out)
            })?;
            check(unsafe { (self.api.throw)(self.env, error) })?;
        }
        Ok(())
    }

    fn dispatch(self, callback: Handle, kind: &str, payload: &str) -> Result<String> {
        let scope = self.value(|out| unsafe { (self.api.open_handle_scope)(self.env, out) })?;
        let _scope = Scope(self, scope);
        let result = (|| {
            let args = [self.string(kind)?, self.string(payload)?];
            let recv = self.value(|out| unsafe { (self.api.get_undefined)(self.env, out) })?;
            let result = self.value(|out| unsafe {
                (self.api.call_function)(self.env, recv, callback, args.len(), args.as_ptr(), out)
            })?;
            self.text(result)
        })();
        if !self.pending()? {
            return result;
        }
        let error = self.clear()?;
        let message = self.value(|out| unsafe {
            (self.api.coerce_to_string)(self.env, error, out)
        }).and_then(|s| self.text(s));
        if self.pending()? {
            self.clear()?;
        }
        Err(message.unwrap_or_else(|_| "dispatch threw an exception".into()))
    }
}

fn boundary(env: Handle, run: impl FnOnce(Js) -> Result<Handle>) -> Handle {
    static API: OnceLock<Result<Api>> = OnceLock::new();
    let api = match API.get_or_init(load) {
        Ok(api) => api,
        Err(message) => {
            type Throw = unsafe extern "C" fn(Handle, *const c_char, *const c_char) -> i32;
            if let Ok(lib) = process() {
                let lib = Box::leak(Box::new(lib));
                if let Ok(throw) = unsafe { lib.get::<Throw>(b"napi_throw_error\0") } {
                    let text = std::ffi::CString::new(message.replace('\0', " ")).unwrap_or_default();
                    unsafe { throw(env, std::ptr::null(), text.as_ptr()) };
                }
            }
            return null_mut();
        }
    };
    let js = Js { env, api };
    match catch_unwind(AssertUnwindSafe(|| run(js))) {
        Ok(Ok(value)) => return value,
        Ok(Err(message)) => { let _ = js.raise(&message); }
        Err(payload) => {
            std::mem::forget(payload);
            let _ = js.raise("livwerk native panic");
        }
    }
    null_mut()
}

static ACTIVE: AtomicBool = AtomicBool::new(false);
struct Running;

impl Drop for Running {
    fn drop(&mut self) {
        ACTIVE.store(false, Ordering::Release);
    }
}

extern "C" fn main(env: Handle, info: Handle) -> Handle {
    boundary(env, |js| {
        if ACTIVE.swap(true, Ordering::Acquire) {
            return Err("livwerk main is already running".into());
        }
        let _running = Running;
        let [json, callback] = js.args(info)?;
        let (argv, files): (Vec<String>, [PathBuf; 3]) = serde_json::from_str(&js.text(json)?)
            .map_err(|e| format!("invalid launch JSON: {e}"))?;
        engine_forge::kit::hosted(files);
        let mut ty = 0;
        check(unsafe { (js.api.r#typeof)(env, callback, &mut ty) })?;
        if ty != 7 {
            return Err("dispatch must be a function".into());
        }
        let frame = Rc::new((js, callback));
        let weak = Rc::downgrade(&frame);
        let code = engine_jsweb::drive(move |kind, payload| {
            let frame = weak.upgrade().ok_or("dispatch expired")?;
            frame.0.dispatch(frame.1, kind, payload)
        }, || engine_forge::kit::main(argv));
        drop(frame);
        js.value(|out| unsafe { (js.api.create_int32)(env, code, out) })
    })
}

extern "C" fn bridge(env: Handle, info: Handle) -> Handle {
    boundary(env, |js| {
        let [kind, payload] = js.args(info)?;
        js.string(&engine_jsweb::exchange(&js.text(kind)?, &js.text(payload)?)?)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn napi_register_module_v1(env: Handle, exports: Handle) -> Handle {
    boundary(env, |js| {
        for (name, callback) in [(c"main", main as Callback), (c"bridge", bridge as Callback)] {
            let function = js.value(|out| unsafe {
                (js.api.create_function)(env, name.as_ptr(), name.to_bytes().len(), callback, null_mut(), out)
            })?;
            check(unsafe { (js.api.set_named_property)(env, exports, name.as_ptr(), function) })?;
        }
        Ok(exports)
    })
}
