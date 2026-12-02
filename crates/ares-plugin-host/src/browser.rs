use std::ops::Range;

use ares_core::plugin::PluginError;
use js_sys::{Function, Object, Reflect, Uint8Array, WebAssembly};
use wasm_bindgen::{JsCast, JsValue};

use crate::{ALLOC, FUEL, FUEL_EXPORT, LoadError, MEMORY, POST_PROCESS, execution, guest_trap};

pub(super) struct GuestModule(WebAssembly::Module);

impl GuestModule {
    pub(super) fn compile(wasm: &[u8]) -> Result<Self, LoadError> {
        let bytes = Uint8Array::from(wasm);
        WebAssembly::Module::new(bytes.as_ref())
            .map(Self)
            .map_err(|_| LoadError("WASM module compilation failed".into()))
    }

    pub(super) fn instantiate(&self) -> Result<GuestInstance, PluginError> {
        let instance = WebAssembly::Instance::new(&self.0, &Object::new())
            .map_err(|_| execution("WASM plugin instantiation failed"))?;
        let exports = instance.exports();
        let exported = |name: &str| {
            Reflect::get(&exports, &JsValue::from_str(name)).expect("validated Wasm exports")
        };
        let fuel: WebAssembly::Global = exported(FUEL_EXPORT).unchecked_into();
        fuel.set_value(&JsValue::from(FUEL));
        Ok(GuestInstance {
            memory: exported(MEMORY).unchecked_into(),
            fuel,
            alloc: exported(ALLOC).unchecked_into(),
            process: exported(POST_PROCESS).unchecked_into(),
        })
    }
}

pub(super) struct GuestInstance {
    memory: WebAssembly::Memory,
    fuel: WebAssembly::Global,
    alloc: Function,
    process: Function,
}

impl GuestInstance {
    pub(super) fn alloc(&mut self, total: u32) -> Result<u32, PluginError> {
        let result = self
            .alloc
            .call1(&JsValue::UNDEFINED, &JsValue::from(total as i32))
            .map_err(|_| self.trap())?;
        Ok(result.as_f64().expect("validated i32 result") as i32 as u32)
    }

    pub(super) fn process(
        &mut self,
        (ptr, len, options_ptr, options_len): (u32, u32, u32, u32),
    ) -> Result<u64, PluginError> {
        let result = self
            .process
            .call4(
                &JsValue::UNDEFINED,
                &JsValue::from(ptr as i32),
                &JsValue::from(len as i32),
                &JsValue::from(options_ptr as i32),
                &JsValue::from(options_len as i32),
            )
            .map_err(|_| self.trap())?;
        Ok(i64::try_from(result).expect("validated i64 result") as u64)
    }

    pub(super) fn memory_size(&self) -> usize {
        self.view().length() as usize
    }

    pub(super) fn write(&mut self, offset: usize, bytes: &[u8]) {
        self.view()
            .subarray(offset as u32, (offset + bytes.len()) as u32)
            .copy_from(bytes);
    }

    pub(super) fn read(&self, range: Range<usize>) -> Vec<u8> {
        self.view()
            .subarray(range.start as u32, range.end as u32)
            .to_vec()
    }

    fn view(&self) -> Uint8Array {
        Uint8Array::new(&self.memory.buffer())
    }

    fn trap(&self) -> PluginError {
        guest_trap(i64::try_from(self.fuel.value()).expect("injected i64 fuel global"))
    }
}
