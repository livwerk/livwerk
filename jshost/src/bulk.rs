use crate::systems::{OUTSIDE, with_step};
use crate::throw;
use engine_jsabi::{NUMS_F32, NUMS_F64, NUMS_I32};

fn nums_in(v: v8::Local<v8::Value>) -> Result<(u32, Vec<u8>), String> {
    let kind = if v.is_float32_array() {
        NUMS_F32
    } else if v.is_float64_array() {
        NUMS_F64
    } else if v.is_int32_array() {
        NUMS_I32
    } else {
        let what = if v.is_array() { "ordinary array" } else if v.is_array_buffer_view() { "another typed array" } else { "non-array" };
        return Err(format!("step.put expects Float32Array / Float64Array / Int32Array, got {what} (no implicit conversions)"));
    };
    let view = v8::Local::<v8::ArrayBufferView>::try_from(v).map_err(|_| "Cannot access array data".to_string())?;
    let mut bytes = vec![0u8; view.byte_length()];
    view.copy_contents(&mut bytes);
    Ok((kind, bytes))
}

fn nums_out<'s>(scope: &mut v8::PinScope<'s, '_>, kind: u32, bytes: Vec<u8>) -> Option<v8::Local<'s, v8::Value>> {
    let size = match kind {
        NUMS_F64 => 8,
        NUMS_F32 | NUMS_I32 => 4,
        _ => return None,
    };
    if bytes.len() % size != 0 {
        return None;
    }
    let n = bytes.len() / size;
    let store = v8::ArrayBuffer::new_backing_store_from_vec(bytes).make_shared();
    let buffer = v8::ArrayBuffer::with_backing_store(scope, &store);
    Some(match kind {
        NUMS_F32 => v8::Float32Array::new(scope, buffer, 0, n)?.into(),
        NUMS_F64 => v8::Float64Array::new(scope, buffer, 0, n)?.into(),
        _ => v8::Int32Array::new(scope, buffer, 0, n)?.into(),
    })
}

pub(crate) fn native_step_bulk(scope: &mut v8::PinScope, args: v8::FunctionCallbackArguments, mut rv: v8::ReturnValue) {
    let (name, json) = (args.get(0).to_rust_string_lossy(scope), args.get(1).to_rust_string_lossy(scope));
    let data = args.get(2);
    let (kind, input) = if data.is_undefined() || data.is_null() {
        (engine_jsabi::NUMS_NONE, Vec::new())
    } else {
        match nums_in(data) {
            Ok(n) => n,
            Err(e) => return throw(scope, &format!("{name}:{e}")),
        }
    };
    match with_step(scope, |s| s.bulk(&name, &json, kind, &input)) {
        None => throw(scope, OUTSIDE),
        Some(Err(e)) => throw(scope, &format!("{name}:{e}")),
        Some(Ok((kind, out))) => match nums_out(scope, kind, out) {
            Some(v) => rv.set(v),
            None => throw(scope, &format!("{name}: cannot create return array (unknown type {kind} or misaligned byte count)")),
        },
    }
}
