//! The native WASM adapter for the final G-code hook.
#![cfg(not(target_arch = "wasm32"))]

mod declaration;
mod metering;
mod options;

pub use declaration::MAX_DECLARATION_BYTES;

use std::fmt;

use ares_core::plugin::{
    CapabilityReference, HookEdit, HookInput, PluginCapability, PluginError, PluginOption,
    PluginOptions, SlicingPipelineHook, SlicingPipelineStep,
};
use wasmtime::{Config, Engine, ExternType, Global, Instance, Module, Store, Val, ValType};

use metering::{EXHAUSTED, FUEL_EXPORT};
use options::OptionKeys;

/// Maximum size of an uninstrumented binary guest module.
pub const MAX_MODULE_BYTES: usize = 1 << 20;

const ALLOC: &str = "ares_alloc_v1";
const POST_PROCESS: &str = "ares_gcode_post_process_v1";
const FUEL: i64 = 100_000_000;
const MAX_GCODE_BYTES: usize = 24 << 20;

/// The project capability and typed options implemented by the guest module.
pub struct PluginDeclaration {
    pub reference: CapabilityReference,
    pub version: String,
    pub options: Vec<PluginOption>,
}

/// A guest could not be validated or compiled for the final G-code ABI.
#[derive(Debug)]
pub struct LoadError(String);

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for LoadError {}

/// Load a binary core WASM module without executing guest code.
///
/// # Errors
/// Returns an error if the binary exceeds the module limit, cannot be validated
/// or compiled, or lacks the required memory and function exports.
pub fn load_gcode_plugin(
    wasm: &[u8],
    declaration: PluginDeclaration,
) -> Result<PluginCapability, LoadError> {
    let wasm = metering::instrument(wasm)?;
    let engine = Engine::new(Config::new().max_wasm_stack(512 << 10))
        .map_err(|error| LoadError(format!("WASM engine setup failed: {error}")))?;
    let module = Module::from_binary(&engine, &wasm)
        .map_err(|error| LoadError(format!("WASM module compilation failed: {error}")))?;
    if !matches!(module.get_export("memory"), Some(ExternType::Memory(_))) {
        return Err(LoadError("WASM guest must export memory".into()));
    }
    check_export(&module, ALLOC, 1, ValType::I32)?;
    check_export(&module, POST_PROCESS, 4, ValType::I64)?;
    let keys = OptionKeys::from_declarations(&declaration.options);
    Ok(PluginCapability {
        reference: declaration.reference,
        version: declaration.version,
        options: declaration.options,
        steps: vec![SlicingPipelineStep::GCodePostProcess],
        hook: Box::new(GCodeHook { module, keys }),
    })
}

fn check_export(
    module: &Module,
    name: &str,
    arity: usize,
    result: ValType,
) -> Result<(), LoadError> {
    if let Some(ExternType::Func(function)) = module.get_export(name)
        && function.params().len() == arity
        && function.params().all(|param| param.is_i32())
    {
        let mut results = function.results();
        if let (Some(actual), None) = (results.next(), results.next())
            && ValType::eq(&actual, &result)
        {
            return Ok(());
        }
    }
    Err(LoadError(format!(
        "WASM guest has no {name} export with the required signature"
    )))
}

struct GCodeHook {
    module: Module,
    keys: OptionKeys,
}

impl SlicingPipelineHook for GCodeHook {
    fn run(
        &mut self,
        input: HookInput<'_>,
        options: &PluginOptions,
    ) -> Result<HookEdit, PluginError> {
        let HookInput::GCodePostProcess(gcode) = input else {
            return Err(execution("WASM plugin requires the final G-code hook"));
        };
        if gcode.len() > MAX_GCODE_BYTES {
            return Err(execution("WASM plugin input exceeds the G-code size limit"));
        }
        let options = self.keys.encode(options)?;
        let mut store = Store::new(self.module.engine(), ());
        let instance = Instance::new(&mut store, &self.module, &[])
            .map_err(|_| execution("WASM plugin instantiation failed"))?;
        let memory = instance
            .get_memory(&mut store, "memory")
            .expect("validated memory export");
        let fuel = instance
            .get_global(&mut store, FUEL_EXPORT)
            .expect("injected fuel global");
        fuel.set(&mut store, Val::I64(FUEL))
            .expect("injected mutable i64 fuel global");
        let alloc = instance
            .get_typed_func::<u32, u32>(&mut store, ALLOC)
            .expect("validated allocator export");
        let process = instance
            .get_typed_func::<(u32, u32, u32, u32), u64>(&mut store, POST_PROCESS)
            .expect("validated post-processing export");

        let total = gcode.len() + options.len();
        let ptr = alloc
            .call(&mut store, total as u32)
            .map_err(|_| guest_trap(&mut store, fuel))?;
        let request = (ptr as usize)
            .checked_add(total)
            .and_then(|end| memory.data_mut(&mut store).get_mut(ptr as usize..end))
            .ok_or_else(|| execution("WASM plugin allocation range is out of bounds"))?;
        let (gcode_slot, options_slot) = request.split_at_mut(gcode.len());
        gcode_slot.copy_from_slice(gcode);
        options_slot.copy_from_slice(&options);
        // The validated request is entirely within the capped wasm32 memory.
        let options_ptr = ptr + gcode.len() as u32;
        let result = process
            .call(
                &mut store,
                (ptr, gcode.len() as u32, options_ptr, options.len() as u32),
            )
            .map_err(|_| guest_trap(&mut store, fuel))?;
        if result == u64::MAX {
            return Ok(HookEdit::Unchanged);
        }
        let len = result as u32 as usize;
        if len > MAX_GCODE_BYTES {
            return Err(execution(
                "WASM plugin replacement exceeds the G-code size limit",
            ));
        }
        let ptr = (result >> 32) as usize;
        let bytes = ptr
            .checked_add(len)
            .and_then(|end| memory.data(&store).get(ptr..end))
            .ok_or_else(|| execution("WASM plugin replacement range is out of bounds"))?;
        Ok(HookEdit::ReplaceGCode(bytes.to_vec()))
    }
}

fn guest_trap(store: &mut Store<()>, fuel: Global) -> PluginError {
    if matches!(fuel.get(store), Val::I64(EXHAUSTED)) {
        execution("WASM plugin fuel exhausted")
    } else {
        execution("WASM plugin trapped")
    }
}

fn execution(message: &str) -> PluginError {
    PluginError::Execution(message.into())
}
