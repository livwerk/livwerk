use crate::systems::{OUTSIDE, with_step};
use crate::throw;
use std::ffi::c_void;
use std::sync::atomic::{AtomicU64, Ordering};

pub(crate) struct Owner(u64);

impl Owner {
    pub(crate) fn next() -> Owner {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Owner(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

struct Kept {
    owner: u64,
    object: v8::Global<v8::Object>,
}

unsafe extern "C" fn drop_kept(ptr: *mut c_void) {
    drop(unsafe { Box::from_raw(ptr as *mut Kept) })
}

pub(crate) fn native_step_rev(scope: &mut v8::PinScope, args: v8::FunctionCallbackArguments, mut rv: v8::ReturnValue) {
    let component = args.get(0).to_rust_string_lossy(scope);
    match with_step(scope, |s| s.rev(&component)) {
        None => throw(scope, OUTSIDE),
        Some(None) => {}
        Some(Some(rev)) => rv.set(v8::Number::new(scope, rev as f64).into()),
    }
}

pub(crate) fn native_step_local(scope: &mut v8::PinScope, args: v8::FunctionCallbackArguments, mut rv: v8::ReturnValue) {
    let (component, keep) = (args.get(0).to_rust_string_lossy(scope), args.get(1).boolean_value(scope));
    let owner = scope.get_slot::<Owner>().map_or(0, |o| o.0);
    let have = with_step(scope, |s| {
        s.local_get(keep, &component).map(|ptr| {
            (!ptr.is_null()).then(|| unsafe { &*(ptr as *const Kept) }).filter(|k| k.owner == owner).map(|k| k.object.clone())
        })
    });
    match have {
        None => throw(scope, OUTSIDE),
        Some(Err(e)) => throw(scope, &e),
        Some(Ok(Some(object))) => rv.set(v8::Local::new(scope, &object).into()),
        Some(Ok(None)) => {
            let fresh = v8::Object::new(scope);
            let ptr = Box::into_raw(Box::new(Kept { owner, object: v8::Global::new(scope, fresh) })) as *mut c_void;
            let held = engine_jsabi::Held { ptr, drop: drop_kept };
            if !matches!(with_step(scope, |s| s.local_put(keep, &component, held)), Some(Ok(()))) {
                unsafe { drop_kept(ptr) };
            }
            rv.set(fresh.into());
        }
    }
}
