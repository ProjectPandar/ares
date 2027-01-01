//! A slicing request's cancellation flag: a `SharedArrayBuffer` written by the page.

use std::cell::RefCell;

use ares_core::CancelToken;
use wasm_bindgen::prelude::*;

thread_local! {
    static FLAG: RefCell<Option<js_sys::Int32Array>> = const { RefCell::new(None) };
}

pub(crate) fn token(cancel: Option<js_sys::SharedArrayBuffer>) -> CancelToken {
    let Some(buffer) = cancel else {
        return CancelToken::new();
    };
    let value: JsValue = buffer.into();
    let flag = js_sys::Int32Array::new(&value);
    FLAG.with(|slot| *slot.borrow_mut() = Some(flag));
    CancelToken::with_poll(|| {
        FLAG.with(|slot| {
            slot.borrow()
                .as_ref()
                .is_some_and(|flag| js_sys::Atomics::load(flag, 0).unwrap_or(0) != 0)
        })
    })
}
