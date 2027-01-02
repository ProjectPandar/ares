//! The running request's cancellation flag: a `SharedArrayBuffer` written by the page.

use std::cell::RefCell;

use ares_core::CancelToken;
use wasm_bindgen::prelude::*;

thread_local! {
    static FLAG: RefCell<Option<js_sys::Int32Array>> = const { RefCell::new(None) };
}

/// Sets the flag that the following slices poll; a non-zero first `Int32` cancels them.
#[wasm_bindgen(js_name = setCancelFlag)]
pub fn set_cancel_flag(buffer: Option<js_sys::SharedArrayBuffer>) {
    FLAG.set(buffer.map(|buffer| js_sys::Int32Array::new(&buffer)));
}

pub(crate) fn token() -> CancelToken {
    CancelToken::with_poll(|| {
        FLAG.with_borrow(|flag| {
            flag.as_ref()
                .is_some_and(|flag| js_sys::Atomics::load(flag, 0).unwrap_or(0) != 0)
        })
    })
}
