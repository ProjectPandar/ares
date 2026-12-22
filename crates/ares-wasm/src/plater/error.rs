use wasm_bindgen::prelude::*;

/// Maps an operation error to the rejection value the worker reports. Non-wasm tests
/// exercise the refusal paths through `JsValue::UNDEFINED`; the panic hook is wasm-only.
pub(crate) fn js_error(error: impl ToString) -> JsValue {
    let message = error.to_string();
    #[cfg(target_arch = "wasm32")]
    {
        JsValue::from_str(&message)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = message;
        JsValue::UNDEFINED
    }
}
